use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_QUATERNION_NORM: f64 = 1e-9;
const GIMBAL_LOCK_COS_EPSILON: f64 = 1e-6;
const SLERP_LINEAR_THRESHOLD: f64 = 0.9995;
const MIN_SAMPLE_RATE_HZ: f64 = 10.0;
const MAX_SAMPLE_RATE_HZ: f64 = 4000.0;
const MAX_LATENCY_BUDGET_LIMIT_MS: f64 = 250.0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;

fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn require_finite(value: f64, field: &'static str) -> Result<f64, HeadTrackingSpecError> {
    if value.is_finite() {
        Ok(sanitize_zero(value))
    } else {
        Err(HeadTrackingSpecError::NonFiniteInput { field })
    }
}

fn wrap_degrees_signed(degrees: f64) -> f64 {
    let mut wrapped = (degrees + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped <= -180.0 {
        wrapped += 360.0;
    }
    sanitize_zero(wrapped)
}

fn deg_to_rad(degrees: f64) -> f64 {
    degrees * (PI / 180.0)
}

fn rad_to_deg(radians: f64) -> f64 {
    radians * (180.0 / PI)
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    let mut state = hash;
    for byte in value.to_le_bytes() {
        state ^= u64::from(byte);
        state = state.wrapping_mul(FNV1A_PRIME);
    }
    state
}

fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let quantized = (sanitize_zero(value) * 1_000_000.0).round() as i64;
    fnv1a_update_u64(hash, quantized as u64)
}

#[derive(Debug, Clone, PartialEq)]
pub enum HeadTrackingSpecError {
    NonFiniteInput { field: &'static str },
    ZeroNormQuaternion,
    InvalidSampleRate { sample_rate_hz: f64 },
    InvalidCutoffFrequency { cutoff_hz: f64, nyquist_hz: f64 },
    InvalidFusionWeight { alpha: f64 },
    InvalidDriftRate { drift_deg_per_sec: f64 },
    InvalidDeadzone { deadzone_deg: f64 },
    InvalidConfidence { confidence: f64 },
    InvalidLatencyBudget { latency_ms: f64 },
    InvalidLimitRange { axis: &'static str },
    InvalidInterpolationFactor { factor: f64 },
    EmptyTelemetryBatch,
}

impl HeadTrackingSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteInput { .. } => "输入参数包含非有限数值（空值或无穷大）",
            Self::ZeroNormQuaternion => "四元数模长接近于零，无法执行单位化",
            Self::InvalidSampleRate { .. } => "惯性传感器采样率超出有效正区间范围",
            Self::InvalidCutoffFrequency { .. } => "低通滤波截止频率必须大于零且低于奈奎斯特频率",
            Self::InvalidFusionWeight { .. } => "互补滤波融合权重必须位于零到一之间",
            Self::InvalidDriftRate { .. } => "偏航漂移自动回中速率超出有效非负范围",
            Self::InvalidDeadzone { .. } => "微动死区抑制角度超出有效非负范围",
            Self::InvalidConfidence { .. } => "传感器追踪置信度必须位于零到一之间",
            Self::InvalidLatencyBudget { .. } => "头部追踪双耳延迟预算超出有效正区间范围",
            Self::InvalidLimitRange { .. } => "俯仰或滚转物理限幅角度范围非法",
            Self::InvalidInterpolationFactor { .. } => "球面线性插值系数必须位于零到一之间",
            Self::EmptyTelemetryBatch => "传感器采样批次为空，无法执行双耳声场稳定审计",
        }
    }
}

impl fmt::Display for HeadTrackingSpecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { field } => {
                write!(formatter, "{}：字段「{}」", self.message_zh(), field)
            }
            Self::ZeroNormQuaternion => write!(formatter, "{}", self.message_zh()),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    formatter,
                    "{}（当前 {:.2} 赫兹）",
                    self.message_zh(),
                    sample_rate_hz
                )
            }
            Self::InvalidCutoffFrequency {
                cutoff_hz,
                nyquist_hz,
            } => {
                write!(
                    formatter,
                    "{}（截止 {:.2} 赫兹，奈奎斯特 {:.2} 赫兹）",
                    self.message_zh(),
                    cutoff_hz,
                    nyquist_hz
                )
            }
            Self::InvalidFusionWeight { alpha } => {
                write!(formatter, "{}（当前 {:.4}）", self.message_zh(), alpha)
            }
            Self::InvalidDriftRate { drift_deg_per_sec } => {
                write!(
                    formatter,
                    "{}（当前 {:.2} 度每秒）",
                    self.message_zh(),
                    drift_deg_per_sec
                )
            }
            Self::InvalidDeadzone { deadzone_deg } => {
                write!(
                    formatter,
                    "{}（当前 {:.2} 度）",
                    self.message_zh(),
                    deadzone_deg
                )
            }
            Self::InvalidConfidence { confidence } => {
                write!(formatter, "{}（当前 {:.4}）", self.message_zh(), confidence)
            }
            Self::InvalidLatencyBudget { latency_ms } => {
                write!(
                    formatter,
                    "{}（当前 {:.2} 毫秒）",
                    self.message_zh(),
                    latency_ms
                )
            }
            Self::InvalidLimitRange { axis } => {
                write!(formatter, "{}：轴向「{}」", self.message_zh(), axis)
            }
            Self::InvalidInterpolationFactor { factor } => {
                write!(formatter, "{}（当前 {:.4}）", self.message_zh(), factor)
            }
            Self::EmptyTelemetryBatch => write!(formatter, "{}", self.message_zh()),
        }
    }
}

impl std::error::Error for HeadTrackingSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, HeadTrackingSpecError> {
        Ok(Self {
            x: require_finite(x, "横轴坐标")?,
            y: require_finite(y, "纵轴坐标")?,
            z: require_finite(z, "竖轴坐标")?,
        })
    }

    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn norm(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn dot(self, rhs: Self) -> f64 {
        sanitize_zero(self.x * rhs.x + self.y * rhs.y + self.z * rhs.z)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesDeg {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
}

impl EulerAnglesDeg {
    pub fn zero() -> Self {
        Self {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
        }
    }

    pub fn new(yaw_deg: f64, pitch_deg: f64, roll_deg: f64) -> Result<Self, HeadTrackingSpecError> {
        let yaw = require_finite(yaw_deg, "偏航角")?;
        let pitch = require_finite(pitch_deg, "俯仰角")?;
        let roll = require_finite(roll_deg, "滚转角")?;
        Ok(Self {
            yaw_deg: wrap_degrees_signed(yaw),
            pitch_deg: pitch.clamp(-90.0, 90.0),
            roll_deg: wrap_degrees_signed(roll),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitQuaternion {
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl UnitQuaternion {
    pub fn identity() -> Self {
        Self {
            w: 1.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn from_raw(w: f64, x: f64, y: f64, z: f64) -> Result<Self, HeadTrackingSpecError> {
        let w = require_finite(w, "四元数实部")?;
        let x = require_finite(x, "四元数横轴虚部")?;
        let y = require_finite(y, "四元数纵轴虚部")?;
        let z = require_finite(z, "四元数竖轴虚部")?;
        let norm = (w * w + x * x + y * y + z * z).sqrt();
        if norm < MIN_QUATERNION_NORM || !norm.is_finite() {
            return Err(HeadTrackingSpecError::ZeroNormQuaternion);
        }
        let inv = 1.0 / norm;
        Ok(Self {
            w: sanitize_zero(w * inv),
            x: sanitize_zero(x * inv),
            y: sanitize_zero(y * inv),
            z: sanitize_zero(z * inv),
        }
        .canonical_hemisphere())
    }

    pub fn canonical_hemisphere(self) -> Self {
        let negate = self.w < 0.0
            || (self.w == 0.0 && self.x < 0.0)
            || (self.w == 0.0 && self.x == 0.0 && self.y < 0.0)
            || (self.w == 0.0 && self.x == 0.0 && self.y == 0.0 && self.z < 0.0);
        if negate {
            Self {
                w: sanitize_zero(-self.w),
                x: sanitize_zero(-self.x),
                y: sanitize_zero(-self.y),
                z: sanitize_zero(-self.z),
            }
        } else {
            self
        }
    }

    pub fn conjugate(self) -> Self {
        Self {
            w: sanitize_zero(self.w),
            x: sanitize_zero(-self.x),
            y: sanitize_zero(-self.y),
            z: sanitize_zero(-self.z),
        }
        .canonical_hemisphere()
    }

    pub fn dot(self, rhs: Self) -> f64 {
        sanitize_zero(self.w * rhs.w + self.x * rhs.x + self.y * rhs.y + self.z * rhs.z)
    }

    pub fn multiply(self, rhs: Self) -> Self {
        let w = self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z;
        let x = self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y;
        let y = self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x;
        let z = self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w;
        match Self::from_raw(w, x, y, z) {
            Ok(normalized) => normalized,
            Err(_) => Self::identity(),
        }
    }

    pub fn angular_distance_deg(self, other: Self) -> f64 {
        let cos_half = self.dot(other).abs().clamp(0.0, 1.0);
        let radians = 2.0 * cos_half.acos();
        sanitize_zero(rad_to_deg(radians))
    }

    pub fn slerp(self, target: Self, factor: f64) -> Result<Self, HeadTrackingSpecError> {
        let factor = require_finite(factor, "插值系数")?;
        if !(0.0..=1.0).contains(&factor) {
            return Err(HeadTrackingSpecError::InvalidInterpolationFactor { factor });
        }
        let mut dot = self.dot(target);
        let mut aligned = target;
        if dot < 0.0 {
            dot = -dot;
            aligned = Self {
                w: -target.w,
                x: -target.x,
                y: -target.y,
                z: -target.z,
            };
        }
        if dot > SLERP_LINEAR_THRESHOLD {
            let w = self.w + factor * (aligned.w - self.w);
            let x = self.x + factor * (aligned.x - self.x);
            let y = self.y + factor * (aligned.y - self.y);
            let z = self.z + factor * (aligned.z - self.z);
            return Self::from_raw(w, x, y, z);
        }
        let theta_0 = dot.clamp(-1.0, 1.0).acos();
        let sin_theta_0 = theta_0.sin();
        let theta = theta_0 * factor;
        let sin_theta = theta.sin();
        let s0 = (theta_0 - theta).sin() / sin_theta_0;
        let s1 = sin_theta / sin_theta_0;
        Self::from_raw(
            s0 * self.w + s1 * aligned.w,
            s0 * self.x + s1 * aligned.x,
            s0 * self.y + s1 * aligned.y,
            s0 * self.z + s1 * aligned.z,
        )
    }

    pub fn from_euler_zxy_deg(euler: EulerAnglesDeg) -> Result<Self, HeadTrackingSpecError> {
        let validated = EulerAnglesDeg::new(euler.yaw_deg, euler.pitch_deg, euler.roll_deg)?;
        let half_yaw = 0.5 * deg_to_rad(validated.yaw_deg);
        let half_pitch = 0.5 * deg_to_rad(validated.pitch_deg);
        let half_roll = 0.5 * deg_to_rad(validated.roll_deg);

        let q_yaw = Self {
            w: half_yaw.cos(),
            x: 0.0,
            y: 0.0,
            z: half_yaw.sin(),
        };
        let q_pitch = Self {
            w: half_pitch.cos(),
            x: half_pitch.sin(),
            y: 0.0,
            z: 0.0,
        };
        let q_roll = Self {
            w: half_roll.cos(),
            x: 0.0,
            y: half_roll.sin(),
            z: 0.0,
        };
        Ok(q_yaw.multiply(q_pitch).multiply(q_roll))
    }

    pub fn to_euler_zxy_deg(self) -> EulerAnglesDeg {
        let r00 = 1.0 - 2.0 * (self.y * self.y + self.z * self.z);
        let r01 = 2.0 * (self.x * self.y - self.w * self.z);
        let r10 = 2.0 * (self.x * self.y + self.w * self.z);
        let r11 = 1.0 - 2.0 * (self.x * self.x + self.z * self.z);
        let r20 = 2.0 * (self.x * self.z - self.w * self.y);
        let r21 = (2.0 * (self.y * self.z + self.w * self.x)).clamp(-1.0, 1.0);
        let r22 = 1.0 - 2.0 * (self.x * self.x + self.y * self.y);

        let pitch_rad = r21.asin();
        let cos_pitch = pitch_rad.cos();
        let (yaw_rad, roll_rad) = if cos_pitch.abs() < GIMBAL_LOCK_COS_EPSILON {
            (r10.atan2(r00), 0.0)
        } else {
            ((-r01).atan2(r11), (-r20).atan2(r22))
        };

        EulerAnglesDeg {
            yaw_deg: wrap_degrees_signed(rad_to_deg(yaw_rad)),
            pitch_deg: sanitize_zero(rad_to_deg(pitch_rad).clamp(-90.0, 90.0)),
            roll_deg: wrap_degrees_signed(rad_to_deg(roll_rad)),
        }
    }

    pub fn from_angular_velocity_step(gyro_rad_per_sec: Vec3, dt_sec: f64) -> Self {
        let speed = gyro_rad_per_sec.norm();
        let angle = speed * dt_sec;
        if angle < MIN_QUATERNION_NORM || !angle.is_finite() {
            return Self::identity();
        }
        let half = 0.5 * angle;
        let scale = half.sin() / speed;
        match Self::from_raw(
            half.cos(),
            gyro_rad_per_sec.x * scale,
            gyro_rad_per_sec.y * scale,
            gyro_rad_per_sec.z * scale,
        ) {
            Ok(delta) => delta,
            Err(_) => Self::identity(),
        }
    }

    pub fn rotate_vector(self, vector: Vec3) -> Vec3 {
        let qv = Vec3 {
            x: self.x,
            y: self.y,
            z: self.z,
        };
        let tx = 2.0 * (qv.y * vector.z - qv.z * vector.y);
        let ty = 2.0 * (qv.z * vector.x - qv.x * vector.z);
        let tz = 2.0 * (qv.x * vector.y - qv.y * vector.x);
        Vec3 {
            x: sanitize_zero(vector.x + self.w * tx + (qv.y * tz - qv.z * ty)),
            y: sanitize_zero(vector.y + self.w * ty + (qv.z * tx - qv.x * tz)),
            z: sanitize_zero(vector.z + self.w * tz + (qv.x * ty - qv.y * tx)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackingMode {
    Off,
    WorldLocked,
    YawOnlyHorizontal,
    AutoRecentering,
}

impl TrackingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭追踪（头锁双耳）",
            Self::WorldLocked => "世界声场反向锁定",
            Self::YawOnlyHorizontal => "水平偏航单轴稳定",
            Self::AutoRecentering => "慢速漂移自动回中",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImuFilterConfig {
    pub sample_rate_hz: f64,
    pub lowpass_cutoff_hz: f64,
    pub gyro_complementary_alpha: f64,
    pub deadzone_deg: f64,
    pub yaw_recenter_rate_deg_per_sec: f64,
    pub max_pitch_deg: f64,
    pub max_roll_deg: f64,
    pub min_confidence_threshold: f64,
    pub max_latency_budget_ms: f64,
    pub mode: TrackingMode,
}

impl ImuFilterConfig {
    pub fn default_studio_config() -> Self {
        Self {
            sample_rate_hz: 100.0,
            lowpass_cutoff_hz: 14.0,
            gyro_complementary_alpha: 0.85,
            deadzone_deg: 0.3,
            yaw_recenter_rate_deg_per_sec: 3.0,
            max_pitch_deg: 85.0,
            max_roll_deg: 60.0,
            min_confidence_threshold: 0.4,
            max_latency_budget_ms: 20.0,
            mode: TrackingMode::WorldLocked,
        }
    }

    pub fn validate(&self) -> Result<(), HeadTrackingSpecError> {
        let sample_rate_hz = require_finite(self.sample_rate_hz, "采样率")?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(HeadTrackingSpecError::InvalidSampleRate { sample_rate_hz });
        }
        let cutoff_hz = require_finite(self.lowpass_cutoff_hz, "截止频率")?;
        let nyquist_hz = 0.5 * sample_rate_hz;
        if cutoff_hz <= 0.0 || cutoff_hz >= nyquist_hz {
            return Err(HeadTrackingSpecError::InvalidCutoffFrequency {
                cutoff_hz,
                nyquist_hz,
            });
        }
        let alpha = require_finite(self.gyro_complementary_alpha, "互补滤波权重")?;
        if !(0.0..=1.0).contains(&alpha) {
            return Err(HeadTrackingSpecError::InvalidFusionWeight { alpha });
        }
        let deadzone_deg = require_finite(self.deadzone_deg, "微动死区")?;
        if !(0.0..=15.0).contains(&deadzone_deg) {
            return Err(HeadTrackingSpecError::InvalidDeadzone { deadzone_deg });
        }
        let drift_deg_per_sec = require_finite(self.yaw_recenter_rate_deg_per_sec, "回中速率")?;
        if !(0.0..=90.0).contains(&drift_deg_per_sec) {
            return Err(HeadTrackingSpecError::InvalidDriftRate { drift_deg_per_sec });
        }
        let max_pitch_deg = require_finite(self.max_pitch_deg, "俯仰限幅")?;
        if !(5.0..=89.5).contains(&max_pitch_deg) {
            return Err(HeadTrackingSpecError::InvalidLimitRange { axis: "俯仰角" });
        }
        let max_roll_deg = require_finite(self.max_roll_deg, "滚转限幅")?;
        if !(5.0..=90.0).contains(&max_roll_deg) {
            return Err(HeadTrackingSpecError::InvalidLimitRange { axis: "滚转角" });
        }
        let confidence = require_finite(self.min_confidence_threshold, "置信度门限")?;
        if !(0.0..=1.0).contains(&confidence) {
            return Err(HeadTrackingSpecError::InvalidConfidence { confidence });
        }
        let latency_ms = require_finite(self.max_latency_budget_ms, "延迟预算")?;
        if latency_ms <= 0.0 || latency_ms > MAX_LATENCY_BUDGET_LIMIT_MS {
            return Err(HeadTrackingSpecError::InvalidLatencyBudget { latency_ms });
        }
        Ok(())
    }

    pub fn smoothing_alpha(&self) -> f64 {
        let exponent = -2.0 * PI * self.lowpass_cutoff_hz / self.sample_rate_hz;
        (1.0 - exponent.exp()).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImuRawSample {
    pub timestamp_ms: u64,
    pub orientation: UnitQuaternion,
    pub gyro_rad_per_sec: Vec3,
    pub confidence: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StabilizedSoundfieldFrame {
    pub timestamp_ms: u64,
    pub filtered_head_pose: UnitQuaternion,
    pub inverse_binaural_rotation: UnitQuaternion,
    pub head_euler_deg: EulerAnglesDeg,
    pub binaural_counter_euler_deg: EulerAnglesDeg,
    pub angular_velocity_deg_per_sec: f64,
    pub deadzone_clamped: bool,
    pub low_confidence_hold: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadTrackingFilterState {
    config: ImuFilterConfig,
    neutral_reference: UnitQuaternion,
    filtered_pose: UnitQuaternion,
    yaw_drift_offset_deg: f64,
    last_timestamp_ms: Option<u64>,
    processed_frames: u64,
    low_confidence_frames: u64,
    deadzone_hits: u64,
}

impl HeadTrackingFilterState {
    pub fn new(config: ImuFilterConfig) -> Result<Self, HeadTrackingSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            neutral_reference: UnitQuaternion::identity(),
            filtered_pose: UnitQuaternion::identity(),
            yaw_drift_offset_deg: 0.0,
            last_timestamp_ms: None,
            processed_frames: 0,
            low_confidence_frames: 0,
            deadzone_hits: 0,
        })
    }

    pub fn config(&self) -> ImuFilterConfig {
        self.config
    }

    pub fn calibrate_neutral(&mut self, current_raw_orientation: UnitQuaternion) {
        self.neutral_reference = current_raw_orientation.canonical_hemisphere();
        self.filtered_pose = UnitQuaternion::identity();
        self.yaw_drift_offset_deg = 0.0;
    }

    pub fn reset(&mut self) {
        self.neutral_reference = UnitQuaternion::identity();
        self.filtered_pose = UnitQuaternion::identity();
        self.yaw_drift_offset_deg = 0.0;
        self.last_timestamp_ms = None;
        self.processed_frames = 0;
        self.low_confidence_frames = 0;
        self.deadzone_hits = 0;
    }

    pub fn processed_frames(&self) -> u64 {
        self.processed_frames
    }

    pub fn low_confidence_frames(&self) -> u64 {
        self.low_confidence_frames
    }

    pub fn deadzone_hits(&self) -> u64 {
        self.deadzone_hits
    }

    pub fn update(
        &mut self,
        sample: ImuRawSample,
    ) -> Result<StabilizedSoundfieldFrame, HeadTrackingSpecError> {
        let confidence = require_finite(sample.confidence, "传感器置信度")?;
        if !(0.0..=1.0).contains(&confidence) {
            return Err(HeadTrackingSpecError::InvalidConfidence { confidence });
        }
        let gyro = Vec3::new(
            sample.gyro_rad_per_sec.x,
            sample.gyro_rad_per_sec.y,
            sample.gyro_rad_per_sec.z,
        )?;
        let raw_orientation = UnitQuaternion::from_raw(
            sample.orientation.w,
            sample.orientation.x,
            sample.orientation.y,
            sample.orientation.z,
        )?;

        let default_dt = 1.0 / self.config.sample_rate_hz;
        let dt_sec = match self.last_timestamp_ms {
            Some(prev_ms) if sample.timestamp_ms > prev_ms => {
                let delta_sec = (sample.timestamp_ms - prev_ms) as f64 / 1000.0;
                delta_sec.clamp(1e-4, 0.5)
            }
            _ => default_dt,
        };
        self.last_timestamp_ms = Some(sample.timestamp_ms);
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.mode == TrackingMode::Off {
            self.filtered_pose = UnitQuaternion::identity();
            return Ok(StabilizedSoundfieldFrame {
                timestamp_ms: sample.timestamp_ms,
                filtered_head_pose: UnitQuaternion::identity(),
                inverse_binaural_rotation: UnitQuaternion::identity(),
                head_euler_deg: EulerAnglesDeg::zero(),
                binaural_counter_euler_deg: EulerAnglesDeg::zero(),
                angular_velocity_deg_per_sec: 0.0,
                deadzone_clamped: false,
                low_confidence_hold: false,
            });
        }

        if confidence < self.config.min_confidence_threshold {
            self.low_confidence_frames = self.low_confidence_frames.saturating_add(1);
            let inverse = self.filtered_pose.conjugate();
            return Ok(StabilizedSoundfieldFrame {
                timestamp_ms: sample.timestamp_ms,
                filtered_head_pose: self.filtered_pose,
                inverse_binaural_rotation: inverse,
                head_euler_deg: self.filtered_pose.to_euler_zxy_deg(),
                binaural_counter_euler_deg: inverse.to_euler_zxy_deg(),
                angular_velocity_deg_per_sec: 0.0,
                deadzone_clamped: false,
                low_confidence_hold: true,
            });
        }

        let relative_measured = self.neutral_reference.conjugate().multiply(raw_orientation);
        let gyro_step = UnitQuaternion::from_angular_velocity_step(gyro, dt_sec);
        let predicted = self.filtered_pose.multiply(gyro_step);
        let fused = predicted.slerp(
            relative_measured,
            1.0 - self.config.gyro_complementary_alpha,
        )?;
        let smooth_alpha = self.config.smoothing_alpha();
        let smoothed = self.filtered_pose.slerp(fused, smooth_alpha)?;

        let delta_deg = self.filtered_pose.angular_distance_deg(smoothed);
        let mut deadzone_clamped = false;
        let candidate = if self.processed_frames > 1 && delta_deg < self.config.deadzone_deg {
            self.deadzone_hits = self.deadzone_hits.saturating_add(1);
            deadzone_clamped = true;
            self.filtered_pose
        } else {
            smoothed
        };

        let mut euler = candidate.to_euler_zxy_deg();
        euler.pitch_deg = euler
            .pitch_deg
            .clamp(-self.config.max_pitch_deg, self.config.max_pitch_deg);
        euler.roll_deg = euler
            .roll_deg
            .clamp(-self.config.max_roll_deg, self.config.max_roll_deg);

        match self.config.mode {
            TrackingMode::Off => {}
            TrackingMode::WorldLocked => {}
            TrackingMode::YawOnlyHorizontal => {
                euler.pitch_deg = 0.0;
                euler.roll_deg = 0.0;
            }
            TrackingMode::AutoRecentering => {
                let yaw_error = wrap_degrees_signed(euler.yaw_deg - self.yaw_drift_offset_deg);
                let max_step = self.config.yaw_recenter_rate_deg_per_sec * dt_sec;
                let step = yaw_error.clamp(-max_step, max_step);
                self.yaw_drift_offset_deg = wrap_degrees_signed(self.yaw_drift_offset_deg + step);
                euler.yaw_deg = wrap_degrees_signed(euler.yaw_deg - self.yaw_drift_offset_deg);
            }
        }

        let shaped_pose = UnitQuaternion::from_euler_zxy_deg(euler)?;
        let actual_delta_deg = self.filtered_pose.angular_distance_deg(shaped_pose);
        self.filtered_pose = shaped_pose;
        let inverse = shaped_pose.conjugate();

        Ok(StabilizedSoundfieldFrame {
            timestamp_ms: sample.timestamp_ms,
            filtered_head_pose: shaped_pose,
            inverse_binaural_rotation: inverse,
            head_euler_deg: shaped_pose.to_euler_zxy_deg(),
            binaural_counter_euler_deg: inverse.to_euler_zxy_deg(),
            angular_velocity_deg_per_sec: sanitize_zero(actual_delta_deg / dt_sec),
            deadzone_clamped,
            low_confidence_hold: false,
        })
    }
}

pub fn stabilize_source_position(frame: &StabilizedSoundfieldFrame, world_source: Vec3) -> Vec3 {
    frame.inverse_binaural_rotation.rotate_vector(world_source)
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackingSessionAudit {
    pub mode: TrackingMode,
    pub total_frames: usize,
    pub low_confidence_holds: usize,
    pub deadzone_clamps: usize,
    pub peak_yaw_abs_deg: f64,
    pub peak_pitch_abs_deg: f64,
    pub peak_roll_abs_deg: f64,
    pub peak_angular_velocity_deg_per_sec: f64,
    pub estimated_pipeline_latency_ms: f64,
    pub latency_budget_passed: bool,
    pub trajectory_fingerprint: u64,
    pub metrics: BTreeMap<String, f64>,
    pub diagnostic_flags: BTreeSet<String>,
}

impl TrackingSessionAudit {
    pub fn summary_zh(&self) -> String {
        let budget_text = if self.latency_budget_passed {
            "延迟预算合规"
        } else {
            "延迟预算超限"
        };
        format!(
            "模式：{}｜总帧数：{}｜低置信度保持：{}｜微动死区抑制：{}｜峰值偏航 {:.2} 度｜峰值俯仰 {:.2} 度｜峰值滚转 {:.2} 度｜估算延迟 {:.2} 毫秒（{}）",
            self.mode.label_zh(),
            self.total_frames,
            self.low_confidence_holds,
            self.deadzone_clamps,
            self.peak_yaw_abs_deg,
            self.peak_pitch_abs_deg,
            self.peak_roll_abs_deg,
            self.estimated_pipeline_latency_ms,
            budget_text
        )
    }
}

pub fn evaluate_tracking_session(
    config: ImuFilterConfig,
    samples: &[ImuRawSample],
    neutral_override: Option<UnitQuaternion>,
) -> Result<TrackingSessionAudit, HeadTrackingSpecError> {
    if samples.is_empty() {
        return Err(HeadTrackingSpecError::EmptyTelemetryBatch);
    }
    let mut state = HeadTrackingFilterState::new(config)?;
    if let Some(neutral) = neutral_override {
        state.calibrate_neutral(neutral);
    }

    let mut low_confidence_holds = 0usize;
    let mut deadzone_clamps = 0usize;
    let mut peak_yaw_abs_deg = 0.0f64;
    let mut peak_pitch_abs_deg = 0.0f64;
    let mut peak_roll_abs_deg = 0.0f64;
    let mut peak_angular_velocity_deg_per_sec = 0.0f64;
    let mut hash = FNV1A_OFFSET_BASIS;

    for sample in samples {
        let frame = state.update(*sample)?;
        if frame.low_confidence_hold {
            low_confidence_holds += 1;
        }
        if frame.deadzone_clamped {
            deadzone_clamps += 1;
        }
        peak_yaw_abs_deg = peak_yaw_abs_deg.max(frame.head_euler_deg.yaw_deg.abs());
        peak_pitch_abs_deg = peak_pitch_abs_deg.max(frame.head_euler_deg.pitch_deg.abs());
        peak_roll_abs_deg = peak_roll_abs_deg.max(frame.head_euler_deg.roll_deg.abs());
        peak_angular_velocity_deg_per_sec =
            peak_angular_velocity_deg_per_sec.max(frame.angular_velocity_deg_per_sec);

        hash = fnv1a_update_u64(hash, frame.timestamp_ms);
        hash = fnv1a_update_f64(hash, frame.inverse_binaural_rotation.w);
        hash = fnv1a_update_f64(hash, frame.inverse_binaural_rotation.x);
        hash = fnv1a_update_f64(hash, frame.inverse_binaural_rotation.y);
        hash = fnv1a_update_f64(hash, frame.inverse_binaural_rotation.z);
    }

    let sample_period_ms = 1000.0 / config.sample_rate_hz;
    let filter_group_delay_ms = 1000.0 / (2.0 * PI * config.lowpass_cutoff_hz);
    let estimated_pipeline_latency_ms = sanitize_zero(sample_period_ms + filter_group_delay_ms);
    let latency_budget_passed = estimated_pipeline_latency_ms <= config.max_latency_budget_ms;

    let mut metrics = BTreeMap::new();
    metrics.insert("总处理帧数".to_string(), samples.len() as f64);
    metrics.insert("峰值偏航角_度".to_string(), peak_yaw_abs_deg);
    metrics.insert("峰值俯仰角_度".to_string(), peak_pitch_abs_deg);
    metrics.insert("峰值滚转角_度".to_string(), peak_roll_abs_deg);
    metrics.insert(
        "峰值角速度_度每秒".to_string(),
        peak_angular_velocity_deg_per_sec,
    );
    metrics.insert(
        "估算管线延迟_毫秒".to_string(),
        estimated_pipeline_latency_ms,
    );

    let mut diagnostic_flags = BTreeSet::new();
    if latency_budget_passed {
        diagnostic_flags.insert("延迟预算通过".to_string());
    } else {
        diagnostic_flags.insert("延迟预算超限".to_string());
    }
    if low_confidence_holds > 0 {
        diagnostic_flags.insert("存在低置信度姿态保持".to_string());
    }
    if deadzone_clamps > 0 {
        diagnostic_flags.insert("已触发微动死区抑制".to_string());
    }

    Ok(TrackingSessionAudit {
        mode: config.mode,
        total_frames: samples.len(),
        low_confidence_holds,
        deadzone_clamps,
        peak_yaw_abs_deg,
        peak_pitch_abs_deg,
        peak_roll_abs_deg,
        peak_angular_velocity_deg_per_sec,
        estimated_pipeline_latency_ms,
        latency_budget_passed,
        trajectory_fingerprint: hash,
        metrics,
        diagnostic_flags,
    })
}

#[cfg(test)]
mod tests;
