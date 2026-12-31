use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

pub const MAX_SURFACE_CHANNELS: usize = 64;
pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const DENORMAL_FLUSH_THRESHOLD: f64 = 1e-24;
pub const MCU_PITCH_BEND_MAX: u16 = 16_383;
pub const DEFAULT_UNITY_RAW_0DB: u16 = 12_288;
pub const DEFAULT_FADER_DEADBAND_RAW: u16 = 2;
pub const DEFAULT_TAPER_EXPONENT: f64 = 1.0;
pub const MIN_TAPER_EXPONENT: f64 = 0.25;
pub const MAX_TAPER_EXPONENT: f64 = 4.0;
pub const DEFAULT_PICKUP_WINDOW: f64 = 0.02;
pub const DEFAULT_ECHO_SUPPRESSION_MS: f64 = 120.0;
pub const DEFAULT_FEEDBACK_MIN_INTERVAL_MS: f64 = 8.0;
pub const DEFAULT_TOUCH_RETURN_MS: f64 = 150.0;
pub const DEFAULT_NATURAL_FREQ_HZ: f64 = 14.0;
pub const MIN_NATURAL_FREQ_HZ: f64 = 0.5;
pub const MAX_NATURAL_FREQ_HZ: f64 = 80.0;
pub const DEFAULT_DAMPING_RATIO: f64 = 1.0;
pub const MIN_DAMPING_RATIO: f64 = 0.2;
pub const MAX_DAMPING_RATIO: f64 = 4.0;
pub const DEFAULT_MAX_VELOCITY_PER_SEC: f64 = 6.0;
pub const MIN_VELOCITY_PER_SEC: f64 = 0.1;
pub const MAX_VELOCITY_PER_SEC: f64 = 100.0;
pub const DEFAULT_DEADBAND_NORM: f64 = 0.000_1;
pub const MAX_DEADBAND_NORM: f64 = 0.05;
pub const DEFAULT_MAX_STEP_DELTA: f64 = 0.004;
pub const MAX_TOUCH_RETURN_MS: f64 = 5_000.0;
pub const MAX_ECHO_SUPPRESSION_MS: f64 = 2_000.0;
pub const MAX_FEEDBACK_INTERVAL_MS: f64 = 500.0;
pub const MIN_PICKUP_WINDOW: f64 = 0.001;
pub const MAX_PICKUP_WINDOW: f64 = 0.25;
pub const MOTOR_SUBSTEPS_MAX: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CtrlSurfaceResponseError {
    InvalidSampleRate,
    InvalidChannelIndex {
        index: usize,
        max: usize,
    },
    InvalidChannelCount {
        count: usize,
        max: usize,
    },
    InvalidCalibrationRange {
        raw_min: u16,
        raw_unity: u16,
        raw_max: u16,
    },
    InvalidRawValue {
        raw: u16,
    },
    InvalidMotorParams,
    InvalidNormalizedValue,
    InvalidBlockLength,
    InvalidTimingParam,
}

impl fmt::Display for CtrlSurfaceResponseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                write!(f, "采样率无效，必须在 8000 Hz 至 384000 Hz 之间")
            }
            Self::InvalidChannelIndex { index, max } => {
                write!(f, "控制面通道索引越界：{}，允许上限为 {}", index, max)
            }
            Self::InvalidChannelCount { count, max } => {
                write!(f, "控制面通道数量无效：{}，允许范围为 1 至 {}", count, max)
            }
            Self::InvalidCalibrationRange {
                raw_min,
                raw_unity,
                raw_max,
            } => {
                write!(
                    f,
                    "推子校准范围无效：最小值 {}、0dB 基准 {}、最大值 {}",
                    raw_min, raw_unity, raw_max
                )
            }
            Self::InvalidRawValue { raw } => {
                write!(f, "14 位原始推子值越界：{}，允许上限为 16383", raw)
            }
            Self::InvalidMotorParams => {
                write!(f, "电机阻尼参数超出合法物理范围")
            }
            Self::InvalidNormalizedValue => {
                write!(f, "归一化参数值无效，必须为有限实数")
            }
            Self::InvalidBlockLength => {
                write!(f, "音频块输入与输出缓冲区长度不一致")
            }
            Self::InvalidTimingParam => {
                write!(f, "防回环、反馈限频或轻触回归时间参数超出合法范围")
            }
        }
    }
}

impl Error for CtrlSurfaceResponseError {}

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
pub fn sanitize_unit(value: f64, fallback: f64) -> f64 {
    let safe_fallback = if fallback.is_finite() {
        flush_denormal(fallback).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if !value.is_finite() {
        return safe_fallback;
    }
    flush_denormal(value).clamp(0.0, 1.0)
}

#[inline]
pub fn sanitize_unit_f32(value: f32, fallback: f32) -> f32 {
    let safe_fallback = if fallback.is_finite() && fallback.abs() >= 1e-24_f32 {
        fallback.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if !value.is_finite() {
        return safe_fallback;
    }
    if value.abs() < 1e-24_f32 {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeoverMode {
    ImmediateJump,
    PickupLatch,
    ValueScaling,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderCalibrationCurve {
    pub raw_min: u16,
    pub raw_unity_0db: u16,
    pub raw_max: u16,
    pub deadband_raw: u16,
    pub taper_exponent: f64,
}

impl Default for FaderCalibrationCurve {
    fn default() -> Self {
        Self {
            raw_min: 0,
            raw_unity_0db: DEFAULT_UNITY_RAW_0DB,
            raw_max: MCU_PITCH_BEND_MAX,
            deadband_raw: DEFAULT_FADER_DEADBAND_RAW,
            taper_exponent: DEFAULT_TAPER_EXPONENT,
        }
    }
}

impl FaderCalibrationCurve {
    pub fn linear_mcu() -> Self {
        Self {
            raw_min: 0,
            raw_unity_0db: MCU_PITCH_BEND_MAX / 2,
            raw_max: MCU_PITCH_BEND_MAX,
            deadband_raw: 0,
            taper_exponent: 1.0,
        }
    }

    pub fn validate(&self) -> Result<(), CtrlSurfaceResponseError> {
        if self.raw_max > MCU_PITCH_BEND_MAX
            || self.raw_min >= self.raw_max
            || self.raw_unity_0db < self.raw_min
            || self.raw_unity_0db > self.raw_max
        {
            return Err(CtrlSurfaceResponseError::InvalidCalibrationRange {
                raw_min: self.raw_min,
                raw_unity: self.raw_unity_0db,
                raw_max: self.raw_max,
            });
        }
        let max_span = self.raw_max - self.raw_min;
        if self.deadband_raw.saturating_mul(2) >= max_span {
            return Err(CtrlSurfaceResponseError::InvalidCalibrationRange {
                raw_min: self.raw_min,
                raw_unity: self.raw_unity_0db,
                raw_max: self.raw_max,
            });
        }
        if !self.taper_exponent.is_finite()
            || self.taper_exponent < MIN_TAPER_EXPONENT
            || self.taper_exponent > MAX_TAPER_EXPONENT
        {
            return Err(CtrlSurfaceResponseError::InvalidMotorParams);
        }
        Ok(())
    }

    #[inline]
    pub fn raw_to_norm(&self, raw: u16) -> f64 {
        let clamped_raw = raw.clamp(self.raw_min, self.raw_max);
        if clamped_raw <= self.raw_min.saturating_add(self.deadband_raw) {
            return 0.0;
        }
        if clamped_raw >= self.raw_max.saturating_sub(self.deadband_raw) {
            return 1.0;
        }
        let span = (self.raw_max - self.raw_min) as f64;
        if span <= 0.0 {
            return 0.0;
        }
        let linear = ((clamped_raw - self.raw_min) as f64 / span).clamp(0.0, 1.0);
        let exponent = if self.taper_exponent.is_finite() {
            self.taper_exponent
                .clamp(MIN_TAPER_EXPONENT, MAX_TAPER_EXPONENT)
        } else {
            DEFAULT_TAPER_EXPONENT
        };
        sanitize_unit(linear.powf(exponent), 0.0)
    }

    #[inline]
    pub fn norm_to_raw(&self, norm: f64) -> u16 {
        let safe_norm = sanitize_unit(norm, 0.0);
        if safe_norm <= 0.0 {
            return self.raw_min;
        }
        if safe_norm >= 1.0 {
            return self.raw_max;
        }
        let exponent = if self.taper_exponent.is_finite() {
            self.taper_exponent
                .clamp(MIN_TAPER_EXPONENT, MAX_TAPER_EXPONENT)
        } else {
            DEFAULT_TAPER_EXPONENT
        };
        let linear = safe_norm.powf(1.0 / exponent).clamp(0.0, 1.0);
        let span = (self.raw_max - self.raw_min) as f64;
        let mapped = self.raw_min as f64 + linear * span;
        let rounded = mapped.round();
        if !rounded.is_finite() {
            return self.raw_min;
        }
        rounded.clamp(self.raw_min as f64, self.raw_max as f64) as u16
    }

    #[inline]
    pub fn unity_norm(&self) -> f64 {
        self.raw_to_norm(self.raw_unity_0db)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorDampingConfig {
    pub natural_freq_hz: f64,
    pub damping_ratio: f64,
    pub max_velocity_per_sec: f64,
    pub deadband_norm: f64,
    pub max_step_delta: f64,
    pub touch_return_ms: f64,
    pub echo_suppression_ms: f64,
    pub feedback_min_interval_ms: f64,
    pub pickup_window: f64,
}

impl Default for MotorDampingConfig {
    fn default() -> Self {
        Self {
            natural_freq_hz: DEFAULT_NATURAL_FREQ_HZ,
            damping_ratio: DEFAULT_DAMPING_RATIO,
            max_velocity_per_sec: DEFAULT_MAX_VELOCITY_PER_SEC,
            deadband_norm: DEFAULT_DEADBAND_NORM,
            max_step_delta: DEFAULT_MAX_STEP_DELTA,
            touch_return_ms: DEFAULT_TOUCH_RETURN_MS,
            echo_suppression_ms: DEFAULT_ECHO_SUPPRESSION_MS,
            feedback_min_interval_ms: DEFAULT_FEEDBACK_MIN_INTERVAL_MS,
            pickup_window: DEFAULT_PICKUP_WINDOW,
        }
    }
}

impl MotorDampingConfig {
    pub fn validate(&self) -> Result<(), CtrlSurfaceResponseError> {
        if !self.natural_freq_hz.is_finite()
            || self.natural_freq_hz < MIN_NATURAL_FREQ_HZ
            || self.natural_freq_hz > MAX_NATURAL_FREQ_HZ
        {
            return Err(CtrlSurfaceResponseError::InvalidMotorParams);
        }
        if !self.damping_ratio.is_finite()
            || self.damping_ratio < MIN_DAMPING_RATIO
            || self.damping_ratio > MAX_DAMPING_RATIO
        {
            return Err(CtrlSurfaceResponseError::InvalidMotorParams);
        }
        if !self.max_velocity_per_sec.is_finite()
            || self.max_velocity_per_sec < MIN_VELOCITY_PER_SEC
            || self.max_velocity_per_sec > MAX_VELOCITY_PER_SEC
        {
            return Err(CtrlSurfaceResponseError::InvalidMotorParams);
        }
        if !self.deadband_norm.is_finite()
            || self.deadband_norm < 0.0
            || self.deadband_norm > MAX_DEADBAND_NORM
        {
            return Err(CtrlSurfaceResponseError::InvalidMotorParams);
        }
        if !self.max_step_delta.is_finite()
            || self.max_step_delta <= 0.0
            || self.max_step_delta > 1.0
        {
            return Err(CtrlSurfaceResponseError::InvalidMotorParams);
        }
        if !self.touch_return_ms.is_finite()
            || self.touch_return_ms < 1.0
            || self.touch_return_ms > MAX_TOUCH_RETURN_MS
        {
            return Err(CtrlSurfaceResponseError::InvalidTimingParam);
        }
        if !self.echo_suppression_ms.is_finite()
            || self.echo_suppression_ms < 0.0
            || self.echo_suppression_ms > MAX_ECHO_SUPPRESSION_MS
        {
            return Err(CtrlSurfaceResponseError::InvalidTimingParam);
        }
        if !self.feedback_min_interval_ms.is_finite()
            || self.feedback_min_interval_ms < 0.0
            || self.feedback_min_interval_ms > MAX_FEEDBACK_INTERVAL_MS
        {
            return Err(CtrlSurfaceResponseError::InvalidTimingParam);
        }
        if !self.pickup_window.is_finite()
            || self.pickup_window < MIN_PICKUP_WINDOW
            || self.pickup_window > MAX_PICKUP_WINDOW
        {
            return Err(CtrlSurfaceResponseError::InvalidMotorParams);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorDampingState {
    pub position: f64,
    pub velocity: f64,
    pub target: f64,
    pub is_settled: bool,
}

impl Default for MotorDampingState {
    fn default() -> Self {
        Self {
            position: 0.0,
            velocity: 0.0,
            target: 0.0,
            is_settled: true,
        }
    }
}

impl MotorDampingState {
    pub fn new(initial_position: f64) -> Self {
        let safe = sanitize_unit(initial_position, 0.0);
        Self {
            position: safe,
            velocity: 0.0,
            target: safe,
            is_settled: true,
        }
    }

    pub fn reset(&mut self, value: f64) {
        let safe = sanitize_unit(value, 0.0);
        self.position = safe;
        self.velocity = 0.0;
        self.target = safe;
        self.is_settled = true;
    }

    #[inline]
    pub fn step(&mut self, target: f64, dt_sec: f64, config: &MotorDampingConfig) -> f64 {
        let safe_target = sanitize_unit(target, self.position);
        self.target = safe_target;

        let safe_dt = sanitize_finite(dt_sec, 0.0);
        if safe_dt <= 0.0 {
            self.position = sanitize_unit(self.position, safe_target);
            self.velocity = flush_denormal(self.velocity);
            return self.position;
        }

        let omega = 2.0
            * PI
            * config
                .natural_freq_hz
                .clamp(MIN_NATURAL_FREQ_HZ, MAX_NATURAL_FREQ_HZ);
        let zeta = config
            .damping_ratio
            .clamp(MIN_DAMPING_RATIO, MAX_DAMPING_RATIO);
        let max_vel = config
            .max_velocity_per_sec
            .clamp(MIN_VELOCITY_PER_SEC, MAX_VELOCITY_PER_SEC);
        let deadband = config.deadband_norm.clamp(0.0, MAX_DEADBAND_NORM);
        let max_step = config.max_step_delta.clamp(1e-6, 1.0);

        let start_pos = sanitize_unit(self.position, safe_target);
        let mut pos = start_pos;
        let mut vel = sanitize_finite(self.velocity, 0.0);

        let substeps = ((omega * safe_dt * 4.0).ceil() as usize).clamp(1, MOTOR_SUBSTEPS_MAX);
        let sub_dt = safe_dt / substeps as f64;
        let stiffness = omega * omega;
        let damping = 2.0 * zeta * omega;

        let mut step_index = 0;
        while step_index < substeps {
            let error = safe_target - pos;
            if error.abs() <= deadband && vel.abs() <= deadband * omega.max(1.0) {
                pos = safe_target;
                vel = 0.0;
                break;
            }
            let accel = stiffness * error - damping * vel;
            vel = (vel + accel * sub_dt).clamp(-max_vel, max_vel);
            pos = (pos + vel * sub_dt).clamp(0.0, 1.0);
            if (pos <= 0.0 && vel < 0.0) || (pos >= 1.0 && vel > 0.0) {
                vel = 0.0;
            }
            step_index += 1;
        }

        let delta = pos - start_pos;
        if delta.abs() > max_step {
            let limited_delta = delta.signum() * max_step;
            pos = (start_pos + limited_delta).clamp(0.0, 1.0);
            if safe_dt > 0.0 {
                vel = (limited_delta / safe_dt).clamp(-max_vel, max_vel);
            }
        }

        let final_error = (safe_target - pos).abs();
        let settled = final_error <= deadband && vel.abs() <= deadband * omega.max(1.0);
        if settled {
            pos = safe_target;
            vel = 0.0;
        }

        self.position = sanitize_unit(pos, start_pos);
        self.velocity = flush_denormal(vel);
        self.is_settled = settled;
        self.position
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchReturnEnvelope {
    pub active: bool,
    pub start_value: f64,
    pub elapsed_sec: f64,
    pub duration_sec: f64,
}

impl Default for TouchReturnEnvelope {
    fn default() -> Self {
        Self {
            active: false,
            start_value: 0.0,
            elapsed_sec: 0.0,
            duration_sec: DEFAULT_TOUCH_RETURN_MS * 0.001,
        }
    }
}

impl TouchReturnEnvelope {
    pub fn trigger(&mut self, from_value: f64, duration_ms: f64) {
        self.active = true;
        self.start_value = sanitize_unit(from_value, 0.0);
        self.elapsed_sec = 0.0;
        let clamped_ms =
            sanitize_finite(duration_ms, DEFAULT_TOUCH_RETURN_MS).clamp(1.0, MAX_TOUCH_RETURN_MS);
        self.duration_sec = clamped_ms * 0.001;
    }

    pub fn cancel(&mut self) {
        self.active = false;
        self.elapsed_sec = 0.0;
    }

    #[inline]
    pub fn evaluate_and_advance(&mut self, automation_target: f64, dt_sec: f64) -> f64 {
        let safe_target = sanitize_unit(automation_target, self.start_value);
        if !self.active {
            return safe_target;
        }
        let safe_dt = sanitize_finite(dt_sec, 0.0).max(0.0);
        self.elapsed_sec = flush_denormal(self.elapsed_sec + safe_dt);
        if self.duration_sec <= 0.0 || self.elapsed_sec >= self.duration_sec {
            self.active = false;
            self.elapsed_sec = 0.0;
            return safe_target;
        }
        let progress = (self.elapsed_sec / self.duration_sec).clamp(0.0, 1.0);
        let weight = 0.5 * (1.0 - (PI * progress).cos());
        let blended = self.start_value + (safe_target - self.start_value) * weight;
        sanitize_unit(blended, safe_target)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceSampleOutput {
    pub control_value: f64,
    pub motor_position: f64,
    pub is_returning: bool,
    pub is_settled: bool,
    pub override_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceChannelTelemetry {
    pub position: f64,
    pub velocity: f64,
    pub target: f64,
    pub output_value: f64,
    pub is_touched: bool,
    pub pickup_latched: bool,
    pub is_returning: bool,
    pub is_settled: bool,
    pub echo_suppressed: bool,
    pub suppressed_echo_count: u64,
    pub emitted_feedback_count: u64,
    pub last_emitted_raw: u16,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceChannelResponse {
    pub calibration: FaderCalibrationCurve,
    pub config: MotorDampingConfig,
    pub takeover_mode: TakeoverMode,
    pub motor: MotorDampingState,
    pub touch_return: TouchReturnEnvelope,
    pub manual_value: f64,
    pub automation_target: f64,
    pub last_hw_norm: f64,
    pub scaling_anchor_hw: f64,
    pub scaling_anchor_host: f64,
    pub scaling_active: bool,
    pub pickup_latched: bool,
    pub is_touched: bool,
    pub echo_suppress_remaining_samples: u64,
    pub feedback_cooldown_remaining_samples: u64,
    pub last_emitted_raw: u16,
    pub suppressed_echo_count: u64,
    pub emitted_feedback_count: u64,
    pub last_output_value: f64,
}

impl Default for SurfaceChannelResponse {
    fn default() -> Self {
        Self::new(0.0)
    }
}

impl SurfaceChannelResponse {
    pub fn new(initial_value: f64) -> Self {
        let safe = sanitize_unit(initial_value, 0.0);
        let calibration = FaderCalibrationCurve::default();
        let initial_raw = calibration.norm_to_raw(safe);
        Self {
            calibration,
            config: MotorDampingConfig::default(),
            takeover_mode: TakeoverMode::ImmediateJump,
            motor: MotorDampingState::new(safe),
            touch_return: TouchReturnEnvelope::default(),
            manual_value: safe,
            automation_target: safe,
            last_hw_norm: safe,
            scaling_anchor_hw: safe,
            scaling_anchor_host: safe,
            scaling_active: false,
            pickup_latched: true,
            is_touched: false,
            echo_suppress_remaining_samples: 0,
            feedback_cooldown_remaining_samples: 0,
            last_emitted_raw: initial_raw,
            suppressed_echo_count: 0,
            emitted_feedback_count: 0,
            last_output_value: safe,
        }
    }

    pub fn reset(&mut self, initial_value: f64) {
        let safe = sanitize_unit(initial_value, 0.0);
        self.motor.reset(safe);
        self.touch_return.cancel();
        self.manual_value = safe;
        self.automation_target = safe;
        self.last_hw_norm = safe;
        self.scaling_anchor_hw = safe;
        self.scaling_anchor_host = safe;
        self.scaling_active = false;
        self.pickup_latched = self.takeover_mode == TakeoverMode::ImmediateJump;
        self.is_touched = false;
        self.echo_suppress_remaining_samples = 0;
        self.feedback_cooldown_remaining_samples = 0;
        self.last_emitted_raw = self.calibration.norm_to_raw(safe);
        self.last_output_value = safe;
    }

    pub fn set_takeover_mode(&mut self, mode: TakeoverMode) {
        self.takeover_mode = mode;
        match mode {
            TakeoverMode::ImmediateJump => {
                self.pickup_latched = true;
                self.scaling_active = false;
            }
            TakeoverMode::PickupLatch => {
                self.pickup_latched =
                    (self.last_hw_norm - self.last_output_value).abs() <= self.config.pickup_window;
                self.scaling_active = false;
            }
            TakeoverMode::ValueScaling => {
                self.pickup_latched = false;
                self.scaling_active = true;
                self.scaling_anchor_hw = self.last_hw_norm;
                self.scaling_anchor_host = self.last_output_value;
            }
        }
    }

    pub fn set_automation_target(&mut self, target: f64) {
        self.automation_target = sanitize_unit(target, self.automation_target);
    }

    pub fn on_touch(&mut self, touched: bool, automation_value: f64) {
        let safe_auto = sanitize_unit(automation_value, self.automation_target);
        self.automation_target = safe_auto;
        if touched && !self.is_touched {
            self.is_touched = true;
            self.touch_return.cancel();
            self.manual_value = self.last_output_value;
            if self.takeover_mode == TakeoverMode::ValueScaling {
                self.scaling_anchor_hw = self.last_hw_norm;
                self.scaling_anchor_host = self.last_output_value;
                self.scaling_active = true;
            }
        } else if !touched && self.is_touched {
            self.is_touched = false;
            self.touch_return
                .trigger(self.last_output_value, self.config.touch_return_ms);
        }
    }

    pub fn on_hardware_raw(&mut self, raw: u16, sample_rate_hz: f64) -> f64 {
        let hw_norm = self.calibration.raw_to_norm(raw);
        self.on_hardware_norm(hw_norm, sample_rate_hz)
    }

    pub fn on_hardware_norm(&mut self, hw_norm: f64, sample_rate_hz: f64) -> f64 {
        let safe_hw = sanitize_unit(hw_norm, self.last_hw_norm);
        let prev_hw = self.last_hw_norm;
        self.last_hw_norm = safe_hw;

        let safe_sr = sanitize_finite(sample_rate_hz, DEFAULT_SAMPLE_RATE_HZ)
            .clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let suppress_samples = ((self.config.echo_suppression_ms * 0.001) * safe_sr).round();
        if suppress_samples.is_finite() && suppress_samples > 0.0 {
            self.echo_suppress_remaining_samples = suppress_samples as u64;
        }

        match self.takeover_mode {
            TakeoverMode::ImmediateJump => {
                self.pickup_latched = true;
                self.manual_value = safe_hw;
                self.touch_return.cancel();
                self.manual_value
            }
            TakeoverMode::PickupLatch => {
                let host = self.last_output_value;
                let window = self
                    .config
                    .pickup_window
                    .clamp(MIN_PICKUP_WINDOW, MAX_PICKUP_WINDOW);
                let crossed = (prev_hw <= host && safe_hw >= host)
                    || (prev_hw >= host && safe_hw <= host)
                    || (safe_hw - host).abs() <= window;
                if self.pickup_latched || crossed {
                    self.pickup_latched = true;
                    self.manual_value = safe_hw;
                    self.touch_return.cancel();
                }
                self.manual_value
            }
            TakeoverMode::ValueScaling => {
                if !self.scaling_active {
                    self.scaling_anchor_hw = prev_hw;
                    self.scaling_anchor_host = self.last_output_value;
                    self.scaling_active = true;
                }
                let scaled = if safe_hw >= self.scaling_anchor_hw {
                    let denom = (1.0 - self.scaling_anchor_hw).max(1e-6);
                    let ratio = ((safe_hw - self.scaling_anchor_hw) / denom).clamp(0.0, 1.0);
                    self.scaling_anchor_host + (1.0 - self.scaling_anchor_host) * ratio
                } else {
                    let denom = self.scaling_anchor_hw.max(1e-6);
                    let ratio = (safe_hw / denom).clamp(0.0, 1.0);
                    self.scaling_anchor_host * ratio
                };
                self.manual_value = sanitize_unit(scaled, self.last_output_value);
                if (self.manual_value - safe_hw).abs() <= self.config.deadband_norm.max(0.001) {
                    self.pickup_latched = true;
                }
                self.touch_return.cancel();
                self.manual_value
            }
        }
    }

    #[inline]
    pub fn process_sample(&mut self, automation_target: f64, dt_sec: f64) -> SurfaceSampleOutput {
        let safe_auto = sanitize_unit(automation_target, self.automation_target);
        self.automation_target = safe_auto;

        if self.echo_suppress_remaining_samples > 0 {
            self.echo_suppress_remaining_samples -= 1;
        }
        if self.feedback_cooldown_remaining_samples > 0 {
            self.feedback_cooldown_remaining_samples -= 1;
        }

        let desired_target = if self.is_touched {
            self.manual_value
        } else if self.touch_return.active {
            self.touch_return.evaluate_and_advance(safe_auto, dt_sec)
        } else {
            safe_auto
        };

        let smoothed = self.motor.step(desired_target, dt_sec, &self.config);
        self.last_output_value = smoothed;

        SurfaceSampleOutput {
            control_value: smoothed,
            motor_position: self.motor.position,
            is_returning: self.touch_return.active,
            is_settled: self.motor.is_settled,
            override_active: self.is_touched,
        }
    }

    pub fn process_block(
        &mut self,
        automation_targets: &[f64],
        out_values: &mut [f64],
        sample_rate_hz: f64,
    ) -> Result<usize, CtrlSurfaceResponseError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(CtrlSurfaceResponseError::InvalidSampleRate);
        }
        if automation_targets.len() != out_values.len() {
            return Err(CtrlSurfaceResponseError::InvalidBlockLength);
        }
        let dt_sec = 1.0 / sample_rate_hz;
        let mut idx = 0;
        while idx < automation_targets.len() {
            let output = self.process_sample(automation_targets[idx], dt_sec);
            out_values[idx] = output.control_value;
            idx += 1;
        }
        Ok(automation_targets.len())
    }

    #[inline]
    pub fn maybe_emit_motor_feedback(&mut self, sample_rate_hz: f64) -> Option<u16> {
        if self.is_touched || self.echo_suppress_remaining_samples > 0 {
            self.suppressed_echo_count = self.suppressed_echo_count.saturating_add(1);
            return None;
        }
        if self.feedback_cooldown_remaining_samples > 0 {
            return None;
        }
        let candidate_raw = self.calibration.norm_to_raw(self.motor.position);
        let diff = candidate_raw.abs_diff(self.last_emitted_raw);
        if diff <= self.calibration.deadband_raw {
            return None;
        }
        self.last_emitted_raw = candidate_raw;
        self.emitted_feedback_count = self.emitted_feedback_count.saturating_add(1);

        let safe_sr = sanitize_finite(sample_rate_hz, DEFAULT_SAMPLE_RATE_HZ)
            .clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let cooldown = ((self.config.feedback_min_interval_ms * 0.001) * safe_sr).round();
        if cooldown.is_finite() && cooldown > 0.0 {
            self.feedback_cooldown_remaining_samples = cooldown as u64;
        }
        Some(candidate_raw)
    }

    pub fn telemetry(&self) -> SurfaceChannelTelemetry {
        SurfaceChannelTelemetry {
            position: self.motor.position,
            velocity: self.motor.velocity,
            target: self.motor.target,
            output_value: self.last_output_value,
            is_touched: self.is_touched,
            pickup_latched: self.pickup_latched,
            is_returning: self.touch_return.active,
            is_settled: self.motor.is_settled,
            echo_suppressed: self.is_touched || self.echo_suppress_remaining_samples > 0,
            suppressed_echo_count: self.suppressed_echo_count,
            emitted_feedback_count: self.emitted_feedback_count,
            last_emitted_raw: self.last_emitted_raw,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CtrlSurfaceResponseBank {
    channels: [SurfaceChannelResponse; MAX_SURFACE_CHANNELS],
    active_channels: usize,
    sample_rate_hz: f64,
}

impl Default for CtrlSurfaceResponseBank {
    fn default() -> Self {
        Self {
            channels: [SurfaceChannelResponse::new(0.0); MAX_SURFACE_CHANNELS],
            active_channels: 8,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
        }
    }
}

impl CtrlSurfaceResponseBank {
    pub fn new(
        active_channels: usize,
        sample_rate_hz: f64,
    ) -> Result<Self, CtrlSurfaceResponseError> {
        if active_channels == 0 || active_channels > MAX_SURFACE_CHANNELS {
            return Err(CtrlSurfaceResponseError::InvalidChannelCount {
                count: active_channels,
                max: MAX_SURFACE_CHANNELS,
            });
        }
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(CtrlSurfaceResponseError::InvalidSampleRate);
        }
        Ok(Self {
            channels: [SurfaceChannelResponse::new(0.0); MAX_SURFACE_CHANNELS],
            active_channels,
            sample_rate_hz,
        })
    }

    pub fn active_channels(&self) -> usize {
        self.active_channels
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn set_sample_rate_hz(
        &mut self,
        sample_rate_hz: f64,
    ) -> Result<(), CtrlSurfaceResponseError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(CtrlSurfaceResponseError::InvalidSampleRate);
        }
        self.sample_rate_hz = sample_rate_hz;
        Ok(())
    }

    fn check_channel(&self, channel: usize) -> Result<(), CtrlSurfaceResponseError> {
        if channel >= self.active_channels {
            return Err(CtrlSurfaceResponseError::InvalidChannelIndex {
                index: channel,
                max: self.active_channels.saturating_sub(1),
            });
        }
        Ok(())
    }

    pub fn configure_channel(
        &mut self,
        channel: usize,
        calibration: FaderCalibrationCurve,
        config: MotorDampingConfig,
        takeover_mode: TakeoverMode,
    ) -> Result<(), CtrlSurfaceResponseError> {
        self.check_channel(channel)?;
        calibration.validate()?;
        config.validate()?;
        let ch = &mut self.channels[channel];
        ch.calibration = calibration;
        ch.config = config;
        ch.set_takeover_mode(takeover_mode);
        Ok(())
    }

    pub fn on_touch(
        &mut self,
        channel: usize,
        touched: bool,
        automation_value: f64,
    ) -> Result<(), CtrlSurfaceResponseError> {
        self.check_channel(channel)?;
        self.channels[channel].on_touch(touched, automation_value);
        Ok(())
    }

    pub fn on_hardware_raw(
        &mut self,
        channel: usize,
        raw: u16,
    ) -> Result<f64, CtrlSurfaceResponseError> {
        self.check_channel(channel)?;
        if raw > MCU_PITCH_BEND_MAX {
            return Err(CtrlSurfaceResponseError::InvalidRawValue { raw });
        }
        Ok(self.channels[channel].on_hardware_raw(raw, self.sample_rate_hz))
    }

    pub fn process_sample_channel(
        &mut self,
        channel: usize,
        automation_target: f64,
    ) -> Result<SurfaceSampleOutput, CtrlSurfaceResponseError> {
        self.check_channel(channel)?;
        let dt_sec = 1.0 / self.sample_rate_hz;
        Ok(self.channels[channel].process_sample(automation_target, dt_sec))
    }

    pub fn process_block_channel(
        &mut self,
        channel: usize,
        automation_targets: &[f64],
        out_values: &mut [f64],
    ) -> Result<usize, CtrlSurfaceResponseError> {
        self.check_channel(channel)?;
        self.channels[channel].process_block(automation_targets, out_values, self.sample_rate_hz)
    }

    pub fn poll_motor_feedback(
        &mut self,
        channel: usize,
    ) -> Result<Option<u16>, CtrlSurfaceResponseError> {
        self.check_channel(channel)?;
        Ok(self.channels[channel].maybe_emit_motor_feedback(self.sample_rate_hz))
    }

    pub fn poll_all_feedback(&mut self, out_frames: &mut [(usize, u16)]) -> usize {
        let mut written = 0;
        let mut ch_idx = 0;
        while ch_idx < self.active_channels && written < out_frames.len() {
            if let Some(raw) = self.channels[ch_idx].maybe_emit_motor_feedback(self.sample_rate_hz)
            {
                out_frames[written] = (ch_idx, raw);
                written += 1;
            }
            ch_idx += 1;
        }
        written
    }

    pub fn telemetry(
        &self,
        channel: usize,
    ) -> Result<SurfaceChannelTelemetry, CtrlSurfaceResponseError> {
        self.check_channel(channel)?;
        Ok(self.channels[channel].telemetry())
    }

    pub fn reset_channel(
        &mut self,
        channel: usize,
        initial_value: f64,
    ) -> Result<(), CtrlSurfaceResponseError> {
        self.check_channel(channel)?;
        self.channels[channel].reset(initial_value);
        Ok(())
    }

    pub fn reset_all(&mut self, initial_value: f64) {
        let mut ch_idx = 0;
        while ch_idx < self.active_channels {
            self.channels[ch_idx].reset(initial_value);
            ch_idx += 1;
        }
    }
}

#[cfg(test)]
mod tests;
