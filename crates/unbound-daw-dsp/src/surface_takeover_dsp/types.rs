use crate::BLOCK_FRAMES;
use crate::numeric_stability::sanitize_and_clamp_f64;

pub const SURFACE_TAKEOVER_BLOCK_FRAMES: usize = BLOCK_FRAMES;
pub const MAX_SURFACE_CHANNELS: usize = 16;
pub const BIT14_MAX: u16 = 16_383;
pub const BIT14_CENTER: u16 = 8_192;
pub const BIT7_MAX: u8 = 127;
pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
pub const DEFAULT_SMOOTH_TAU_MS: f64 = 12.0;
pub const DEFAULT_FEEDBACK_INTERVAL_MS: f64 = 8.0;
pub const DEFAULT_HYSTERESIS_DEADBAND: f64 = 2.5 / 16_383.0;
pub const DEFAULT_ADC_DEADBAND_14BIT: f64 = 2.0 / 16_383.0;
pub const EVENT_RING_CAPACITY: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeoverMode {
    Jump,
    PickUp,
    ValueScaling,
    RelativeTwosComp,
    RelativeBinaryOffset,
    RelativeSignMag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeoverStatus {
    Locked,
    AwaitingMoveUp,
    AwaitingMoveDown,
    Scaling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativeAccelCurve {
    Linear,
    Quadratic,
    SoftKnee,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmootherMode {
    OnePole,
    CriticallyDamped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackSuppressReason {
    None,
    Touched,
    WithinDeadband,
    Throttled,
    LoopGuard,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelativeEncoderConfig {
    pub step_size: f64,
    pub accel_curve: RelativeAccelCurve,
    pub accel_gain: f64,
    pub max_step_delta: f64,
}

impl Default for RelativeEncoderConfig {
    fn default() -> Self {
        Self {
            step_size: 1.0 / 128.0,
            accel_curve: RelativeAccelCurve::SoftKnee,
            accel_gain: 0.35,
            max_step_delta: 0.25,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakeoverConfig {
    pub mode: TakeoverMode,
    pub pickup_tolerance: f64,
    pub scaling_snap_tolerance: f64,
    pub relative: RelativeEncoderConfig,
}

impl Default for TakeoverConfig {
    fn default() -> Self {
        Self {
            mode: TakeoverMode::PickUp,
            pickup_tolerance: 4.0 / 16_383.0,
            scaling_snap_tolerance: 4.0 / 16_383.0,
            relative: RelativeEncoderConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmootherConfig {
    pub mode: SmootherMode,
    pub tau_ms: f64,
    pub adc_deadband: f64,
    pub median_window: usize,
    pub spike_clamp_delta: f64,
}

impl Default for SmootherConfig {
    fn default() -> Self {
        Self {
            mode: SmootherMode::CriticallyDamped,
            tau_ms: DEFAULT_SMOOTH_TAU_MS,
            adc_deadband: DEFAULT_ADC_DEADBAND_14BIT,
            median_window: 3,
            spike_clamp_delta: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorFeedbackConfig {
    pub min_interval_ms: f64,
    pub hysteresis_deadband: f64,
    pub touch_release_hold_ms: f64,
    pub echo_suppress_window_ms: f64,
    pub max_oscillation_reversals: u32,
}

impl Default for MotorFeedbackConfig {
    fn default() -> Self {
        Self {
            min_interval_ms: DEFAULT_FEEDBACK_INTERVAL_MS,
            hysteresis_deadband: DEFAULT_HYSTERESIS_DEADBAND,
            touch_release_hold_ms: 16.0,
            echo_suppress_window_ms: 12.0,
            max_oscillation_reversals: 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceChannelConfig {
    pub takeover: TakeoverConfig,
    pub smoother: SmootherConfig,
    pub feedback: MotorFeedbackConfig,
    pub initial_value: f64,
}

impl Default for SurfaceChannelConfig {
    fn default() -> Self {
        Self {
            takeover: TakeoverConfig::default(),
            smoother: SmootherConfig::default(),
            feedback: MotorFeedbackConfig::default(),
            initial_value: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HardwareInputKind {
    AbsoluteNormalized(f64),
    Absolute14Bit(u16),
    Absolute7Bit(u8),
    RelativeRawByte(u8),
    TouchChanged(bool),
    HostTargetChanged(f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HardwareInputEvent {
    pub sample_offset: usize,
    pub kind: HardwareInputKind,
}

impl HardwareInputEvent {
    pub const fn new(sample_offset: usize, kind: HardwareInputKind) -> Self {
        Self {
            sample_offset,
            kind,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorFeedbackFrame {
    pub channel: u8,
    pub target_normalized: f64,
    pub target_14bit: u16,
    pub emit_sample: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakeoverTelemetry {
    pub channel: u8,
    pub status: TakeoverStatus,
    pub hardware_value: f64,
    pub software_target: f64,
    pub smoothed_output: f64,
    pub is_touched: bool,
    pub jitter_suppressed_count: u64,
    pub feedback_sent_count: u64,
    pub feedback_suppressed_count: u64,
    pub last_suppress_reason: FeedbackSuppressReason,
}

impl Default for TakeoverTelemetry {
    fn default() -> Self {
        Self {
            channel: 0,
            status: TakeoverStatus::Locked,
            hardware_value: 0.0,
            software_target: 0.0,
            smoothed_output: 0.0,
            is_touched: false,
            jitter_suppressed_count: 0,
            feedback_sent_count: 0,
            feedback_suppressed_count: 0,
            last_suppress_reason: FeedbackSuppressReason::None,
        }
    }
}

#[inline]
pub fn sanitize_unit(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        sanitize_and_clamp_f64(value, 1.0).max(0.0)
    } else if fallback.is_finite() {
        sanitize_and_clamp_f64(fallback, 1.0).max(0.0)
    } else {
        0.0
    }
}

#[inline]
pub fn u14_to_unit(raw: u16) -> f64 {
    let clamped = raw.min(BIT14_MAX);
    f64::from(clamped) / f64::from(BIT14_MAX)
}

#[inline]
pub fn unit_to_u14(value: f64) -> u16 {
    let unit = sanitize_unit(value, 0.0);
    let scaled = (unit * f64::from(BIT14_MAX)).round();
    if scaled <= 0.0 {
        0
    } else if scaled >= f64::from(BIT14_MAX) {
        BIT14_MAX
    } else {
        scaled as u16
    }
}

#[inline]
pub fn u7_to_unit(raw: u8) -> f64 {
    let clamped = raw.min(BIT7_MAX);
    f64::from(clamped) / f64::from(BIT7_MAX)
}

#[inline]
pub fn unit_to_u7(value: f64) -> u8 {
    let unit = sanitize_unit(value, 0.0);
    let scaled = (unit * f64::from(BIT7_MAX)).round();
    if scaled <= 0.0 {
        0
    } else if scaled >= f64::from(BIT7_MAX) {
        BIT7_MAX
    } else {
        scaled as u8
    }
}
