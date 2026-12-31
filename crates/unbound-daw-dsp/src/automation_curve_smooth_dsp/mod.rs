use core::error::Error;
use core::fmt;

pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
pub const DENORMAL_FLUSH_THRESHOLD: f64 = 1.0e-24;
pub const SETTLE_EPSILON: f64 = 1.0e-9;
pub const DEFAULT_SMOOTHING_TIME_MS: f64 = 20.0;
pub const DEFAULT_JITTER_DEADBAND: f64 = 1.0e-4;
pub const DEFAULT_MAX_SLEW_PER_SEC: f64 = 50.0;
pub const DEFAULT_JUMP_RAMP_THRESHOLD: f64 = 0.05;
pub const MAX_CURVE_POINTS: usize = 512;
pub const MAX_SMOOTHER_LANES: usize = 64;
pub const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325_u64;
pub const FNV1A_PRIME: u64 = 0x0100_0000_01b3_u64;
const DIGEST_CHUNK_FRAMES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationCurveError {
    InvalidSampleRate,
    NonFiniteParameter,
    InvalidRange,
    InvalidSmoothingTime,
    InvalidSlewRate,
    InvalidDeadband,
    InvalidTolerance,
    InvalidLaneCount,
    LaneOutOfBounds,
    TooManyPoints,
    UnsortedPoints,
    EmptyCurve,
}

impl fmt::Display for AutomationCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 768000 赫兹范围内且为有限数值",
            Self::NonFiniteParameter => "参数包含非有限数值，无法完成计算",
            Self::InvalidRange => "参数上下界无效，最小值必须小于最大值且均为有限数值",
            Self::InvalidSmoothingTime => "平滑时间常数无效，必须为非负有限数值",
            Self::InvalidSlewRate => "最大斜率限制无效，必须为正有限数值",
            Self::InvalidDeadband => "抖动抑制死区无效，必须为非负有限数值",
            Self::InvalidTolerance => "抽稀容差无效，必须为非负有限数值",
            Self::InvalidLaneCount => "通道数量为零或超过定长池上限",
            Self::LaneOutOfBounds => "通道索引超出已配置范围",
            Self::TooManyPoints => "自动化曲线关键点数量超过定长上限",
            Self::UnsortedPoints => "自动化曲线关键点必须按采样帧严格递增",
            Self::EmptyCurve => "自动化曲线不包含任何有效关键点",
        };
        f.write_str(message)
    }
}

impl Error for AutomationCurveError {}

#[inline]
pub fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_finite(value: f64, fallback: f64) -> f64 {
    let safe_fallback = flush_denormal(fallback);
    if value.is_finite() {
        flush_denormal(value)
    } else {
        safe_fallback
    }
}

#[inline]
pub fn sanitize_clamped(value: f64, min_val: f64, max_val: f64, fallback: f64) -> f64 {
    let lo = sanitize_finite(min_val, 0.0);
    let hi = sanitize_finite(max_val, 1.0);
    let base = sanitize_finite(value, fallback);
    flush_denormal(base.clamp(lo, hi))
}

#[inline]
pub fn fnv1a_update_u64(mut hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    let mut idx = 0;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
        idx += 1;
    }
    hash
}

#[inline]
pub fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let cleaned = flush_denormal(value);
    let normalized = if cleaned == 0.0 { 0.0_f64 } else { cleaned };
    fnv1a_update_u64(hash, normalized.to_bits())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationKind {
    Step,
    Linear,
    Logarithmic,
    SCurve,
}

#[inline]
pub fn interpolate_curve(kind: InterpolationKind, start: f64, end: f64, t: f64) -> f64 {
    let a = sanitize_finite(start, 0.0);
    let b = sanitize_finite(end, a);
    let u = sanitize_clamped(t, 0.0, 1.0, 0.0);
    let raw = match kind {
        InterpolationKind::Step => {
            if u < 1.0 {
                a
            } else {
                b
            }
        }
        InterpolationKind::Linear => a + (b - a) * u,
        InterpolationKind::Logarithmic => {
            if a > 0.0 && b > 0.0 {
                let ratio = b / a;
                if ratio.is_finite() && ratio > 0.0 {
                    a * ratio.powf(u)
                } else {
                    a + (b - a) * u
                }
            } else {
                let shaped = (1.0 + 9.0 * u).ln() / 10.0_f64.ln();
                a + (b - a) * shaped
            }
        }
        InterpolationKind::SCurve => {
            let shaped = u * u * (3.0 - 2.0 * u);
            a + (b - a) * shaped
        }
    };
    flush_denormal(raw)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurvePoint {
    pub frame: u64,
    pub value: f64,
    pub kind: InterpolationKind,
}

impl CurvePoint {
    pub const fn new(frame: u64, value: f64, kind: InterpolationKind) -> Self {
        Self { frame, value, kind }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecimationStats {
    pub input_count: usize,
    pub output_count: usize,
    pub max_vertical_error: f64,
    pub compression_ratio: f64,
}

pub fn validate_curve_points(points: &[CurvePoint]) -> Result<(), AutomationCurveError> {
    if points.is_empty() {
        return Err(AutomationCurveError::EmptyCurve);
    }
    if points.len() > MAX_CURVE_POINTS {
        return Err(AutomationCurveError::TooManyPoints);
    }
    let mut prev_frame = points[0].frame;
    let mut idx = 1;
    while idx < points.len() {
        if points[idx].frame <= prev_frame {
            return Err(AutomationCurveError::UnsortedPoints);
        }
        prev_frame = points[idx].frame;
        idx += 1;
    }
    Ok(())
}

pub fn evaluate_curve_at(points: &[CurvePoint], frame: u64) -> Result<f64, AutomationCurveError> {
    validate_curve_points(points)?;
    if frame <= points[0].frame {
        return Ok(sanitize_finite(points[0].value, 0.0));
    }
    let last_idx = points.len() - 1;
    if frame >= points[last_idx].frame {
        return Ok(sanitize_finite(points[last_idx].value, 0.0));
    }
    let right_idx = points.partition_point(|pt| pt.frame <= frame);
    let left_idx = right_idx.saturating_sub(1);
    let left = points[left_idx];
    let right = points[right_idx];
    let span = right.frame.saturating_sub(left.frame);
    let t = if span == 0 {
        1.0
    } else {
        (frame.saturating_sub(left.frame) as f64) / (span as f64)
    };
    Ok(interpolate_curve(left.kind, left.value, right.value, t))
}

fn vertical_error_linear(start: CurvePoint, end: CurvePoint, mid: CurvePoint) -> f64 {
    let a = sanitize_finite(start.value, 0.0);
    let b = sanitize_finite(end.value, a);
    let m = sanitize_finite(mid.value, a);
    let span = end.frame.saturating_sub(start.frame);
    let expected = if span == 0 {
        a
    } else {
        let t = (mid.frame.saturating_sub(start.frame) as f64) / (span as f64);
        a + (b - a) * t
    };
    flush_denormal((m - expected).abs())
}

pub fn decimate_curve_rdp(
    input: &[CurvePoint],
    tolerance: f64,
    output: &mut [CurvePoint; MAX_CURVE_POINTS],
) -> Result<DecimationStats, AutomationCurveError> {
    validate_curve_points(input)?;
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(AutomationCurveError::InvalidTolerance);
    }

    let count = input.len();
    if count <= 2 {
        let mut idx = 0;
        while idx < count {
            let pt = input[idx];
            output[idx] = CurvePoint::new(pt.frame, sanitize_finite(pt.value, 0.0), pt.kind);
            idx += 1;
        }
        return Ok(DecimationStats {
            input_count: count,
            output_count: count,
            max_vertical_error: 0.0,
            compression_ratio: 0.0,
        });
    }

    let mut keep = [false; MAX_CURVE_POINTS];
    keep[0] = true;
    keep[count - 1] = true;

    let mut stack = [(0usize, 0usize); MAX_CURVE_POINTS];
    let mut stack_len = 1usize;
    stack[0] = (0, count - 1);

    while stack_len > 0 {
        stack_len -= 1;
        let (start_idx, end_idx) = stack[stack_len];
        if end_idx <= start_idx + 1 {
            continue;
        }
        let start_pt = input[start_idx];
        let end_pt = input[end_idx];
        let mut max_err = -1.0_f64;
        let mut split_idx = start_idx + 1;
        let mut idx = start_idx + 1;
        while idx < end_idx {
            let err = vertical_error_linear(start_pt, end_pt, input[idx]);
            if err > max_err {
                max_err = err;
                split_idx = idx;
            }
            idx += 1;
        }
        if max_err > tolerance {
            keep[split_idx] = true;
            if stack_len + 2 <= MAX_CURVE_POINTS {
                stack[stack_len] = (start_idx, split_idx);
                stack[stack_len + 1] = (split_idx, end_idx);
                stack_len += 2;
            }
        }
    }

    let mut out_len = 0usize;
    let mut idx = 0usize;
    while idx < count {
        if keep[idx] {
            let pt = input[idx];
            output[out_len] = CurvePoint::new(pt.frame, sanitize_finite(pt.value, 0.0), pt.kind);
            out_len += 1;
        }
        idx += 1;
    }

    let mut max_vertical_error = 0.0_f64;
    let mut seg = 0usize;
    while seg + 1 < out_len {
        let start_pt = output[seg];
        let end_pt = output[seg + 1];
        let mut scan = 0usize;
        while scan < count {
            let pt = input[scan];
            if pt.frame > start_pt.frame && pt.frame < end_pt.frame {
                let err = vertical_error_linear(start_pt, end_pt, pt);
                if err > max_vertical_error {
                    max_vertical_error = err;
                }
            }
            scan += 1;
        }
        seg += 1;
    }

    let compression_ratio = 1.0 - (out_len as f64) / (count as f64);
    Ok(DecimationStats {
        input_count: count,
        output_count: out_len,
        max_vertical_error,
        compression_ratio,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmootherMode {
    FirstOrderExponential,
    CriticallyDamped,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmootherConfig {
    pub mode: SmootherMode,
    pub smoothing_time_ms: f64,
    pub jitter_deadband: f64,
    pub max_slew_per_sec: f64,
    pub jump_ramp_threshold: f64,
    pub min_value: f64,
    pub max_value: f64,
}

impl Default for SmootherConfig {
    fn default() -> Self {
        Self {
            mode: SmootherMode::CriticallyDamped,
            smoothing_time_ms: DEFAULT_SMOOTHING_TIME_MS,
            jitter_deadband: DEFAULT_JITTER_DEADBAND,
            max_slew_per_sec: DEFAULT_MAX_SLEW_PER_SEC,
            jump_ramp_threshold: DEFAULT_JUMP_RAMP_THRESHOLD,
            min_value: 0.0,
            max_value: 1.0,
        }
    }
}

impl SmootherConfig {
    pub fn validate(self) -> Result<(), AutomationCurveError> {
        if !self.smoothing_time_ms.is_finite() || self.smoothing_time_ms < 0.0 {
            return Err(AutomationCurveError::InvalidSmoothingTime);
        }
        if !self.jitter_deadband.is_finite() || self.jitter_deadband < 0.0 {
            return Err(AutomationCurveError::InvalidDeadband);
        }
        if !self.max_slew_per_sec.is_finite() || self.max_slew_per_sec <= 0.0 {
            return Err(AutomationCurveError::InvalidSlewRate);
        }
        if !self.jump_ramp_threshold.is_finite() || self.jump_ramp_threshold < 0.0 {
            return Err(AutomationCurveError::NonFiniteParameter);
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(AutomationCurveError::InvalidRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneTelemetry {
    pub current_value: f64,
    pub target_value: f64,
    pub velocity: f64,
    pub is_settled: bool,
    pub jump_ramp_active: bool,
    pub max_step_delta_seen: f64,
    pub jitter_suppressed_count: u64,
    pub sanitized_event_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamSmootherLane {
    current: f64,
    velocity: f64,
    target: f64,
    last_accepted_raw: f64,
    alpha: f64,
    omega: f64,
    exp_factor: f64,
    dt: f64,
    max_step: f64,
    jump_ramp_active: bool,
    config: SmootherConfig,
    max_step_delta_seen: f64,
    jitter_suppressed_count: u64,
    sanitized_event_count: u64,
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<f64, AutomationCurveError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(AutomationCurveError::InvalidSampleRate);
    }
    Ok(sample_rate_hz)
}

impl ParamSmootherLane {
    pub fn new(sample_rate_hz: f64, config: SmootherConfig) -> Result<Self, AutomationCurveError> {
        let rate = validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        let initial = sanitize_clamped(0.0, config.min_value, config.max_value, config.min_value);
        let mut lane = Self {
            current: initial,
            velocity: 0.0,
            target: initial,
            last_accepted_raw: initial,
            alpha: 1.0,
            omega: 0.0,
            exp_factor: 0.0,
            dt: 1.0 / rate,
            max_step: config.max_slew_per_sec / rate,
            jump_ramp_active: false,
            config,
            max_step_delta_seen: 0.0,
            jitter_suppressed_count: 0,
            sanitized_event_count: 0,
        };
        lane.recompute_coefficients(rate);
        Ok(lane)
    }

    fn recompute_coefficients(&mut self, sample_rate_hz: f64) {
        self.dt = 1.0 / sample_rate_hz;
        self.max_step = self.config.max_slew_per_sec * self.dt;
        if self.config.smoothing_time_ms <= 0.0 {
            self.alpha = 1.0;
            self.omega = 0.0;
            self.exp_factor = 0.0;
            return;
        }
        let tau_sec = (self.config.smoothing_time_ms * 0.001).max(1.0e-5);
        let samples = (tau_sec * sample_rate_hz).max(1.0);
        self.alpha = (1.0 - (-1.0 / samples).exp()).clamp(1.0e-6, 1.0);
        self.omega = 2.0 / tau_sec;
        self.exp_factor = (-self.omega * self.dt).exp();
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), AutomationCurveError> {
        let rate = validate_sample_rate(sample_rate_hz)?;
        self.recompute_coefficients(rate);
        Ok(())
    }

    pub fn reconfigure(
        &mut self,
        sample_rate_hz: f64,
        config: SmootherConfig,
    ) -> Result<(), AutomationCurveError> {
        let rate = validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        self.config = config;
        self.current = sanitize_clamped(
            self.current,
            config.min_value,
            config.max_value,
            config.min_value,
        );
        self.target = sanitize_clamped(
            self.target,
            config.min_value,
            config.max_value,
            self.current,
        );
        self.last_accepted_raw = sanitize_clamped(
            self.last_accepted_raw,
            config.min_value,
            config.max_value,
            self.target,
        );
        self.recompute_coefficients(rate);
        Ok(())
    }

    pub fn reset(&mut self, value: f64) {
        if !value.is_finite() || (value != 0.0 && value.abs() < DENORMAL_FLUSH_THRESHOLD) {
            self.sanitized_event_count = self.sanitized_event_count.saturating_add(1);
        }
        let cleaned = sanitize_clamped(
            value,
            self.config.min_value,
            self.config.max_value,
            self.config.min_value,
        );
        self.current = cleaned;
        self.target = cleaned;
        self.last_accepted_raw = cleaned;
        self.velocity = 0.0;
        self.jump_ramp_active = false;
        self.max_step_delta_seen = 0.0;
    }

    pub fn set_target(&mut self, raw_target: f64) {
        if !raw_target.is_finite()
            || (raw_target != 0.0 && raw_target.abs() < DENORMAL_FLUSH_THRESHOLD)
        {
            self.sanitized_event_count = self.sanitized_event_count.saturating_add(1);
            if !raw_target.is_finite() {
                return;
            }
        }
        let clamped = sanitize_clamped(
            raw_target,
            self.config.min_value,
            self.config.max_value,
            self.target,
        );
        let deadband = self.config.jitter_deadband;
        if deadband > 0.0
            && (clamped - self.target).abs() < deadband
            && (clamped - self.last_accepted_raw).abs() < deadband
        {
            self.jitter_suppressed_count = self.jitter_suppressed_count.saturating_add(1);
            return;
        }
        let jump_distance = (clamped - self.current).abs();
        if self.config.jump_ramp_threshold > 0.0 && jump_distance >= self.config.jump_ramp_threshold
        {
            self.jump_ramp_active = true;
        }
        self.last_accepted_raw = clamped;
        self.target = clamped;
    }

    #[inline]
    pub fn next_sample(&mut self) -> f64 {
        let prev = self.current;
        let diff = self.target - self.current;
        if diff.abs() <= SETTLE_EPSILON && (self.velocity * self.dt).abs() <= SETTLE_EPSILON {
            self.current = flush_denormal(self.target);
            self.velocity = 0.0;
            self.jump_ramp_active = false;
            return self.current;
        }

        let proposed = if self.config.smoothing_time_ms <= 0.0 {
            self.velocity = 0.0;
            self.target
        } else {
            match self.config.mode {
                SmootherMode::FirstOrderExponential => {
                    let next = self.current + diff * self.alpha;
                    self.velocity = (next - self.current) / self.dt;
                    next
                }
                SmootherMode::CriticallyDamped => {
                    let x = self.current - self.target;
                    let temp = (self.velocity + self.omega * x) * self.dt;
                    let next_velocity = (self.velocity - self.omega * temp) * self.exp_factor;
                    let next_val = self.target + (x + temp) * self.exp_factor;
                    self.velocity = flush_denormal(next_velocity);
                    next_val
                }
            }
        };

        let raw_delta = proposed - prev;
        let limited_delta = raw_delta.clamp(-self.max_step, self.max_step);
        if (limited_delta - raw_delta).abs() > 0.0 && self.config.smoothing_time_ms > 0.0 {
            self.velocity = flush_denormal(limited_delta / self.dt);
        }

        let next_clamped = sanitize_clamped(
            prev + limited_delta,
            self.config.min_value,
            self.config.max_value,
            self.target,
        );
        self.current = next_clamped;

        let step_delta = (self.current - prev).abs();
        if step_delta > self.max_step_delta_seen {
            self.max_step_delta_seen = step_delta;
        }
        if (self.target - self.current).abs() <= SETTLE_EPSILON
            && (self.velocity * self.dt).abs() <= SETTLE_EPSILON
        {
            self.current = flush_denormal(self.target);
            self.velocity = 0.0;
            self.jump_ramp_active = false;
        }
        self.current
    }

    pub fn process_block(&mut self, output: &mut [f64]) {
        let mut idx = 0;
        while idx < output.len() {
            output[idx] = self.next_sample();
            idx += 1;
        }
    }

    pub fn is_settled(&self) -> bool {
        (self.target - self.current).abs() <= SETTLE_EPSILON
            && (self.velocity * self.dt).abs() <= SETTLE_EPSILON
    }

    pub fn telemetry(&self) -> LaneTelemetry {
        LaneTelemetry {
            current_value: self.current,
            target_value: self.target,
            velocity: self.velocity,
            is_settled: self.is_settled(),
            jump_ramp_active: self.jump_ramp_active,
            max_step_delta_seen: self.max_step_delta_seen,
            jitter_suppressed_count: self.jitter_suppressed_count,
            sanitized_event_count: self.sanitized_event_count,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AutomationCurveSmoothBank {
    lanes: [ParamSmootherLane; MAX_SMOOTHER_LANES],
    active_lanes: usize,
    sample_rate_hz: f64,
}

impl AutomationCurveSmoothBank {
    pub fn new(
        sample_rate_hz: f64,
        lane_count: usize,
        config: SmootherConfig,
    ) -> Result<Self, AutomationCurveError> {
        let rate = validate_sample_rate(sample_rate_hz)?;
        if lane_count == 0 || lane_count > MAX_SMOOTHER_LANES {
            return Err(AutomationCurveError::InvalidLaneCount);
        }
        let template = ParamSmootherLane::new(rate, config)?;
        Ok(Self {
            lanes: [template; MAX_SMOOTHER_LANES],
            active_lanes: lane_count,
            sample_rate_hz: rate,
        })
    }

    pub const fn active_lanes(&self) -> usize {
        self.active_lanes
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), AutomationCurveError> {
        let rate = validate_sample_rate(sample_rate_hz)?;
        let mut idx = 0;
        while idx < self.active_lanes {
            self.lanes[idx].set_sample_rate(rate)?;
            idx += 1;
        }
        self.sample_rate_hz = rate;
        Ok(())
    }

    pub fn lane(&self, lane_idx: usize) -> Result<&ParamSmootherLane, AutomationCurveError> {
        if lane_idx >= self.active_lanes {
            return Err(AutomationCurveError::LaneOutOfBounds);
        }
        Ok(&self.lanes[lane_idx])
    }

    pub fn lane_mut(
        &mut self,
        lane_idx: usize,
    ) -> Result<&mut ParamSmootherLane, AutomationCurveError> {
        if lane_idx >= self.active_lanes {
            return Err(AutomationCurveError::LaneOutOfBounds);
        }
        Ok(&mut self.lanes[lane_idx])
    }

    pub fn process_curve_block(
        &mut self,
        lane_idx: usize,
        points: &[CurvePoint],
        start_frame: u64,
        output: &mut [f64],
    ) -> Result<(), AutomationCurveError> {
        if lane_idx >= self.active_lanes {
            return Err(AutomationCurveError::LaneOutOfBounds);
        }
        validate_curve_points(points)?;
        let lane = &mut self.lanes[lane_idx];
        let mut offset = 0usize;
        while offset < output.len() {
            let abs_frame = start_frame.saturating_add(offset as u64);
            let target = evaluate_curve_at(points, abs_frame)?;
            lane.set_target(target);
            output[offset] = lane.next_sample();
            offset += 1;
        }
        Ok(())
    }

    pub fn compute_curve_digest(
        &self,
        lane_idx: usize,
        points: &[CurvePoint],
        start_frame: u64,
        frames: usize,
    ) -> Result<u64, AutomationCurveError> {
        if lane_idx >= self.active_lanes {
            return Err(AutomationCurveError::LaneOutOfBounds);
        }
        validate_curve_points(points)?;
        let mut sim_lane = self.lanes[lane_idx];
        let mut chunk = [0.0_f64; DIGEST_CHUNK_FRAMES];
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_update_f64(hash, self.sample_rate_hz);
        hash = fnv1a_update_u64(hash, frames as u64);
        let mut processed = 0usize;
        while processed < frames {
            let count = (frames - processed).min(DIGEST_CHUNK_FRAMES);
            let mut idx = 0usize;
            while idx < count {
                let abs_frame = start_frame.saturating_add((processed + idx) as u64);
                let target = evaluate_curve_at(points, abs_frame)?;
                sim_lane.set_target(target);
                chunk[idx] = sim_lane.next_sample();
                hash = fnv1a_update_f64(hash, chunk[idx]);
                idx += 1;
            }
            processed += count;
        }
        Ok(hash)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MultiRateDigestReport {
    pub rate_44100: u64,
    pub rate_48000: u64,
    pub rate_96000: u64,
    pub rate_192000: u64,
}

fn digest_for_rate(
    sample_rate_hz: f64,
    config: SmootherConfig,
    points: &[CurvePoint],
    duration_ms: f64,
) -> Result<u64, AutomationCurveError> {
    if !duration_ms.is_finite() || duration_ms < 0.0 {
        return Err(AutomationCurveError::NonFiniteParameter);
    }
    let frames = ((sample_rate_hz * duration_ms * 0.001).round() as usize).max(1);
    let bank = AutomationCurveSmoothBank::new(sample_rate_hz, 1, config)?;
    bank.compute_curve_digest(0, points, 0, frames)
}

pub fn compute_multi_rate_digest(
    config: SmootherConfig,
    points: &[CurvePoint],
    duration_ms: f64,
) -> Result<MultiRateDigestReport, AutomationCurveError> {
    validate_curve_points(points)?;
    config.validate()?;
    Ok(MultiRateDigestReport {
        rate_44100: digest_for_rate(44_100.0, config, points, duration_ms)?,
        rate_48000: digest_for_rate(48_000.0, config, points, duration_ms)?,
        rate_96000: digest_for_rate(96_000.0, config, points, duration_ms)?,
        rate_192000: digest_for_rate(192_000.0, config, points, duration_ms)?,
    })
}

#[cfg(test)]
mod tests;
