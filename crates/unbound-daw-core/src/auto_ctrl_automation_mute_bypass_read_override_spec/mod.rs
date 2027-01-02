use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaneReadState {
    Active,
    MutedBypass,
    ReEnablingRamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StaticHoldSource {
    LastReadCurveValue,
    ManualOverride,
    DefaultParamValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RampCurveShape {
    Linear,
    SmoothStep,
    EqualPower,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneBypassConfig {
    pub ramp_duration_samples: u64,
    pub max_ramp_samples: u64,
    pub jump_threshold: f64,
    pub ramp_curve: RampCurveShape,
    pub default_value: f64,
    pub min_value: f64,
    pub max_value: f64,
}

impl Default for LaneBypassConfig {
    fn default() -> Self {
        Self {
            ramp_duration_samples: 256,
            max_ramp_samples: 48_000,
            jump_threshold: 0.0005,
            ramp_curve: RampCurveShape::SmoothStep,
            default_value: 0.0,
            min_value: 0.0,
            max_value: 1.0,
        }
    }
}

impl LaneBypassConfig {
    pub fn validate(&self) -> Result<(), LaneBypassError> {
        if !self.min_value.is_finite() {
            return Err(LaneBypassError::NonFiniteInput { field: "最小值" });
        }
        if !self.max_value.is_finite() {
            return Err(LaneBypassError::NonFiniteInput { field: "最大值" });
        }
        if self.min_value >= self.max_value {
            return Err(LaneBypassError::InvalidRange {
                min: self.min_value,
                max: self.max_value,
            });
        }
        if !self.default_value.is_finite() {
            return Err(LaneBypassError::NonFiniteInput { field: "默认值" });
        }
        if self.default_value < self.min_value || self.default_value > self.max_value {
            return Err(LaneBypassError::ValueOutOfRange {
                value: self.default_value,
                min: self.min_value,
                max: self.max_value,
            });
        }
        if !self.jump_threshold.is_finite() || self.jump_threshold < 0.0 {
            return Err(LaneBypassError::InvalidJumpThreshold {
                threshold: self.jump_threshold,
            });
        }
        if self.max_ramp_samples == 0
            || self.ramp_duration_samples == 0
            || self.ramp_duration_samples > self.max_ramp_samples
        {
            return Err(LaneBypassError::InvalidRampDuration {
                duration: self.ramp_duration_samples,
                max: self.max_ramp_samples,
            });
        }
        Ok(())
    }

    pub fn clamp_value(&self, value: f64) -> (f64, bool) {
        if value < self.min_value {
            (self.min_value, true)
        } else if value > self.max_value {
            (self.max_value, true)
        } else {
            (value, false)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LaneBypassError {
    InvalidRange { min: f64, max: f64 },
    ValueOutOfRange { value: f64, min: f64, max: f64 },
    InvalidRampDuration { duration: u64, max: u64 },
    InvalidJumpThreshold { threshold: f64 },
    NonFiniteInput { field: &'static str },
    LaneNotFound { lane_id: u64 },
    DuplicateLane { lane_id: u64 },
    MissingManualValue { lane_id: u64 },
    InvalidSampleStep { step: u64 },
}

impl fmt::Display for LaneBypassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange { min, max } => {
                write!(f, "参数取值区间无效：最小值 {min} 必须小于最大值 {max}")
            }
            Self::ValueOutOfRange { value, min, max } => {
                write!(f, "参数值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidRampDuration { duration, max } => {
                write!(f, "平滑接管时长 {duration} 采样点无效，必须位于 1..={max}")
            }
            Self::InvalidJumpThreshold { threshold } => {
                write!(f, "防跳变阈值 {threshold} 无效，必须为非负有限数值")
            }
            Self::NonFiniteInput { field } => {
                write!(f, "输入字段「{field}」不是有限数值")
            }
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到编号为 {lane_id} 的自动化轨")
            }
            Self::DuplicateLane { lane_id } => {
                write!(f, "编号为 {lane_id} 的自动化轨已存在，不能重复注册")
            }
            Self::MissingManualValue { lane_id } => {
                write!(f, "自动化轨 {lane_id} 选择手动覆盖保持时必须提供静态值")
            }
            Self::InvalidSampleStep { step } => {
                write!(f, "采样步进 {step} 无效，必须大于 0")
            }
        }
    }
}

impl Error for LaneBypassError {}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneRuntimeSnapshot {
    pub lane_id: u64,
    pub state: LaneReadState,
    pub hold_source: Option<StaticHoldSource>,
    pub held_value: f64,
    pub last_output_value: f64,
    pub ramp_start_value: f64,
    pub ramp_target_value: f64,
    pub ramp_elapsed_samples: u64,
    pub ramp_total_samples: u64,
    pub bypass_count: u64,
    pub takeover_ramp_count: u64,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluationOutput {
    pub lane_id: u64,
    pub output_value: f64,
    pub state: LaneReadState,
    pub did_clamp: bool,
    pub completed_takeover: bool,
    pub delta_from_previous: f64,
}

#[derive(Debug, Clone)]
struct LaneEntry {
    config: LaneBypassConfig,
    snapshot: LaneRuntimeSnapshot,
}

impl LaneEntry {
    fn new(lane_id: u64, config: LaneBypassConfig) -> Self {
        let initial = config.default_value;
        Self {
            config,
            snapshot: LaneRuntimeSnapshot {
                lane_id,
                state: LaneReadState::Active,
                hold_source: None,
                held_value: initial,
                last_output_value: initial,
                ramp_start_value: initial,
                ramp_target_value: initial,
                ramp_elapsed_samples: 0,
                ramp_total_samples: 0,
                bypass_count: 0,
                takeover_ramp_count: 0,
                revision: 0,
            },
        }
    }

    fn bump_revision(&mut self) {
        self.snapshot.revision = self.snapshot.revision.saturating_add(1);
    }
}

pub fn shape_ramp_progress(elapsed: u64, total: u64, curve: RampCurveShape) -> f64 {
    if total == 0 || elapsed >= total {
        return 1.0;
    }
    let ratio = (elapsed as f64 / total as f64).clamp(0.0, 1.0);
    let shaped = match curve {
        RampCurveShape::Linear => ratio,
        RampCurveShape::SmoothStep => ratio * ratio * (3.0 - 2.0 * ratio),
        RampCurveShape::EqualPower => (ratio * FRAC_PI_2).sin(),
    };
    shaped.clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Default)]
pub struct AutomationMuteBypassRegistry {
    lanes: BTreeMap<u64, LaneEntry>,
    bypassed: BTreeSet<u64>,
}

impl AutomationMuteBypassRegistry {
    pub fn new() -> Self {
        Self {
            lanes: BTreeMap::new(),
            bypassed: BTreeSet::new(),
        }
    }

    pub fn register_lane(
        &mut self,
        lane_id: u64,
        config: LaneBypassConfig,
    ) -> Result<(), LaneBypassError> {
        config.validate()?;
        if self.lanes.contains_key(&lane_id) {
            return Err(LaneBypassError::DuplicateLane { lane_id });
        }
        self.lanes.insert(lane_id, LaneEntry::new(lane_id, config));
        Ok(())
    }

    pub fn unregister_lane(
        &mut self,
        lane_id: u64,
    ) -> Result<LaneRuntimeSnapshot, LaneBypassError> {
        let Some(entry) = self.lanes.remove(&lane_id) else {
            return Err(LaneBypassError::LaneNotFound { lane_id });
        };
        self.bypassed.remove(&lane_id);
        Ok(entry.snapshot)
    }

    pub fn mute_bypass_lane(
        &mut self,
        lane_id: u64,
        source: StaticHoldSource,
        manual_value: Option<f64>,
    ) -> Result<LaneRuntimeSnapshot, LaneBypassError> {
        let Some(entry) = self.lanes.get_mut(&lane_id) else {
            return Err(LaneBypassError::LaneNotFound { lane_id });
        };
        let held = match source {
            StaticHoldSource::LastReadCurveValue => entry.snapshot.last_output_value,
            StaticHoldSource::DefaultParamValue => entry.config.default_value,
            StaticHoldSource::ManualOverride => {
                let Some(value) = manual_value else {
                    return Err(LaneBypassError::MissingManualValue { lane_id });
                };
                if !value.is_finite() {
                    return Err(LaneBypassError::NonFiniteInput {
                        field: "静态保持值",
                    });
                }
                if value < entry.config.min_value || value > entry.config.max_value {
                    return Err(LaneBypassError::ValueOutOfRange {
                        value,
                        min: entry.config.min_value,
                        max: entry.config.max_value,
                    });
                }
                value
            }
        };
        entry.snapshot.state = LaneReadState::MutedBypass;
        entry.snapshot.hold_source = Some(source);
        entry.snapshot.held_value = held;
        entry.snapshot.last_output_value = held;
        entry.snapshot.ramp_start_value = held;
        entry.snapshot.ramp_target_value = held;
        entry.snapshot.ramp_elapsed_samples = 0;
        entry.snapshot.ramp_total_samples = 0;
        entry.snapshot.bypass_count = entry.snapshot.bypass_count.saturating_add(1);
        entry.bump_revision();
        self.bypassed.insert(lane_id);
        Ok(entry.snapshot.clone())
    }

    pub fn update_static_hold(
        &mut self,
        lane_id: u64,
        manual_value: f64,
    ) -> Result<LaneRuntimeSnapshot, LaneBypassError> {
        let Some(entry) = self.lanes.get_mut(&lane_id) else {
            return Err(LaneBypassError::LaneNotFound { lane_id });
        };
        if !manual_value.is_finite() {
            return Err(LaneBypassError::NonFiniteInput {
                field: "静态保持值",
            });
        }
        if manual_value < entry.config.min_value || manual_value > entry.config.max_value {
            return Err(LaneBypassError::ValueOutOfRange {
                value: manual_value,
                min: entry.config.min_value,
                max: entry.config.max_value,
            });
        }
        entry.snapshot.state = LaneReadState::MutedBypass;
        entry.snapshot.hold_source = Some(StaticHoldSource::ManualOverride);
        entry.snapshot.held_value = manual_value;
        entry.snapshot.last_output_value = manual_value;
        entry.snapshot.ramp_start_value = manual_value;
        entry.snapshot.ramp_target_value = manual_value;
        entry.snapshot.ramp_elapsed_samples = 0;
        entry.snapshot.ramp_total_samples = 0;
        entry.bump_revision();
        self.bypassed.insert(lane_id);
        Ok(entry.snapshot.clone())
    }

    pub fn re_enable_lane(
        &mut self,
        lane_id: u64,
        current_curve_value: f64,
    ) -> Result<LaneRuntimeSnapshot, LaneBypassError> {
        if !current_curve_value.is_finite() {
            return Err(LaneBypassError::NonFiniteInput {
                field: "当前曲线值",
            });
        }
        let Some(entry) = self.lanes.get_mut(&lane_id) else {
            return Err(LaneBypassError::LaneNotFound { lane_id });
        };
        let (target, _) = entry.config.clamp_value(current_curve_value);
        let start = entry.snapshot.last_output_value;
        let diff = (target - start).abs();
        self.bypassed.remove(&lane_id);

        if entry.snapshot.state == LaneReadState::Active {
            return Ok(entry.snapshot.clone());
        }

        if diff <= entry.config.jump_threshold {
            entry.snapshot.state = LaneReadState::Active;
            entry.snapshot.hold_source = None;
            entry.snapshot.held_value = target;
            entry.snapshot.last_output_value = target;
            entry.snapshot.ramp_start_value = target;
            entry.snapshot.ramp_target_value = target;
            entry.snapshot.ramp_elapsed_samples = 0;
            entry.snapshot.ramp_total_samples = 0;
        } else {
            entry.snapshot.state = LaneReadState::ReEnablingRamp;
            entry.snapshot.hold_source = None;
            entry.snapshot.ramp_start_value = start;
            entry.snapshot.ramp_target_value = target;
            entry.snapshot.ramp_elapsed_samples = 0;
            entry.snapshot.ramp_total_samples = entry.config.ramp_duration_samples;
            entry.snapshot.takeover_ramp_count =
                entry.snapshot.takeover_ramp_count.saturating_add(1);
        }
        entry.bump_revision();
        Ok(entry.snapshot.clone())
    }

    pub fn evaluate_sample(
        &mut self,
        lane_id: u64,
        curve_value: f64,
        advance_samples: u64,
    ) -> Result<EvaluationOutput, LaneBypassError> {
        if advance_samples == 0 {
            return Err(LaneBypassError::InvalidSampleStep {
                step: advance_samples,
            });
        }
        if !curve_value.is_finite() {
            return Err(LaneBypassError::NonFiniteInput {
                field: "曲线采样值",
            });
        }
        let Some(entry) = self.lanes.get_mut(&lane_id) else {
            return Err(LaneBypassError::LaneNotFound { lane_id });
        };

        let previous = entry.snapshot.last_output_value;
        let (clamped_curve, did_clamp_curve) = entry.config.clamp_value(curve_value);
        let mut completed_takeover = false;

        let (output_value, did_clamp) = match entry.snapshot.state {
            LaneReadState::Active => {
                entry.snapshot.held_value = clamped_curve;
                (clamped_curve, did_clamp_curve)
            }
            LaneReadState::MutedBypass => (entry.snapshot.held_value, false),
            LaneReadState::ReEnablingRamp => {
                entry.snapshot.ramp_target_value = clamped_curve;
                let elapsed = entry
                    .snapshot
                    .ramp_elapsed_samples
                    .saturating_add(advance_samples);
                let total = entry.snapshot.ramp_total_samples;
                if elapsed >= total {
                    entry.snapshot.state = LaneReadState::Active;
                    entry.snapshot.held_value = clamped_curve;
                    entry.snapshot.ramp_elapsed_samples = total;
                    entry.snapshot.ramp_start_value = clamped_curve;
                    entry.bump_revision();
                    completed_takeover = true;
                    (clamped_curve, did_clamp_curve)
                } else {
                    entry.snapshot.ramp_elapsed_samples = elapsed;
                    let progress = shape_ramp_progress(elapsed, total, entry.config.ramp_curve);
                    let start = entry.snapshot.ramp_start_value;
                    let blended = start + (clamped_curve - start) * progress;
                    let (clamped_out, clamped_flag) = entry.config.clamp_value(blended);
                    entry.snapshot.held_value = clamped_out;
                    (clamped_out, clamped_flag || did_clamp_curve)
                }
            }
        };

        entry.snapshot.last_output_value = output_value;
        Ok(EvaluationOutput {
            lane_id,
            output_value,
            state: entry.snapshot.state,
            did_clamp,
            completed_takeover,
            delta_from_previous: output_value - previous,
        })
    }

    pub fn evaluate_block(
        &mut self,
        lane_id: u64,
        curve_samples: &[f64],
    ) -> Result<Vec<EvaluationOutput>, LaneBypassError> {
        let mut results = Vec::with_capacity(curve_samples.len());
        for &sample in curve_samples {
            results.push(self.evaluate_sample(lane_id, sample, 1)?);
        }
        Ok(results)
    }

    pub fn snapshot(&self, lane_id: u64) -> Result<LaneRuntimeSnapshot, LaneBypassError> {
        let Some(entry) = self.lanes.get(&lane_id) else {
            return Err(LaneBypassError::LaneNotFound { lane_id });
        };
        Ok(entry.snapshot.clone())
    }

    pub fn bypassed_lanes(&self) -> &BTreeSet<u64> {
        &self.bypassed
    }

    pub fn active_lane_count(&self) -> usize {
        self.lanes
            .values()
            .filter(|entry| entry.snapshot.state == LaneReadState::Active)
            .count()
    }

    pub fn mute_all_lanes(&mut self, source: StaticHoldSource) -> Result<usize, LaneBypassError> {
        let ids: Vec<u64> = self.lanes.keys().copied().collect();
        let mut count = 0usize;
        for id in ids {
            let manual = match source {
                StaticHoldSource::ManualOverride => {
                    let Some(entry) = self.lanes.get(&id) else {
                        return Err(LaneBypassError::LaneNotFound { lane_id: id });
                    };
                    Some(entry.snapshot.held_value)
                }
                _ => None,
            };
            self.mute_bypass_lane(id, source, manual)?;
            count = count.saturating_add(1);
        }
        Ok(count)
    }

    pub fn re_enable_all_lanes(
        &mut self,
        curve_values: &BTreeMap<u64, f64>,
    ) -> Result<usize, LaneBypassError> {
        let ids: Vec<u64> = self.bypassed.iter().copied().collect();
        let mut count = 0usize;
        for id in ids {
            let Some(entry) = self.lanes.get(&id) else {
                return Err(LaneBypassError::LaneNotFound { lane_id: id });
            };
            let curve_val = curve_values
                .get(&id)
                .copied()
                .unwrap_or(entry.snapshot.held_value);
            self.re_enable_lane(id, curve_val)?;
            count = count.saturating_add(1);
        }
        Ok(count)
    }

    pub fn reset_lane_to_default(
        &mut self,
        lane_id: u64,
    ) -> Result<LaneRuntimeSnapshot, LaneBypassError> {
        let Some(entry) = self.lanes.get_mut(&lane_id) else {
            return Err(LaneBypassError::LaneNotFound { lane_id });
        };
        let default_value = entry.config.default_value;
        entry.snapshot.state = LaneReadState::Active;
        entry.snapshot.hold_source = None;
        entry.snapshot.held_value = default_value;
        entry.snapshot.last_output_value = default_value;
        entry.snapshot.ramp_start_value = default_value;
        entry.snapshot.ramp_target_value = default_value;
        entry.snapshot.ramp_elapsed_samples = 0;
        entry.snapshot.ramp_total_samples = 0;
        entry.bump_revision();
        self.bypassed.remove(&lane_id);
        Ok(entry.snapshot.clone())
    }
}

#[cfg(test)]
mod tests;
