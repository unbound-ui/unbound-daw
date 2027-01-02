use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_RETURN_MS: f64 = 1.0;
const MAX_RETURN_MS: f64 = 10_000.0;
const MIN_PARAM_VALUE: f64 = 0.0;
const MAX_PARAM_VALUE: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReturnCurveKind {
    Linear,
    SmoothStep,
    SmootherStep,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReturnRampConfig {
    pub return_ms: f64,
    pub curve: ReturnCurveKind,
    pub max_jump_delta: f64,
    pub continuity_epsilon: f64,
}

impl ReturnRampConfig {
    pub fn validate(&self) -> Result<(), ReturnRampError> {
        if !self.return_ms.is_finite() {
            return Err(ReturnRampError::InvalidDuration {
                return_ms: format!("{}", self.return_ms),
            });
        }
        if self.return_ms < MIN_RETURN_MS || self.return_ms > MAX_RETURN_MS {
            return Err(ReturnRampError::DurationOutOfRange {
                return_ms: format!("{:.3}", self.return_ms),
                min_ms: format!("{:.3}", MIN_RETURN_MS),
                max_ms: format!("{:.3}", MAX_RETURN_MS),
            });
        }
        if !self.max_jump_delta.is_finite()
            || self.max_jump_delta <= 0.0
            || self.max_jump_delta > MAX_PARAM_VALUE
        {
            return Err(ReturnRampError::InvalidTolerance {
                label: String::from("最大步进跳变阈值"),
                value: format!("{}", self.max_jump_delta),
            });
        }
        if !self.continuity_epsilon.is_finite()
            || self.continuity_epsilon < 0.0
            || self.continuity_epsilon > MAX_PARAM_VALUE
        {
            return Err(ReturnRampError::InvalidTolerance {
                label: String::from("端点连续性容差"),
                value: format!("{}", self.continuity_epsilon),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReturnRampError {
    InvalidDuration {
        return_ms: String,
    },
    DurationOutOfRange {
        return_ms: String,
        min_ms: String,
        max_ms: String,
    },
    InvalidValue {
        label: String,
        value: String,
    },
    ValueOutOfRange {
        label: String,
        value: String,
        min: String,
        max: String,
    },
    InvalidTimestamp {
        label: String,
        time_ms: String,
    },
    NonMonotonicTimeline {
        prev_ms: String,
        current_ms: String,
    },
    InvalidTolerance {
        label: String,
        value: String,
    },
    EmptyUnderlyingTrack,
    UnsortedUnderlyingPoint {
        prev_ms: String,
        current_ms: String,
    },
    EmptyLaneId,
    EndpointDiscontinuity {
        side: String,
        expected: String,
        actual: String,
        delta: String,
        epsilon: String,
    },
    StepJumpExceeded {
        time_ms: String,
        prev_value: String,
        current_value: String,
        delta: String,
        max_delta: String,
    },
    InvalidStateTransition {
        action: String,
        state: String,
    },
}

impl fmt::Display for ReturnRampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDuration { return_ms } => {
                write!(f, "回落时长非法，必须为有限数值：{return_ms}")
            }
            Self::DurationOutOfRange {
                return_ms,
                min_ms,
                max_ms,
            } => {
                write!(
                    f,
                    "回落时长超出允许边界：{return_ms} 毫秒，有效范围为 {min_ms} 至 {max_ms} 毫秒"
                )
            }
            Self::InvalidValue { label, value } => {
                write!(f, "{label}非法，必须为有限数值：{value}")
            }
            Self::ValueOutOfRange {
                label,
                value,
                min,
                max,
            } => {
                write!(f, "{label}超出允许边界：{value}，有效范围为 {min} 至 {max}")
            }
            Self::InvalidTimestamp { label, time_ms } => {
                write!(f, "{label}时间戳非法，必须为有限且非负数值：{time_ms}")
            }
            Self::NonMonotonicTimeline {
                prev_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "时间轴未保持单调不减：上一时刻 {prev_ms} 毫秒，当前时刻 {current_ms} 毫秒"
                )
            }
            Self::InvalidTolerance { label, value } => {
                write!(f, "{label}配置非法：{value}")
            }
            Self::EmptyUnderlyingTrack => {
                write!(f, "底层原轨关键点不能为空")
            }
            Self::UnsortedUnderlyingPoint {
                prev_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "底层原轨关键点时间未严格递增：上一时刻 {prev_ms} 毫秒，当前时刻 {current_ms} 毫秒"
                )
            }
            Self::EmptyLaneId => {
                write!(f, "自动化轨道标识不能为空")
            }
            Self::EndpointDiscontinuity {
                side,
                expected,
                actual,
                delta,
                epsilon,
            } => {
                write!(
                    f,
                    "回落斜坡{side}端点不连续：期望 {expected}，实际 {actual}，偏差 {delta}，超出容差 {epsilon}"
                )
            }
            Self::StepJumpExceeded {
                time_ms,
                prev_value,
                current_value,
                delta,
                max_delta,
            } => {
                write!(
                    f,
                    "回落采样在 {time_ms} 毫秒处出现超限跳变：前值 {prev_value}，当前值 {current_value}，步进 {delta}，上限 {max_delta}"
                )
            }
            Self::InvalidStateTransition { action, state } => {
                write!(f, "当前状态「{state}」不允许执行操作「{action}」")
            }
        }
    }
}

impl std::error::Error for ReturnRampError {}

fn validate_param(label: &str, value: f64) -> Result<(), ReturnRampError> {
    if !value.is_finite() {
        return Err(ReturnRampError::InvalidValue {
            label: String::from(label),
            value: format!("{value}"),
        });
    }
    if value < MIN_PARAM_VALUE || value > MAX_PARAM_VALUE {
        return Err(ReturnRampError::ValueOutOfRange {
            label: String::from(label),
            value: format!("{value:.6}"),
            min: format!("{MIN_PARAM_VALUE:.1}"),
            max: format!("{MAX_PARAM_VALUE:.1}"),
        });
    }
    Ok(())
}

fn validate_timestamp(label: &str, time_ms: f64) -> Result<(), ReturnRampError> {
    if !time_ms.is_finite() || time_ms < 0.0 {
        return Err(ReturnRampError::InvalidTimestamp {
            label: String::from(label),
            time_ms: format!("{time_ms}"),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackPoint {
    pub time_ms: f64,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnderlyingTrack {
    points: Vec<TrackPoint>,
}

impl UnderlyingTrack {
    pub fn new(points: Vec<TrackPoint>) -> Result<Self, ReturnRampError> {
        if points.is_empty() {
            return Err(ReturnRampError::EmptyUnderlyingTrack);
        }
        let mut prev_ms: Option<f64> = None;
        for pt in &points {
            validate_timestamp("底层原轨关键点", pt.time_ms)?;
            validate_param("底层原轨参数值", pt.value)?;
            if let Some(prev) = prev_ms {
                if pt.time_ms <= prev {
                    return Err(ReturnRampError::UnsortedUnderlyingPoint {
                        prev_ms: format!("{prev:.3}"),
                        current_ms: format!("{:.3}", pt.time_ms),
                    });
                }
            }
            prev_ms = Some(pt.time_ms);
        }
        Ok(Self { points })
    }

    pub fn sample_at(&self, time_ms: f64) -> Result<f64, ReturnRampError> {
        validate_timestamp("原轨采样", time_ms)?;
        let first = match self.points.first() {
            Some(pt) => pt,
            None => return Err(ReturnRampError::EmptyUnderlyingTrack),
        };
        if time_ms <= first.time_ms {
            return Ok(first.value);
        }
        let last = match self.points.last() {
            Some(pt) => pt,
            None => return Err(ReturnRampError::EmptyUnderlyingTrack),
        };
        if time_ms >= last.time_ms {
            return Ok(last.value);
        }
        for pair in self.points.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if time_ms >= left.time_ms && time_ms <= right.time_ms {
                let span = right.time_ms - left.time_ms;
                let t = (time_ms - left.time_ms) / span;
                return Ok(left.value + (right.value - left.value) * t);
            }
        }
        Ok(last.value)
    }

    pub fn point_count(&self) -> usize {
        self.points.len()
    }
}

pub fn eval_curve_weight(
    curve: ReturnCurveKind,
    normalized_progress: f64,
) -> Result<f64, ReturnRampError> {
    validate_param("归一化回落进度", normalized_progress)?;
    let u = normalized_progress;
    let w = match curve {
        ReturnCurveKind::Linear => u,
        ReturnCurveKind::SmoothStep => u * u * (3.0 - 2.0 * u),
        ReturnCurveKind::SmootherStep => u * u * u * (u * (u * 6.0 - 15.0) + 10.0),
    };
    Ok(w.clamp(MIN_PARAM_VALUE, MAX_PARAM_VALUE))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveReturnRamp {
    pub start_ms: f64,
    pub end_ms: f64,
    pub start_value: f64,
    pub curve: ReturnCurveKind,
}

impl ActiveReturnRamp {
    pub fn new(
        start_ms: f64,
        start_value: f64,
        config: &ReturnRampConfig,
    ) -> Result<Self, ReturnRampError> {
        config.validate()?;
        validate_timestamp("松手触发", start_ms)?;
        validate_param("松手起始参数值", start_value)?;
        let end_ms = start_ms + config.return_ms;
        if !end_ms.is_finite() {
            return Err(ReturnRampError::InvalidDuration {
                return_ms: format!("{end_ms}"),
            });
        }
        Ok(Self {
            start_ms,
            end_ms,
            start_value,
            curve: config.curve,
        })
    }

    pub fn progress_at(&self, time_ms: f64) -> Result<f64, ReturnRampError> {
        validate_timestamp("斜坡进度查询", time_ms)?;
        if time_ms <= self.start_ms {
            return Ok(0.0);
        }
        if time_ms >= self.end_ms {
            return Ok(1.0);
        }
        let span = self.end_ms - self.start_ms;
        if span <= 0.0 {
            return Err(ReturnRampError::InvalidDuration {
                return_ms: format!("{span}"),
            });
        }
        Ok(((time_ms - self.start_ms) / span).clamp(0.0, 1.0))
    }

    pub fn blend_weight_at(&self, time_ms: f64) -> Result<f64, ReturnRampError> {
        let progress = self.progress_at(time_ms)?;
        eval_curve_weight(self.curve, progress)
    }

    pub fn evaluate_at(&self, time_ms: f64, underlying_value: f64) -> Result<f64, ReturnRampError> {
        validate_param("底层原轨即时值", underlying_value)?;
        let weight = self.blend_weight_at(time_ms)?;
        let output = self.start_value + (underlying_value - self.start_value) * weight;
        Ok(output.clamp(MIN_PARAM_VALUE, MAX_PARAM_VALUE))
    }

    pub fn is_completed_at(&self, time_ms: f64) -> Result<bool, ReturnRampError> {
        validate_timestamp("斜坡完成判定", time_ms)?;
        Ok(time_ms >= self.end_ms)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchLaneState {
    Following,
    Holding { value: f64, touch_ms: f64 },
    Returning { ramp: ActiveReturnRamp },
}

impl TouchLaneState {
    fn label(self) -> &'static str {
        match self {
            Self::Following => "跟随原轨",
            Self::Holding { .. } => "触摸保持",
            Self::Returning { .. } => "松手回落中",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransitionKind {
    TouchStart,
    TouchMove,
    TouchRelease,
    RetouchInterrupt,
    RampCompleted,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TouchRampEvent {
    pub time_ms: f64,
    pub kind: TransitionKind,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TouchReturnLane {
    lane_id: String,
    config: ReturnRampConfig,
    state: TouchLaneState,
    last_time_ms: Option<f64>,
    last_output: Option<f64>,
    events: Vec<TouchRampEvent>,
}

impl TouchReturnLane {
    pub fn new(lane_id: String, config: ReturnRampConfig) -> Result<Self, ReturnRampError> {
        if lane_id.trim().is_empty() {
            return Err(ReturnRampError::EmptyLaneId);
        }
        config.validate()?;
        Ok(Self {
            lane_id,
            config,
            state: TouchLaneState::Following,
            last_time_ms: None,
            last_output: None,
            events: Vec::new(),
        })
    }

    fn advance_time(&mut self, time_ms: f64) -> Result<(), ReturnRampError> {
        validate_timestamp("事件", time_ms)?;
        if let Some(prev) = self.last_time_ms {
            if time_ms < prev {
                return Err(ReturnRampError::NonMonotonicTimeline {
                    prev_ms: format!("{prev:.3}"),
                    current_ms: format!("{time_ms:.3}"),
                });
            }
        }
        self.last_time_ms = Some(time_ms);
        Ok(())
    }

    pub fn touch_start(&mut self, time_ms: f64, value: f64) -> Result<f64, ReturnRampError> {
        validate_param("触摸起始值", value)?;
        self.advance_time(time_ms)?;
        self.state = TouchLaneState::Holding {
            value,
            touch_ms: time_ms,
        };
        self.last_output = Some(value);
        self.events.push(TouchRampEvent {
            time_ms,
            kind: TransitionKind::TouchStart,
            value,
        });
        Ok(value)
    }

    pub fn touch_move(&mut self, time_ms: f64, value: f64) -> Result<f64, ReturnRampError> {
        validate_param("触摸移动值", value)?;
        if !matches!(self.state, TouchLaneState::Holding { .. }) {
            return Err(ReturnRampError::InvalidStateTransition {
                action: String::from("触摸移动"),
                state: String::from(self.state.label()),
            });
        }
        self.advance_time(time_ms)?;
        self.state = TouchLaneState::Holding {
            value,
            touch_ms: time_ms,
        };
        self.last_output = Some(value);
        self.events.push(TouchRampEvent {
            time_ms,
            kind: TransitionKind::TouchMove,
            value,
        });
        Ok(value)
    }

    pub fn touch_release(&mut self, time_ms: f64) -> Result<ActiveReturnRamp, ReturnRampError> {
        let hold_value = match self.state {
            TouchLaneState::Holding { value, .. } => value,
            other => {
                return Err(ReturnRampError::InvalidStateTransition {
                    action: String::from("松手触发回落"),
                    state: String::from(other.label()),
                });
            }
        };
        self.advance_time(time_ms)?;
        let ramp = ActiveReturnRamp::new(time_ms, hold_value, &self.config)?;
        self.state = TouchLaneState::Returning { ramp };
        self.last_output = Some(hold_value);
        self.events.push(TouchRampEvent {
            time_ms,
            kind: TransitionKind::TouchRelease,
            value: hold_value,
        });
        Ok(ramp)
    }

    pub fn retouch_interrupt(
        &mut self,
        time_ms: f64,
        track: &UnderlyingTrack,
    ) -> Result<f64, ReturnRampError> {
        let ramp = match self.state {
            TouchLaneState::Returning { ramp } => ramp,
            other => {
                return Err(ReturnRampError::InvalidStateTransition {
                    action: String::from("回落期二次触摸打断"),
                    state: String::from(other.label()),
                });
            }
        };
        self.advance_time(time_ms)?;
        let underlying = track.sample_at(time_ms)?;
        let captured = ramp.evaluate_at(time_ms, underlying)?;
        self.state = TouchLaneState::Holding {
            value: captured,
            touch_ms: time_ms,
        };
        self.last_output = Some(captured);
        self.events.push(TouchRampEvent {
            time_ms,
            kind: TransitionKind::RetouchInterrupt,
            value: captured,
        });
        Ok(captured)
    }

    pub fn evaluate(
        &mut self,
        time_ms: f64,
        track: &UnderlyingTrack,
    ) -> Result<f64, ReturnRampError> {
        self.advance_time(time_ms)?;
        let underlying = track.sample_at(time_ms)?;
        let output = match self.state {
            TouchLaneState::Following => underlying,
            TouchLaneState::Holding { value, .. } => value,
            TouchLaneState::Returning { ramp } => {
                let value = ramp.evaluate_at(time_ms, underlying)?;
                if ramp.is_completed_at(time_ms)? {
                    self.state = TouchLaneState::Following;
                    self.events.push(TouchRampEvent {
                        time_ms,
                        kind: TransitionKind::RampCompleted,
                        value: underlying,
                    });
                    underlying
                } else {
                    value
                }
            }
        };
        self.last_output = Some(output);
        Ok(output)
    }

    pub fn lane_id(&self) -> &str {
        &self.lane_id
    }

    pub fn state(&self) -> TouchLaneState {
        self.state
    }

    pub fn last_output(&self) -> Option<f64> {
        self.last_output
    }

    pub fn events(&self) -> &[TouchRampEvent] {
        &self.events
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContinuityReport {
    pub start_value: f64,
    pub start_expected: f64,
    pub end_value: f64,
    pub end_expected: f64,
    pub max_step_delta: f64,
    pub peak_step_time_ms: f64,
    pub sample_count: usize,
}

pub fn verify_ramp_continuity(
    ramp: &ActiveReturnRamp,
    track: &UnderlyingTrack,
    sample_times_ms: &[f64],
    config: &ReturnRampConfig,
) -> Result<ContinuityReport, ReturnRampError> {
    config.validate()?;
    let start_underlying = track.sample_at(ramp.start_ms)?;
    let start_value = ramp.evaluate_at(ramp.start_ms, start_underlying)?;
    let start_delta = (start_value - ramp.start_value).abs();
    if start_delta > config.continuity_epsilon {
        return Err(ReturnRampError::EndpointDiscontinuity {
            side: String::from("起始"),
            expected: format!("{:.6}", ramp.start_value),
            actual: format!("{start_value:.6}"),
            delta: format!("{start_delta:.6}"),
            epsilon: format!("{:.6}", config.continuity_epsilon),
        });
    }

    let end_expected = track.sample_at(ramp.end_ms)?;
    let end_value = ramp.evaluate_at(ramp.end_ms, end_expected)?;
    let end_delta = (end_value - end_expected).abs();
    if end_delta > config.continuity_epsilon {
        return Err(ReturnRampError::EndpointDiscontinuity {
            side: String::from("结束"),
            expected: format!("{end_expected:.6}"),
            actual: format!("{end_value:.6}"),
            delta: format!("{end_delta:.6}"),
            epsilon: format!("{:.6}", config.continuity_epsilon),
        });
    }

    let mut prev_ms: Option<f64> = None;
    let mut prev_val: Option<f64> = None;
    let mut max_step_delta = 0.0_f64;
    let mut peak_step_time_ms = ramp.start_ms;

    for &t_ms in sample_times_ms {
        validate_timestamp("连续性校验采样", t_ms)?;
        if let Some(p_ms) = prev_ms {
            if t_ms < p_ms {
                return Err(ReturnRampError::NonMonotonicTimeline {
                    prev_ms: format!("{p_ms:.3}"),
                    current_ms: format!("{t_ms:.3}"),
                });
            }
        }
        let underlying = track.sample_at(t_ms)?;
        let cur_val = ramp.evaluate_at(t_ms, underlying)?;
        if let Some(p_val) = prev_val {
            let delta = (cur_val - p_val).abs();
            if delta > config.max_jump_delta {
                return Err(ReturnRampError::StepJumpExceeded {
                    time_ms: format!("{t_ms:.3}"),
                    prev_value: format!("{p_val:.6}"),
                    current_value: format!("{cur_val:.6}"),
                    delta: format!("{delta:.6}"),
                    max_delta: format!("{:.6}", config.max_jump_delta),
                });
            }
            if delta > max_step_delta {
                max_step_delta = delta;
                peak_step_time_ms = t_ms;
            }
        }
        prev_ms = Some(t_ms);
        prev_val = Some(cur_val);
    }

    Ok(ContinuityReport {
        start_value,
        start_expected: ramp.start_value,
        end_value,
        end_expected,
        max_step_delta,
        peak_step_time_ms,
        sample_count: sample_times_ms.len(),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchAuditSummary {
    pub total_lanes: usize,
    pub passed_lanes: BTreeSet<String>,
    pub failed_lanes: BTreeMap<String, ReturnRampError>,
}

pub fn audit_lanes_continuity(
    lanes: &BTreeMap<
        String,
        (
            ActiveReturnRamp,
            UnderlyingTrack,
            Vec<f64>,
            ReturnRampConfig,
        ),
    >,
) -> BatchAuditSummary {
    let mut passed_lanes = BTreeSet::new();
    let mut failed_lanes = BTreeMap::new();
    for (lane_id, (ramp, track, times, config)) in lanes {
        match verify_ramp_continuity(ramp, track, times, config) {
            Ok(_) => {
                passed_lanes.insert(lane_id.clone());
            }
            Err(err) => {
                failed_lanes.insert(lane_id.clone(), err);
            }
        }
    }
    BatchAuditSummary {
        total_lanes: lanes.len(),
        passed_lanes,
        failed_lanes,
    }
}

#[cfg(test)]
mod tests;
