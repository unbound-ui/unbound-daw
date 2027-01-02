use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyDetectionMode {
    Peak,
    Rms,
    TruePeak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DuckingSlopeCurve {
    Linear,
    Logarithmic,
    Exponential,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SidechainPolarity {
    InverseDucking,
    ForwardBoost,
    BipolarOffset,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModTargetParam {
    pub route_id: u64,
    pub target_track_id: u64,
    pub target_param_id: u64,
    pub param_name: String,
    pub range_min: f64,
    pub range_max: f64,
    pub baseline_value: f64,
}

impl ModTargetParam {
    pub fn validate(&self) -> Result<(), SidechainModSpecError> {
        if self.route_id == 0 {
            return Err(SidechainModSpecError::InvalidIdentifier {
                field: "route_id",
                value: self.route_id,
            });
        }
        if self.target_track_id == 0 {
            return Err(SidechainModSpecError::InvalidIdentifier {
                field: "target_track_id",
                value: self.target_track_id,
            });
        }
        if self.target_param_id == 0 {
            return Err(SidechainModSpecError::InvalidIdentifier {
                field: "target_param_id",
                value: self.target_param_id,
            });
        }
        if self.param_name.trim().is_empty() {
            return Err(SidechainModSpecError::EmptyParamName);
        }
        if !self.range_min.is_finite()
            || !self.range_max.is_finite()
            || !self.baseline_value.is_finite()
        {
            return Err(SidechainModSpecError::NonFiniteValue {
                field: "target_param",
            });
        }
        if self.range_min >= self.range_max {
            return Err(SidechainModSpecError::InvalidRange {
                min: self.range_min,
                max: self.range_max,
            });
        }
        if self.baseline_value < self.range_min || self.baseline_value > self.range_max {
            return Err(SidechainModSpecError::ValueOutOfRange {
                field: "baseline_value",
                value: self.baseline_value,
                min: self.range_min,
                max: self.range_max,
            });
        }
        Ok(())
    }

    pub fn span(&self) -> f64 {
        self.range_max - self.range_min
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThresholdMappingDepth {
    pub threshold_db: f64,
    pub knee_db: f64,
    pub ratio: f64,
    pub max_depth_norm: f64,
    pub floor_value_ratio: f64,
}

impl ThresholdMappingDepth {
    pub fn validate(&self) -> Result<(), SidechainModSpecError> {
        check_range("threshold_db", self.threshold_db, -80.0, 0.0)?;
        check_range("knee_db", self.knee_db, 0.0, 24.0)?;
        check_range("ratio", self.ratio, 1.0, 64.0)?;
        check_range("max_depth_norm", self.max_depth_norm, 0.0, 1.0)?;
        check_range("floor_value_ratio", self.floor_value_ratio, 0.0, 1.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeTimingSpec {
    pub lookahead_ms: f64,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub sample_rate_hz: u32,
}

impl EnvelopeTimingSpec {
    pub fn validate(&self) -> Result<(), SidechainModSpecError> {
        check_range("lookahead_ms", self.lookahead_ms, 0.0, 50.0)?;
        check_range("attack_ms", self.attack_ms, 0.1, 2000.0)?;
        check_range("hold_ms", self.hold_ms, 0.0, 5000.0)?;
        check_range("release_ms", self.release_ms, 1.0, 10000.0)?;
        if self.sample_rate_hz < 8000 || self.sample_rate_hz > 384000 {
            return Err(SidechainModSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InverseDuckingSlopeSpec {
    pub curve: DuckingSlopeCurve,
    pub slope_exponent: f64,
    pub invert_knee_smoothing: bool,
    pub max_slope_per_ms: f64,
}

impl InverseDuckingSlopeSpec {
    pub fn validate(&self) -> Result<(), SidechainModSpecError> {
        check_range("slope_exponent", self.slope_exponent, 0.25, 8.0)?;
        if !self.max_slope_per_ms.is_finite() || self.max_slope_per_ms <= 0.0 {
            return Err(SidechainModSpecError::InvalidSlopeRate {
                value: self.max_slope_per_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainKeyModBinding {
    pub source_key_track_id: u64,
    pub target: ModTargetParam,
    pub detection_mode: KeyDetectionMode,
    pub polarity: SidechainPolarity,
    pub depth: ThresholdMappingDepth,
    pub timing: EnvelopeTimingSpec,
    pub slope: InverseDuckingSlopeSpec,
    pub enabled: bool,
    pub allow_self_key: bool,
    pub priority: u16,
}

impl SidechainKeyModBinding {
    pub fn validate(&self) -> Result<(), SidechainModSpecError> {
        if self.source_key_track_id == 0 {
            return Err(SidechainModSpecError::InvalidIdentifier {
                field: "source_key_track_id",
                value: self.source_key_track_id,
            });
        }
        self.target.validate()?;
        if !self.allow_self_key && self.source_key_track_id == self.target.target_track_id {
            return Err(SidechainModSpecError::SelfKeyForbidden {
                track_id: self.source_key_track_id,
            });
        }
        self.depth.validate()?;
        self.timing.validate()?;
        self.slope.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainModFrameInput {
    pub sample_index: u64,
    pub key_level_db: f64,
    pub delta_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainModFrameState {
    pub last_sample_index: Option<u64>,
    pub envelope_norm: f64,
    pub hold_remaining_ms: f64,
    pub last_shaped_ducking_norm: f64,
    pub last_target_value: f64,
    pub ducking_active: bool,
}

impl SidechainModFrameState {
    pub fn from_baseline(baseline_value: f64) -> Self {
        Self {
            last_sample_index: None,
            envelope_norm: 0.0,
            hold_remaining_ms: 0.0,
            last_shaped_ducking_norm: 0.0,
            last_target_value: baseline_value,
            ducking_active: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainModFrameOutput {
    pub sample_index: u64,
    pub over_threshold_db: f64,
    pub mapped_depth_norm: f64,
    pub raw_envelope_norm: f64,
    pub shaped_ducking_norm: f64,
    pub clamped_delta_norm: f64,
    pub modulated_value: f64,
    pub ducking_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SidechainModSpecError {
    InvalidIdentifier {
        field: &'static str,
        value: u64,
    },
    EmptyParamName,
    NonFiniteValue {
        field: &'static str,
    },
    InvalidRange {
        min: f64,
        max: f64,
    },
    ValueOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidSlopeRate {
        value: f64,
    },
    SelfKeyForbidden {
        track_id: u64,
    },
    DuplicateRoute {
        route_id: u64,
    },
    RouteNotFound {
        route_id: u64,
    },
    SampleIndexRegression {
        route_id: u64,
        previous: u64,
        current: u64,
    },
    InvalidFrameDelta {
        delta_ms: f64,
    },
    RouteCapacityExceeded {
        limit: usize,
    },
}

impl fmt::Display for SidechainModSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier { field, value } => {
                write!(f, "侧链调制字段 {field} 的标识符无效：{value}，必须大于 0")
            }
            Self::EmptyParamName => write!(f, "目标参数名称不能为空"),
            Self::NonFiniteValue { field } => {
                write!(f, "侧链调制字段 {field} 包含非有限数值")
            }
            Self::InvalidRange { min, max } => {
                write!(f, "目标参数区间无效：下限 {min} 必须小于上限 {max}")
            }
            Self::ValueOutOfRange {
                field,
                value,
                min,
                max,
            } => write!(
                f,
                "侧链调制字段 {field} 超出合法区间：当前值 {value}，允许范围 [{min}, {max}]"
            ),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率 {sample_rate_hz} Hz 超出支持范围 [8000, 384000]")
            }
            Self::InvalidSlopeRate { value } => {
                write!(f, "反相闪避最大斜率变化率无效：{value}，必须为有限正数")
            }
            Self::SelfKeyForbidden { track_id } => {
                write!(
                    f,
                    "轨道 {track_id} 禁止在未授权自触发时将自身作为侧链键控源"
                )
            }
            Self::DuplicateRoute { route_id } => {
                write!(f, "侧链键控调制路由 {route_id} 已存在，禁止重复注册")
            }
            Self::RouteNotFound { route_id } => {
                write!(f, "未找到侧链键控调制路由 {route_id}")
            }
            Self::SampleIndexRegression {
                route_id,
                previous,
                current,
            } => write!(
                f,
                "路由 {route_id} 的采样序号倒退：上一帧 {previous}，当前帧 {current}"
            ),
            Self::InvalidFrameDelta { delta_ms } => {
                write!(f, "帧时间间隔无效：{delta_ms} ms，必须为有限非负数")
            }
            Self::RouteCapacityExceeded { limit } => {
                write!(f, "侧链键控调制路由数量已达上限 {limit}")
            }
        }
    }
}

impl Error for SidechainModSpecError {}

fn check_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), SidechainModSpecError> {
    if !value.is_finite() {
        return Err(SidechainModSpecError::NonFiniteValue { field });
    }
    if value < min || value > max {
        return Err(SidechainModSpecError::ValueOutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub fn evaluate_threshold_mapping(
    depth: &ThresholdMappingDepth,
    key_level_db: f64,
) -> Result<(f64, f64), SidechainModSpecError> {
    depth.validate()?;
    if !key_level_db.is_finite() {
        return Err(SidechainModSpecError::NonFiniteValue {
            field: "key_level_db",
        });
    }

    let half_knee = depth.knee_db * 0.5;
    let delta_db = key_level_db - depth.threshold_db;
    let over_threshold_db = if depth.knee_db > 0.0 && delta_db > -half_knee && delta_db < half_knee
    {
        let shifted = delta_db + half_knee;
        (shifted * shifted) / (2.0 * depth.knee_db)
    } else if delta_db >= half_knee {
        delta_db
    } else {
        0.0
    };

    if over_threshold_db <= 0.0 {
        return Ok((0.0, 0.0));
    }

    let reduction_factor = 1.0 - (1.0 / depth.ratio);
    let headroom_db = (0.0 - depth.threshold_db).max(1.0);
    let normalized_over = ((over_threshold_db * reduction_factor) / headroom_db).clamp(0.0, 1.0);
    let mapped_depth_norm =
        (normalized_over * depth.max_depth_norm).clamp(0.0, depth.max_depth_norm);
    Ok((over_threshold_db, mapped_depth_norm))
}

pub fn shape_inverse_ducking_slope(
    spec: &InverseDuckingSlopeSpec,
    raw_env_norm: f64,
) -> Result<f64, SidechainModSpecError> {
    spec.validate()?;
    check_range("raw_env_norm", raw_env_norm, 0.0, 1.0)?;

    let shaped = match spec.curve {
        DuckingSlopeCurve::Linear => raw_env_norm,
        DuckingSlopeCurve::Logarithmic => {
            let scale = spec.slope_exponent + 1.0;
            ((raw_env_norm * spec.slope_exponent) + 1.0).ln() / scale.ln()
        }
        DuckingSlopeCurve::Exponential => raw_env_norm.powf(spec.slope_exponent),
        DuckingSlopeCurve::SCurve => {
            let smooth = raw_env_norm * raw_env_norm * (3.0 - 2.0 * raw_env_norm);
            smooth.powf(spec.slope_exponent)
        }
    };

    let adjusted = if spec.invert_knee_smoothing {
        1.0 - (1.0 - shaped.clamp(0.0, 1.0)).powf(1.0 / spec.slope_exponent.max(0.25))
    } else {
        shaped
    };
    Ok(adjusted.clamp(0.0, 1.0))
}

fn smoothing_coeff(time_ms: f64, delta_ms: f64) -> f64 {
    if delta_ms <= 0.0 || time_ms <= 0.0 {
        return 1.0;
    }
    (1.0 - (-delta_ms / time_ms).exp()).clamp(0.0, 1.0)
}

#[derive(Debug, Clone)]
pub struct SidechainKeyDuckingRegistry {
    max_routes: usize,
    bindings: BTreeMap<u64, SidechainKeyModBinding>,
    states: BTreeMap<u64, SidechainModFrameState>,
    target_param_ids: BTreeSet<u64>,
}

impl Default for SidechainKeyDuckingRegistry {
    fn default() -> Self {
        Self::new(256)
    }
}

impl SidechainKeyDuckingRegistry {
    pub fn new(max_routes: usize) -> Self {
        Self {
            max_routes,
            bindings: BTreeMap::new(),
            states: BTreeMap::new(),
            target_param_ids: BTreeSet::new(),
        }
    }

    pub fn count(&self) -> usize {
        self.bindings.len()
    }

    pub fn target_param_ids(&self) -> &BTreeSet<u64> {
        &self.target_param_ids
    }

    pub fn get(&self, route_id: u64) -> Option<&SidechainKeyModBinding> {
        self.bindings.get(&route_id)
    }

    pub fn state(&self, route_id: u64) -> Option<&SidechainModFrameState> {
        self.states.get(&route_id)
    }

    pub fn active_routes(&self) -> Vec<u64> {
        self.bindings
            .iter()
            .filter(|(_, binding)| binding.enabled)
            .map(|(route_id, _)| *route_id)
            .collect()
    }

    pub fn register(
        &mut self,
        binding: SidechainKeyModBinding,
    ) -> Result<(), SidechainModSpecError> {
        binding.validate()?;
        if self.bindings.contains_key(&binding.target.route_id) {
            return Err(SidechainModSpecError::DuplicateRoute {
                route_id: binding.target.route_id,
            });
        }
        if self.bindings.len() >= self.max_routes {
            return Err(SidechainModSpecError::RouteCapacityExceeded {
                limit: self.max_routes,
            });
        }
        let route_id = binding.target.route_id;
        let baseline = binding.target.baseline_value;
        let param_id = binding.target.target_param_id;
        self.target_param_ids.insert(param_id);
        self.states
            .insert(route_id, SidechainModFrameState::from_baseline(baseline));
        self.bindings.insert(route_id, binding);
        Ok(())
    }

    pub fn remove(
        &mut self,
        route_id: u64,
    ) -> Result<SidechainKeyModBinding, SidechainModSpecError> {
        let removed = self
            .bindings
            .remove(&route_id)
            .ok_or(SidechainModSpecError::RouteNotFound { route_id })?;
        self.states.remove(&route_id);
        let still_used = self
            .bindings
            .values()
            .any(|item| item.target.target_param_id == removed.target.target_param_id);
        if !still_used {
            self.target_param_ids
                .remove(&removed.target.target_param_id);
        }
        Ok(removed)
    }

    pub fn reset_route_state(&mut self, route_id: u64) -> Result<(), SidechainModSpecError> {
        let binding = self
            .bindings
            .get(&route_id)
            .ok_or(SidechainModSpecError::RouteNotFound { route_id })?;
        self.states.insert(
            route_id,
            SidechainModFrameState::from_baseline(binding.target.baseline_value),
        );
        Ok(())
    }

    pub fn step_route(
        &mut self,
        route_id: u64,
        input: &SidechainModFrameInput,
    ) -> Result<SidechainModFrameOutput, SidechainModSpecError> {
        if !input.delta_ms.is_finite() || input.delta_ms < 0.0 {
            return Err(SidechainModSpecError::InvalidFrameDelta {
                delta_ms: input.delta_ms,
            });
        }
        let binding = self
            .bindings
            .get(&route_id)
            .ok_or(SidechainModSpecError::RouteNotFound { route_id })?
            .clone();
        let state = self
            .states
            .get_mut(&route_id)
            .ok_or(SidechainModSpecError::RouteNotFound { route_id })?;

        if let Some(previous) = state.last_sample_index
            && input.sample_index < previous
        {
            return Err(SidechainModSpecError::SampleIndexRegression {
                route_id,
                previous,
                current: input.sample_index,
            });
        }

        if !binding.enabled {
            state.last_sample_index = Some(input.sample_index);
            state.envelope_norm = 0.0;
            state.hold_remaining_ms = 0.0;
            state.last_shaped_ducking_norm = 0.0;
            state.last_target_value = binding.target.baseline_value;
            state.ducking_active = false;
            return Ok(SidechainModFrameOutput {
                sample_index: input.sample_index,
                over_threshold_db: 0.0,
                mapped_depth_norm: 0.0,
                raw_envelope_norm: 0.0,
                shaped_ducking_norm: 0.0,
                clamped_delta_norm: 0.0,
                modulated_value: binding.target.baseline_value,
                ducking_active: false,
            });
        }

        let (over_threshold_db, mapped_depth_norm) =
            evaluate_threshold_mapping(&binding.depth, input.key_level_db)?;

        let next_env = if mapped_depth_norm > state.envelope_norm {
            state.hold_remaining_ms = binding.timing.hold_ms;
            let coeff = smoothing_coeff(binding.timing.attack_ms, input.delta_ms);
            state.envelope_norm + (mapped_depth_norm - state.envelope_norm) * coeff
        } else if state.hold_remaining_ms > 0.0 {
            state.hold_remaining_ms = (state.hold_remaining_ms - input.delta_ms).max(0.0);
            state.envelope_norm
        } else {
            let coeff = smoothing_coeff(binding.timing.release_ms, input.delta_ms);
            state.envelope_norm + (mapped_depth_norm - state.envelope_norm) * coeff
        };

        let raw_envelope_norm = next_env.clamp(0.0, 1.0);
        let target_shaped = shape_inverse_ducking_slope(&binding.slope, raw_envelope_norm)?;
        let max_delta = binding.slope.max_slope_per_ms * input.delta_ms;
        let unclamped_delta = target_shaped - state.last_shaped_ducking_norm;
        let clamped_delta_norm = if max_delta > 0.0 {
            unclamped_delta.clamp(-max_delta, max_delta)
        } else {
            0.0
        };
        let shaped_ducking_norm =
            (state.last_shaped_ducking_norm + clamped_delta_norm).clamp(0.0, 1.0);

        let span = binding.target.span();
        let floor_value = binding.target.range_min + span * binding.depth.floor_value_ratio;
        let modulated_value = match binding.polarity {
            SidechainPolarity::InverseDucking => {
                let candidate = binding.target.baseline_value - shaped_ducking_norm * span;
                candidate.clamp(floor_value, binding.target.range_max)
            }
            SidechainPolarity::ForwardBoost => {
                let candidate = binding.target.baseline_value + shaped_ducking_norm * span;
                candidate.clamp(binding.target.range_min, binding.target.range_max)
            }
            SidechainPolarity::BipolarOffset => {
                let centered = (shaped_ducking_norm * 2.0 - 1.0) * (span * 0.5);
                (binding.target.baseline_value + centered)
                    .clamp(binding.target.range_min, binding.target.range_max)
            }
        };

        let ducking_active = shaped_ducking_norm > 0.0 || over_threshold_db > 0.0;
        state.last_sample_index = Some(input.sample_index);
        state.envelope_norm = raw_envelope_norm;
        state.last_shaped_ducking_norm = shaped_ducking_norm;
        state.last_target_value = modulated_value;
        state.ducking_active = ducking_active;

        Ok(SidechainModFrameOutput {
            sample_index: input.sample_index,
            over_threshold_db,
            mapped_depth_norm,
            raw_envelope_norm,
            shaped_ducking_norm,
            clamped_delta_norm,
            modulated_value,
            ducking_active,
        })
    }

    pub fn build_audit_snapshot(&self) -> BTreeMap<u64, SidechainModFrameState> {
        self.states.clone()
    }
}

#[cfg(test)]
mod tests;
