use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_RETURN_TIME_MS: u32 = 250;
const MAX_RETURN_TIME_MS: u32 = 10_000;
const DEFAULT_MAX_SLOPE_PER_SEC: f64 = 4.0;
const DEFAULT_SNAP_EPSILON: f64 = 0.0005;
const DEFAULT_EMPTY_CURVE_VALUE: f64 = 0.5;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const EXPONENTIAL_DECAY_K: f64 = 5.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TouchLatchWriteError {
    InvalidTimeRange { start_sample: u64, end_sample: u64 },
    NonFiniteValue { field: &'static str },
    NormalizedValueOutOfRange { detail: String },
    InvalidReleaseSlope { detail: String },
    InvalidReturnDuration { duration_ms: u32 },
    InvalidSnapEpsilon { detail: String },
    EmptyLaneId,
    LaneNotFound { lane_id: String },
    InvalidSampleRate { sample_rate_hz: u32 },
    PunchRangeMismatch { detail: String },
    TransportStopped,
    TouchNotActive { lane_id: String },
    BoundaryConflict { position_sample: u64 },
}

impl fmt::Display for TouchLatchWriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeRange {
                start_sample,
                end_sample,
            } => write!(
                f,
                "无效时间范围：起始采样 {start_sample} 大于结束采样 {end_sample}"
            ),
            Self::NonFiniteValue { field } => {
                write!(f, "字段 `{field}` 存在非有限浮点数")
            }
            Self::NormalizedValueOutOfRange { detail } => {
                write!(f, "归一化参数值超出 [0.0, 1.0] 范围：{detail}")
            }
            Self::InvalidReleaseSlope { detail } => {
                write!(f, "无效的释放回弹斜率参数：{detail}")
            }
            Self::InvalidReturnDuration { duration_ms } => {
                write!(
                    f,
                    "释放回弹时长 {duration_ms} 毫秒超出允许范围 [0, {MAX_RETURN_TIME_MS}]"
                )
            }
            Self::InvalidSnapEpsilon { detail } => {
                write!(f, "无效的吸附收敛阈值：{detail}")
            }
            Self::EmptyLaneId => write!(f, "自动化轨道标识不能为空"),
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到已注册的自动化轨道：{lane_id}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 超出有效范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}]"
                )
            }
            Self::PunchRangeMismatch { detail } => {
                write!(f, "覆盖边界打点区间配置无效：{detail}")
            }
            Self::TransportStopped => write!(f, "走带处于停止状态，无法执行自动化写入"),
            Self::TouchNotActive { lane_id } => {
                write!(f, "轨道 `{lane_id}` 当前未处于触碰接管状态")
            }
            Self::BoundaryConflict { position_sample } => {
                write!(f, "覆盖边界在采样点 {position_sample} 处存在重叠冲突")
            }
        }
    }
}

impl Error for TouchLatchWriteError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AutomationMode {
    Read,
    Touch,
    Latch,
    Write,
}

impl AutomationMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Read => "读取",
            Self::Touch => "触碰",
            Self::Latch => "锁存",
            Self::Write => "写入",
        }
    }

    pub fn allows_takeover(self) -> bool {
        matches!(self, Self::Touch | Self::Latch | Self::Write)
    }

    pub fn writes_without_touch(self) -> bool {
        matches!(self, Self::Write)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TouchState {
    Idle,
    Touched {
        touch_start_sample: u64,
        current_value: f64,
    },
    Releasing {
        release_start_sample: u64,
        release_start_value: f64,
        target_sample: u64,
    },
    Latched {
        latch_start_sample: u64,
        held_value: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseSlopeCurve {
    Linear,
    Exponential,
    SCurve,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReleaseSlopeSpec {
    pub curve: ReleaseSlopeCurve,
    pub return_time_ms: u32,
    pub max_slope_per_sec: f64,
    pub snap_epsilon: f64,
}

impl Default for ReleaseSlopeSpec {
    fn default() -> Self {
        Self {
            curve: ReleaseSlopeCurve::Linear,
            return_time_ms: DEFAULT_RETURN_TIME_MS,
            max_slope_per_sec: DEFAULT_MAX_SLOPE_PER_SEC,
            snap_epsilon: DEFAULT_SNAP_EPSILON,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverwriteBoundaryMode {
    HardCut,
    CrossfadeRamp,
    PunchInOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverwriteBoundarySpec {
    pub mode: OverwriteBoundaryMode,
    pub punch_start_sample: Option<u64>,
    pub punch_end_sample: Option<u64>,
    pub guard_samples: u64,
    pub preserve_outside_punch: bool,
}

impl Default for OverwriteBoundarySpec {
    fn default() -> Self {
        Self {
            mode: OverwriteBoundaryMode::HardCut,
            punch_start_sample: None,
            punch_end_sample: None,
            guard_samples: 0,
            preserve_outside_punch: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutomationPoint {
    pub sample_pos: u64,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OverwriteSegment {
    pub start_sample: u64,
    pub end_sample: u64,
    pub mode: AutomationMode,
    pub points: Vec<AutomationPoint>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LaneWritePolicy {
    pub lane_id: String,
    pub mode: AutomationMode,
    pub sample_rate_hz: u32,
    pub release_slope: ReleaseSlopeSpec,
    pub boundary: OverwriteBoundarySpec,
    pub auto_safe_after_write_pass: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TakeoverDecision {
    pub is_writing: bool,
    pub output_value: f64,
    pub next_state: TouchState,
    pub emit_point: bool,
    pub reached_boundary: bool,
}

#[derive(Clone, Debug, Default)]
pub struct TouchLatchWriteEngine {
    policies: BTreeMap<String, LaneWritePolicy>,
    states: BTreeMap<String, TouchState>,
    base_curves: BTreeMap<String, Vec<AutomationPoint>>,
    recorded_segments: BTreeMap<String, Vec<OverwriteSegment>>,
    active_segments: BTreeMap<String, OverwriteSegment>,
    transport_playing: bool,
    current_sample: u64,
}

fn validate_normalized(value: f64, field: &'static str) -> Result<(), TouchLatchWriteError> {
    if !value.is_finite() {
        return Err(TouchLatchWriteError::NonFiniteValue { field });
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(TouchLatchWriteError::NormalizedValueOutOfRange {
            detail: format!("{field}={value:.6}"),
        });
    }
    Ok(())
}

pub fn validate_release_slope(spec: &ReleaseSlopeSpec) -> Result<(), TouchLatchWriteError> {
    if spec.return_time_ms > MAX_RETURN_TIME_MS {
        return Err(TouchLatchWriteError::InvalidReturnDuration {
            duration_ms: spec.return_time_ms,
        });
    }
    if !spec.max_slope_per_sec.is_finite() {
        return Err(TouchLatchWriteError::NonFiniteValue {
            field: "max_slope_per_sec",
        });
    }
    if spec.max_slope_per_sec <= 0.0 {
        return Err(TouchLatchWriteError::InvalidReleaseSlope {
            detail: format!("最大斜率必须大于 0，当前值为 {}", spec.max_slope_per_sec),
        });
    }
    if !spec.snap_epsilon.is_finite() {
        return Err(TouchLatchWriteError::NonFiniteValue {
            field: "snap_epsilon",
        });
    }
    if !(0.0..=0.1).contains(&spec.snap_epsilon) {
        return Err(TouchLatchWriteError::InvalidSnapEpsilon {
            detail: format!("吸附阈值须位于 [0.0, 0.1]，当前值为 {}", spec.snap_epsilon),
        });
    }
    Ok(())
}

pub fn validate_boundary_spec(spec: &OverwriteBoundarySpec) -> Result<(), TouchLatchWriteError> {
    match spec.mode {
        OverwriteBoundaryMode::PunchInOut => {
            let (Some(start), Some(end)) = (spec.punch_start_sample, spec.punch_end_sample) else {
                return Err(TouchLatchWriteError::PunchRangeMismatch {
                    detail: "打点覆盖模式必须同时指定起止采样位置".to_string(),
                });
            };
            if start >= end {
                return Err(TouchLatchWriteError::PunchRangeMismatch {
                    detail: format!("打点起始位置 {start} 必须小于结束位置 {end}"),
                });
            }
        }
        OverwriteBoundaryMode::HardCut | OverwriteBoundaryMode::CrossfadeRamp => {
            if let (Some(start), Some(end)) = (spec.punch_start_sample, spec.punch_end_sample)
                && start > end
            {
                return Err(TouchLatchWriteError::InvalidTimeRange {
                    start_sample: start,
                    end_sample: end,
                });
            }
        }
    }
    Ok(())
}

pub fn validate_policy(policy: &LaneWritePolicy) -> Result<(), TouchLatchWriteError> {
    if policy.lane_id.trim().is_empty() {
        return Err(TouchLatchWriteError::EmptyLaneId);
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&policy.sample_rate_hz) {
        return Err(TouchLatchWriteError::InvalidSampleRate {
            sample_rate_hz: policy.sample_rate_hz,
        });
    }
    validate_release_slope(&policy.release_slope)?;
    validate_boundary_spec(&policy.boundary)?;
    Ok(())
}

pub fn ms_to_samples(duration_ms: u32, sample_rate_hz: u32) -> u64 {
    let numerator = u128::from(duration_ms).saturating_mul(u128::from(sample_rate_hz));
    let samples = (numerator.saturating_add(500)) / 1000;
    u64::try_from(samples).unwrap_or(u64::MAX)
}

pub fn is_within_boundary(spec: &OverwriteBoundarySpec, sample_pos: u64) -> bool {
    if spec.mode != OverwriteBoundaryMode::PunchInOut && !spec.preserve_outside_punch {
        return true;
    }
    match (spec.punch_start_sample, spec.punch_end_sample) {
        (Some(start), Some(end)) => sample_pos >= start && sample_pos <= end,
        (Some(start), None) => sample_pos >= start,
        (None, Some(end)) => sample_pos <= end,
        (None, None) => true,
    }
}

pub fn sample_base_curve(points: &[AutomationPoint], sample_pos: u64) -> f64 {
    let Some(first) = points.first() else {
        return DEFAULT_EMPTY_CURVE_VALUE;
    };
    if sample_pos <= first.sample_pos {
        return first.value;
    }
    let Some(last) = points.last() else {
        return DEFAULT_EMPTY_CURVE_VALUE;
    };
    if sample_pos >= last.sample_pos {
        return last.value;
    }
    for pair in points.windows(2) {
        let left = pair[0];
        let right = pair[1];
        if sample_pos >= left.sample_pos && sample_pos <= right.sample_pos {
            let span = right.sample_pos.saturating_sub(left.sample_pos);
            if span == 0 {
                return right.value;
            }
            let ratio = sample_pos.saturating_sub(left.sample_pos) as f64 / span as f64;
            return left.value + (right.value - left.value) * ratio;
        }
    }
    last.value
}

pub fn evaluate_release_value(
    spec: &ReleaseSlopeSpec,
    sample_rate_hz: u32,
    start_sample: u64,
    start_value: f64,
    current_sample: u64,
    target_value: f64,
) -> Result<(f64, bool), TouchLatchWriteError> {
    validate_release_slope(spec)?;
    validate_normalized(start_value, "release_start_value")?;
    validate_normalized(target_value, "target_value")?;
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(TouchLatchWriteError::InvalidSampleRate { sample_rate_hz });
    }
    if current_sample < start_sample {
        return Err(TouchLatchWriteError::InvalidTimeRange {
            start_sample,
            end_sample: current_sample,
        });
    }

    let return_samples = ms_to_samples(spec.return_time_ms, sample_rate_hz);
    let elapsed_samples = current_sample.saturating_sub(start_sample);
    if return_samples == 0 || elapsed_samples >= return_samples {
        return Ok((target_value, true));
    }

    let progress = (elapsed_samples as f64 / return_samples as f64).clamp(0.0, 1.0);
    let shaped = match spec.curve {
        ReleaseSlopeCurve::Linear => progress,
        ReleaseSlopeCurve::Exponential => {
            let denom = 1.0 - (-EXPONENTIAL_DECAY_K).exp();
            if denom <= f64::EPSILON {
                progress
            } else {
                ((1.0 - (-EXPONENTIAL_DECAY_K * progress).exp()) / denom).clamp(0.0, 1.0)
            }
        }
        ReleaseSlopeCurve::SCurve => progress * progress * (3.0 - 2.0 * progress),
    };

    let raw_value = start_value + (target_value - start_value) * shaped;
    let elapsed_sec = elapsed_samples as f64 / f64::from(sample_rate_hz);
    let max_delta = spec.max_slope_per_sec * elapsed_sec;
    let clamped_value = if (raw_value - start_value).abs() > max_delta {
        let dir = if target_value >= start_value {
            1.0
        } else {
            -1.0
        };
        (start_value + dir * max_delta).clamp(0.0, 1.0)
    } else {
        raw_value.clamp(0.0, 1.0)
    };

    let converged = (clamped_value - target_value).abs() <= spec.snap_epsilon;
    if converged {
        Ok((target_value, true))
    } else {
        Ok((clamped_value, false))
    }
}

fn normalize_curve(
    mut points: Vec<AutomationPoint>,
) -> Result<Vec<AutomationPoint>, TouchLatchWriteError> {
    for point in &points {
        validate_normalized(point.value, "point.value")?;
    }
    points.sort_by_key(|point| point.sample_pos);
    let mut map: BTreeMap<u64, f64> = BTreeMap::new();
    for point in points {
        map.insert(point.sample_pos, point.value);
    }
    Ok(map
        .into_iter()
        .map(|(sample_pos, value)| AutomationPoint { sample_pos, value })
        .collect())
}

impl TouchLatchWriteEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_lane(
        &mut self,
        policy: LaneWritePolicy,
        base_curve: Vec<AutomationPoint>,
    ) -> Result<(), TouchLatchWriteError> {
        validate_policy(&policy)?;
        let normalized_curve = normalize_curve(base_curve)?;
        let lane_id = policy.lane_id.clone();
        self.policies.insert(lane_id.clone(), policy);
        self.states.insert(lane_id.clone(), TouchState::Idle);
        self.base_curves.insert(lane_id.clone(), normalized_curve);
        self.recorded_segments.entry(lane_id).or_default();
        Ok(())
    }

    pub fn set_lane_mode(
        &mut self,
        lane_id: &str,
        mode: AutomationMode,
    ) -> Result<(), TouchLatchWriteError> {
        let Some(policy) = self.policies.get_mut(lane_id) else {
            return Err(TouchLatchWriteError::LaneNotFound {
                lane_id: lane_id.to_string(),
            });
        };
        policy.mode = mode;
        if mode == AutomationMode::Read {
            self.states.insert(lane_id.to_string(), TouchState::Idle);
            self.finalize_active_segment(lane_id);
        }
        Ok(())
    }

    pub fn lane_state(&self, lane_id: &str) -> Option<&TouchState> {
        self.states.get(lane_id)
    }

    pub fn lane_policy(&self, lane_id: &str) -> Option<&LaneWritePolicy> {
        self.policies.get(lane_id)
    }

    pub fn recorded_segments(&self, lane_id: &str) -> Option<&[OverwriteSegment]> {
        self.recorded_segments.get(lane_id).map(Vec::as_slice)
    }

    pub fn is_transport_playing(&self) -> bool {
        self.transport_playing
    }

    pub fn current_sample(&self) -> u64 {
        self.current_sample
    }

    pub fn begin_transport_pass(&mut self, start_sample: u64) {
        self.transport_playing = true;
        self.current_sample = start_sample;
        let lane_ids: Vec<String> = self.policies.keys().cloned().collect();
        for lane_id in lane_ids {
            self.states.insert(lane_id.clone(), TouchState::Idle);
            let should_open_write = self
                .policies
                .get(&lane_id)
                .map(|p| {
                    p.mode.writes_without_touch() && is_within_boundary(&p.boundary, start_sample)
                })
                .unwrap_or(false);
            if should_open_write && let Some(base) = self.base_curves.get(&lane_id) {
                let value = sample_base_curve(base, start_sample);
                self.record_point(&lane_id, AutomationMode::Write, start_sample, value);
            }
        }
    }

    pub fn end_transport_pass(&mut self) -> BTreeMap<String, AutomationMode> {
        self.transport_playing = false;
        let active_lanes: Vec<String> = self.active_segments.keys().cloned().collect();
        for lane_id in active_lanes {
            self.finalize_active_segment(&lane_id);
        }
        let mut transitions = BTreeMap::new();
        for (lane_id, policy) in &mut self.policies {
            self.states.insert(lane_id.clone(), TouchState::Idle);
            if policy.mode == AutomationMode::Write && policy.auto_safe_after_write_pass {
                policy.mode = AutomationMode::Touch;
                transitions.insert(lane_id.clone(), AutomationMode::Touch);
            }
        }
        transitions
    }

    fn record_point(&mut self, lane_id: &str, mode: AutomationMode, sample_pos: u64, value: f64) {
        let point = AutomationPoint { sample_pos, value };
        if let Some(segment) = self.active_segments.get_mut(lane_id) {
            if sample_pos < segment.start_sample {
                segment.start_sample = sample_pos;
            }
            if sample_pos > segment.end_sample {
                segment.end_sample = sample_pos;
            }
            segment.points.push(point);
        } else {
            self.active_segments.insert(
                lane_id.to_string(),
                OverwriteSegment {
                    start_sample: sample_pos,
                    end_sample: sample_pos,
                    mode,
                    points: vec![point],
                },
            );
        }
    }

    fn finalize_active_segment(&mut self, lane_id: &str) {
        if let Some(mut segment) = self.active_segments.remove(lane_id) {
            segment.points.sort_by_key(|p| p.sample_pos);
            let mut dedup: BTreeMap<u64, f64> = BTreeMap::new();
            for point in segment.points {
                dedup.insert(point.sample_pos, point.value);
            }
            segment.points = dedup
                .into_iter()
                .map(|(sample_pos, value)| AutomationPoint { sample_pos, value })
                .collect();
            self.recorded_segments
                .entry(lane_id.to_string())
                .or_default()
                .push(segment);
        }
    }

    pub fn touch_down(
        &mut self,
        lane_id: &str,
        sample_pos: u64,
        fader_value: f64,
    ) -> Result<TakeoverDecision, TouchLatchWriteError> {
        validate_normalized(fader_value, "fader_value")?;
        if !self.transport_playing {
            return Err(TouchLatchWriteError::TransportStopped);
        }
        let policy = self.policies.get(lane_id).cloned().ok_or_else(|| {
            TouchLatchWriteError::LaneNotFound {
                lane_id: lane_id.to_string(),
            }
        })?;
        self.current_sample = sample_pos;
        let base_value = self
            .base_curves
            .get(lane_id)
            .map(|c| sample_base_curve(c, sample_pos))
            .unwrap_or(DEFAULT_EMPTY_CURVE_VALUE);

        if !policy.mode.allows_takeover() {
            let state = TouchState::Idle;
            self.states.insert(lane_id.to_string(), state);
            return Ok(TakeoverDecision {
                is_writing: false,
                output_value: base_value,
                next_state: state,
                emit_point: false,
                reached_boundary: false,
            });
        }

        if !is_within_boundary(&policy.boundary, sample_pos) {
            let state = TouchState::Idle;
            self.states.insert(lane_id.to_string(), state);
            return Ok(TakeoverDecision {
                is_writing: false,
                output_value: base_value,
                next_state: state,
                emit_point: false,
                reached_boundary: true,
            });
        }

        let next_state = TouchState::Touched {
            touch_start_sample: sample_pos,
            current_value: fader_value,
        };
        self.states.insert(lane_id.to_string(), next_state);
        self.record_point(lane_id, policy.mode, sample_pos, fader_value);

        Ok(TakeoverDecision {
            is_writing: true,
            output_value: fader_value,
            next_state,
            emit_point: true,
            reached_boundary: false,
        })
    }

    pub fn touch_move(
        &mut self,
        lane_id: &str,
        sample_pos: u64,
        fader_value: f64,
    ) -> Result<TakeoverDecision, TouchLatchWriteError> {
        validate_normalized(fader_value, "fader_value")?;
        if !self.transport_playing {
            return Err(TouchLatchWriteError::TransportStopped);
        }
        let policy = self.policies.get(lane_id).cloned().ok_or_else(|| {
            TouchLatchWriteError::LaneNotFound {
                lane_id: lane_id.to_string(),
            }
        })?;
        let current_state = self.states.get(lane_id).copied().ok_or_else(|| {
            TouchLatchWriteError::LaneNotFound {
                lane_id: lane_id.to_string(),
            }
        })?;

        let touch_start_sample = match current_state {
            TouchState::Touched {
                touch_start_sample, ..
            } => touch_start_sample,
            TouchState::Latched {
                latch_start_sample, ..
            } => latch_start_sample,
            TouchState::Idle | TouchState::Releasing { .. } => {
                return Err(TouchLatchWriteError::TouchNotActive {
                    lane_id: lane_id.to_string(),
                });
            }
        };

        self.current_sample = sample_pos;
        let base_value = self
            .base_curves
            .get(lane_id)
            .map(|c| sample_base_curve(c, sample_pos))
            .unwrap_or(DEFAULT_EMPTY_CURVE_VALUE);

        if !is_within_boundary(&policy.boundary, sample_pos) {
            self.finalize_active_segment(lane_id);
            let next_state = TouchState::Idle;
            self.states.insert(lane_id.to_string(), next_state);
            return Ok(TakeoverDecision {
                is_writing: false,
                output_value: base_value,
                next_state,
                emit_point: false,
                reached_boundary: true,
            });
        }

        let next_state = TouchState::Touched {
            touch_start_sample,
            current_value: fader_value,
        };
        self.states.insert(lane_id.to_string(), next_state);
        self.record_point(lane_id, policy.mode, sample_pos, fader_value);

        Ok(TakeoverDecision {
            is_writing: true,
            output_value: fader_value,
            next_state,
            emit_point: true,
            reached_boundary: false,
        })
    }

    pub fn touch_up(
        &mut self,
        lane_id: &str,
        sample_pos: u64,
        release_value: f64,
    ) -> Result<TakeoverDecision, TouchLatchWriteError> {
        validate_normalized(release_value, "release_value")?;
        if !self.transport_playing {
            return Err(TouchLatchWriteError::TransportStopped);
        }
        let policy = self.policies.get(lane_id).cloned().ok_or_else(|| {
            TouchLatchWriteError::LaneNotFound {
                lane_id: lane_id.to_string(),
            }
        })?;
        self.current_sample = sample_pos;

        let base_value = self
            .base_curves
            .get(lane_id)
            .map(|c| sample_base_curve(c, sample_pos))
            .unwrap_or(DEFAULT_EMPTY_CURVE_VALUE);

        match policy.mode {
            AutomationMode::Read => {
                self.states.insert(lane_id.to_string(), TouchState::Idle);
                Ok(TakeoverDecision {
                    is_writing: false,
                    output_value: base_value,
                    next_state: TouchState::Idle,
                    emit_point: false,
                    reached_boundary: false,
                })
            }
            AutomationMode::Touch => {
                let return_samples =
                    ms_to_samples(policy.release_slope.return_time_ms, policy.sample_rate_hz);
                if return_samples == 0 || !is_within_boundary(&policy.boundary, sample_pos) {
                    if is_within_boundary(&policy.boundary, sample_pos) {
                        self.record_point(lane_id, policy.mode, sample_pos, base_value);
                    }
                    self.finalize_active_segment(lane_id);
                    let next_state = TouchState::Idle;
                    self.states.insert(lane_id.to_string(), next_state);
                    Ok(TakeoverDecision {
                        is_writing: false,
                        output_value: base_value,
                        next_state,
                        emit_point: is_within_boundary(&policy.boundary, sample_pos),
                        reached_boundary: !is_within_boundary(&policy.boundary, sample_pos),
                    })
                } else {
                    let target_sample = sample_pos.saturating_add(return_samples);
                    let next_state = TouchState::Releasing {
                        release_start_sample: sample_pos,
                        release_start_value: release_value,
                        target_sample,
                    };
                    self.states.insert(lane_id.to_string(), next_state);
                    self.record_point(lane_id, policy.mode, sample_pos, release_value);
                    Ok(TakeoverDecision {
                        is_writing: true,
                        output_value: release_value,
                        next_state,
                        emit_point: true,
                        reached_boundary: false,
                    })
                }
            }
            AutomationMode::Latch | AutomationMode::Write => {
                if !is_within_boundary(&policy.boundary, sample_pos) {
                    self.finalize_active_segment(lane_id);
                    let next_state = TouchState::Idle;
                    self.states.insert(lane_id.to_string(), next_state);
                    return Ok(TakeoverDecision {
                        is_writing: false,
                        output_value: base_value,
                        next_state,
                        emit_point: false,
                        reached_boundary: true,
                    });
                }
                let next_state = TouchState::Latched {
                    latch_start_sample: sample_pos,
                    held_value: release_value,
                };
                self.states.insert(lane_id.to_string(), next_state);
                self.record_point(lane_id, policy.mode, sample_pos, release_value);
                Ok(TakeoverDecision {
                    is_writing: true,
                    output_value: release_value,
                    next_state,
                    emit_point: true,
                    reached_boundary: false,
                })
            }
        }
    }

    pub fn advance_sample(
        &mut self,
        lane_id: &str,
        sample_pos: u64,
    ) -> Result<TakeoverDecision, TouchLatchWriteError> {
        if !self.transport_playing {
            return Err(TouchLatchWriteError::TransportStopped);
        }
        let policy = self.policies.get(lane_id).cloned().ok_or_else(|| {
            TouchLatchWriteError::LaneNotFound {
                lane_id: lane_id.to_string(),
            }
        })?;
        let state = self.states.get(lane_id).copied().ok_or_else(|| {
            TouchLatchWriteError::LaneNotFound {
                lane_id: lane_id.to_string(),
            }
        })?;

        self.current_sample = sample_pos;
        let base_value = self
            .base_curves
            .get(lane_id)
            .map(|c| sample_base_curve(c, sample_pos))
            .unwrap_or(DEFAULT_EMPTY_CURVE_VALUE);

        if !is_within_boundary(&policy.boundary, sample_pos) {
            if self.active_segments.contains_key(lane_id) {
                self.finalize_active_segment(lane_id);
            }
            let next_state = TouchState::Idle;
            self.states.insert(lane_id.to_string(), next_state);
            return Ok(TakeoverDecision {
                is_writing: false,
                output_value: base_value,
                next_state,
                emit_point: false,
                reached_boundary: true,
            });
        }

        match state {
            TouchState::Idle => {
                if policy.mode.writes_without_touch() {
                    self.record_point(lane_id, AutomationMode::Write, sample_pos, base_value);
                    Ok(TakeoverDecision {
                        is_writing: true,
                        output_value: base_value,
                        next_state: TouchState::Idle,
                        emit_point: true,
                        reached_boundary: false,
                    })
                } else {
                    Ok(TakeoverDecision {
                        is_writing: false,
                        output_value: base_value,
                        next_state: TouchState::Idle,
                        emit_point: false,
                        reached_boundary: false,
                    })
                }
            }
            TouchState::Touched { current_value, .. } => {
                self.record_point(lane_id, policy.mode, sample_pos, current_value);
                Ok(TakeoverDecision {
                    is_writing: true,
                    output_value: current_value,
                    next_state: state,
                    emit_point: true,
                    reached_boundary: false,
                })
            }
            TouchState::Latched { held_value, .. } => {
                self.record_point(lane_id, policy.mode, sample_pos, held_value);
                Ok(TakeoverDecision {
                    is_writing: true,
                    output_value: held_value,
                    next_state: state,
                    emit_point: true,
                    reached_boundary: false,
                })
            }
            TouchState::Releasing {
                release_start_sample,
                release_start_value,
                ..
            } => {
                let (value, converged) = evaluate_release_value(
                    &policy.release_slope,
                    policy.sample_rate_hz,
                    release_start_sample,
                    release_start_value,
                    sample_pos,
                    base_value,
                )?;
                self.record_point(lane_id, policy.mode, sample_pos, value);
                if converged {
                    self.finalize_active_segment(lane_id);
                    let next_state = TouchState::Idle;
                    self.states.insert(lane_id.to_string(), next_state);
                    Ok(TakeoverDecision {
                        is_writing: false,
                        output_value: value,
                        next_state,
                        emit_point: true,
                        reached_boundary: false,
                    })
                } else {
                    Ok(TakeoverDecision {
                        is_writing: true,
                        output_value: value,
                        next_state: state,
                        emit_point: true,
                        reached_boundary: false,
                    })
                }
            }
        }
    }

    pub fn detect_boundary_overlaps(
        &self,
        lane_id: &str,
    ) -> Result<BTreeSet<(u64, u64)>, TouchLatchWriteError> {
        let segments = self.recorded_segments.get(lane_id).ok_or_else(|| {
            TouchLatchWriteError::LaneNotFound {
                lane_id: lane_id.to_string(),
            }
        })?;
        let mut sorted: Vec<&OverwriteSegment> = segments.iter().collect();
        sorted.sort_by_key(|s| (s.start_sample, s.end_sample));
        let mut overlaps = BTreeSet::new();
        for pair in sorted.windows(2) {
            let prev = pair[0];
            let next = pair[1];
            if prev.end_sample >= next.start_sample {
                overlaps.insert((next.start_sample, prev.end_sample));
            }
        }
        Ok(overlaps)
    }

    pub fn apply_recorded_overwrites(
        &self,
        lane_id: &str,
    ) -> Result<Vec<AutomationPoint>, TouchLatchWriteError> {
        let policy =
            self.policies
                .get(lane_id)
                .ok_or_else(|| TouchLatchWriteError::LaneNotFound {
                    lane_id: lane_id.to_string(),
                })?;
        let base_curve =
            self.base_curves
                .get(lane_id)
                .ok_or_else(|| TouchLatchWriteError::LaneNotFound {
                    lane_id: lane_id.to_string(),
                })?;
        let segments = self.recorded_segments.get(lane_id).ok_or_else(|| {
            TouchLatchWriteError::LaneNotFound {
                lane_id: lane_id.to_string(),
            }
        })?;

        let mut merged: BTreeMap<u64, f64> = BTreeMap::new();
        for point in base_curve {
            merged.insert(point.sample_pos, point.value);
        }

        let guard = policy.boundary.guard_samples;
        for segment in segments {
            let cut_start = segment.start_sample.saturating_sub(guard);
            let cut_end = segment.end_sample.saturating_add(guard);
            let keys_to_remove: Vec<u64> =
                merged.range(cut_start..=cut_end).map(|(k, _)| *k).collect();
            for key in keys_to_remove {
                if !policy.boundary.preserve_outside_punch
                    || is_within_boundary(&policy.boundary, key)
                {
                    merged.remove(&key);
                }
            }
            for point in &segment.points {
                if !policy.boundary.preserve_outside_punch
                    || is_within_boundary(&policy.boundary, point.sample_pos)
                {
                    merged.insert(point.sample_pos, point.value);
                }
            }
        }

        Ok(merged
            .into_iter()
            .map(|(sample_pos, value)| AutomationPoint { sample_pos, value })
            .collect())
    }
}

#[cfg(test)]
mod tests;
