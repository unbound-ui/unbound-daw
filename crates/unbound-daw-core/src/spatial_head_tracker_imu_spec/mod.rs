use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const QUAT_NORM_MIN_EPS: f64 = 1.0e-9;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 100.0;
const MIN_SAMPLE_RATE_HZ: f64 = 10.0;
const MAX_SAMPLE_RATE_HZ: f64 = 2000.0;
const MIN_CALIBRATION_SAMPLES: usize = 8;
const MAX_CALIBRATION_SAMPLES: usize = 4096;
const DEFAULT_STILL_GYRO_THRESHOLD_RAD_S: f64 = 0.035;
const DEFAULT_STILL_ACCEL_TOLERANCE_M_S2: f64 = 0.65;
const GRAVITY_M_S2: f64 = 9.806_65;
const DEFAULT_MAHONY_KP: f64 = 1.2;
const DEFAULT_MAHONY_KI: f64 = 0.05;
const DEFAULT_MAX_INTEGRAL_BIAS_RAD_S: f64 = 0.15;
const DEFAULT_MAX_YAW_DRIFT_DEG_PER_MIN: f64 = 2.0;
const DEFAULT_SMOOTHING_ALPHA: f64 = 0.25;
const DEFAULT_OUTLIER_JUMP_DEG: f64 = 45.0;
const DEFAULT_SOFT_RECENTER_RATE_RAD_S: f64 = 0.08;
const DEFAULT_BIAS_ADAPT_RATE: f64 = 0.002;
const MAX_BATCH_SAMPLES: usize = 65_536;
const MAX_TIMESTAMP_STEP_SEC: f64 = 1.0;
const MAG_NORM_MIN_UT: f64 = 1.0e-3;
const SLERP_DOT_THRESHOLD: f64 = 0.999_5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadTrackerError {
    NonFiniteInput { field: &'static str },
    ZeroNormVector { field: &'static str },
    ZeroNormQuaternion,
    InvalidSampleRate { hz: u32 },
    InvalidParameter { field: &'static str },
    InsufficientCalibrationSamples { count: usize, min_required: usize },
    TooManyCalibrationSamples { count: usize, max_allowed: usize },
    NonMonotonicTimestamp,
    TimestampStepExceeded,
    MotionDuringCalibration,
    BatchLimitExceeded { count: usize, max_allowed: usize },
    NotCalibrated,
    DriftLimitExceeded,
}

impl HeadTrackerError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteInput { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::ZeroNormVector { .. } => "向量模长为零，无法完成归一化",
            Self::ZeroNormQuaternion => "四元数模长为零，无法构建有效姿态",
            Self::InvalidSampleRate { .. } => "采样率超出允许范围（10 Hz 至 2000 Hz）",
            Self::InvalidParameter { .. } => "头部追踪配置参数超出有效范围",
            Self::InsufficientCalibrationSamples { .. } => "零点校准样本数量不足",
            Self::TooManyCalibrationSamples { .. } => "零点校准样本数量超出上限",
            Self::NonMonotonicTimestamp => "传感器采样时间戳未严格单调递增",
            Self::TimestampStepExceeded => "相邻传感器采样时间间隔超出允许上限",
            Self::MotionDuringCalibration => "零点校准期间检测到头部晃动，请保持静止后重试",
            Self::BatchLimitExceeded { .. } => "批处理传感器样本数量超出上限",
            Self::NotCalibrated => "尚未完成零点校准，请先执行静止校准",
            Self::DriftLimitExceeded => "偏航角漂移速率超过双耳监听允许门限",
        }
    }
}

impl fmt::Display for HeadTrackerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for HeadTrackerError {}

fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn ensure_finite(value: f64, field: &'static str) -> Result<f64, HeadTrackerError> {
    if value.is_finite() {
        Ok(sanitize_zero(value))
    } else {
        Err(HeadTrackerError::NonFiniteInput { field })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self {
            x: sanitize_zero(x),
            y: sanitize_zero(y),
            z: sanitize_zero(z),
        }
    }

    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn validate_finite(self, field: &'static str) -> Result<Self, HeadTrackerError> {
        Ok(Self {
            x: ensure_finite(self.x, field)?,
            y: ensure_finite(self.y, field)?,
            z: ensure_finite(self.z, field)?,
        })
    }

    pub fn dot(self, rhs: Self) -> f64 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    pub fn cross(self, rhs: Self) -> Self {
        Self::new(
            self.y * rhs.z - self.z * rhs.y,
            self.z * rhs.x - self.x * rhs.z,
            self.x * rhs.y - self.y * rhs.x,
        )
    }

    pub fn norm_sq(self) -> f64 {
        self.dot(self)
    }

    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn scale(self, factor: f64) -> Self {
        Self::new(self.x * factor, self.y * factor, self.z * factor)
    }

    pub fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }

    pub fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }

    pub fn normalize_checked(self, field: &'static str) -> Result<Self, HeadTrackerError> {
        let valid = self.validate_finite(field)?;
        let n = valid.norm();
        if !n.is_finite() || n <= QUAT_NORM_MIN_EPS {
            return Err(HeadTrackerError::ZeroNormVector { field });
        }
        Ok(valid.scale(1.0 / n))
    }

    pub fn clamp_norm(self, max_norm: f64) -> Self {
        let n = self.norm();
        if n > max_norm && n > QUAT_NORM_MIN_EPS {
            self.scale(max_norm / n)
        } else {
            self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EulerAnglesRad {
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
}

impl EulerAnglesRad {
    pub fn to_degrees(self) -> EulerAnglesDeg {
        EulerAnglesDeg {
            yaw: sanitize_zero(self.yaw.to_degrees()),
            pitch: sanitize_zero(self.pitch.to_degrees()),
            roll: sanitize_zero(self.roll.to_degrees()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EulerAnglesDeg {
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitQuat {
    w: f64,
    x: f64,
    y: f64,
    z: f64,
}

impl UnitQuat {
    pub fn identity() -> Self {
        Self {
            w: 1.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn from_raw(w: f64, x: f64, y: f64, z: f64) -> Result<Self, HeadTrackerError> {
        let wf = ensure_finite(w, "quaternion.w")?;
        let xf = ensure_finite(x, "quaternion.x")?;
        let yf = ensure_finite(y, "quaternion.y")?;
        let zf = ensure_finite(z, "quaternion.z")?;
        let norm_sq = wf * wf + xf * xf + yf * yf + zf * zf;
        if !norm_sq.is_finite() || norm_sq <= QUAT_NORM_MIN_EPS * QUAT_NORM_MIN_EPS {
            return Err(HeadTrackerError::ZeroNormQuaternion);
        }
        let inv = 1.0 / norm_sq.sqrt();
        let sign = if wf < 0.0 { -1.0 } else { 1.0 };
        Ok(Self {
            w: sanitize_zero(wf * inv * sign),
            x: sanitize_zero(xf * inv * sign),
            y: sanitize_zero(yf * inv * sign),
            z: sanitize_zero(zf * inv * sign),
        })
    }

    pub fn from_axis_angle(axis: Vec3, angle_rad: f64) -> Result<Self, HeadTrackerError> {
        let unit = axis.normalize_checked("axis")?;
        let angle = ensure_finite(angle_rad, "angle_rad")?;
        let half = 0.5 * angle;
        let (s, c) = half.sin_cos();
        Self::from_raw(c, unit.x * s, unit.y * s, unit.z * s)
    }

    pub fn from_euler_zyx(yaw: f64, pitch: f64, roll: f64) -> Result<Self, HeadTrackerError> {
        let y = ensure_finite(yaw, "yaw")?;
        let p = ensure_finite(pitch, "pitch")?;
        let r = ensure_finite(roll, "roll")?;
        let (sy, cy) = (0.5 * y).sin_cos();
        let (sp, cp) = (0.5 * p).sin_cos();
        let (sr, cr) = (0.5 * r).sin_cos();
        let w = cr * cp * cy + sr * sp * sy;
        let x = sr * cp * cy - cr * sp * sy;
        let yq = cr * sp * cy + sr * cp * sy;
        let z = cr * cp * sy - sr * sp * cy;
        Self::from_raw(w, x, yq, z)
    }

    pub fn from_gravity(accel: Vec3) -> Result<Self, HeadTrackerError> {
        let g = accel.normalize_checked("accel_m_s2")?;
        let pitch = (-g.x).clamp(-1.0, 1.0).asin();
        let roll = g.y.atan2(g.z);
        Self::from_euler_zyx(0.0, pitch, roll)
    }

    pub fn w(self) -> f64 {
        self.w
    }

    pub fn x(self) -> f64 {
        self.x
    }

    pub fn y(self) -> f64 {
        self.y
    }

    pub fn z(self) -> f64 {
        self.z
    }

    pub fn dot(self, rhs: Self) -> f64 {
        self.w * rhs.w + self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    pub fn conjugate(self) -> Self {
        Self {
            w: sanitize_zero(self.w),
            x: sanitize_zero(-self.x),
            y: sanitize_zero(-self.y),
            z: sanitize_zero(-self.z),
        }
    }

    pub fn mul(self, rhs: Self) -> Self {
        let w = self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z;
        let x = self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y;
        let y = self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x;
        let z = self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w;
        Self::from_raw(w, x, y, z).unwrap_or_else(|_| Self::identity())
    }

    pub fn rotate_vec(self, v: Vec3) -> Vec3 {
        let qv = Vec3::new(self.x, self.y, self.z);
        let t = qv.cross(v).scale(2.0);
        v.add(t.scale(self.w)).add(qv.cross(t))
    }

    pub fn angular_distance_rad(self, rhs: Self) -> f64 {
        let d = self.dot(rhs).abs().clamp(0.0, 1.0);
        sanitize_zero(2.0 * d.acos())
    }

    pub fn angular_distance_deg(self, rhs: Self) -> f64 {
        sanitize_zero(self.angular_distance_rad(rhs).to_degrees())
    }

    pub fn slerp(self, target: Self, alpha: f64) -> Self {
        let t = alpha.clamp(0.0, 1.0);
        if t == 0.0 {
            return self;
        }
        if t == 1.0 {
            return target;
        }
        let mut d = self.dot(target);
        let (tw, tx, ty, tz) = if d < 0.0 {
            d = -d;
            (-target.w, -target.x, -target.y, -target.z)
        } else {
            (target.w, target.x, target.y, target.z)
        };
        if d > SLERP_DOT_THRESHOLD {
            let w = self.w + t * (tw - self.w);
            let x = self.x + t * (tx - self.x);
            let y = self.y + t * (ty - self.y);
            let z = self.z + t * (tz - self.z);
            return Self::from_raw(w, x, y, z).unwrap_or(self);
        }
        let theta_0 = d.clamp(-1.0, 1.0).acos();
        let sin_theta_0 = theta_0.sin();
        if sin_theta_0.abs() <= QUAT_NORM_MIN_EPS {
            return self;
        }
        let theta = theta_0 * t;
        let s0 = (theta_0 - theta).sin() / sin_theta_0;
        let s1 = theta.sin() / sin_theta_0;
        Self::from_raw(
            self.w * s0 + tw * s1,
            self.x * s0 + tx * s1,
            self.y * s0 + ty * s1,
            self.z * s0 + tz * s1,
        )
        .unwrap_or(self)
    }

    pub fn to_euler_zyx(self) -> EulerAnglesRad {
        let sinr_cosp = 2.0 * (self.w * self.x + self.y * self.z);
        let cosr_cosp = 1.0 - 2.0 * (self.x * self.x + self.y * self.y);
        let roll = sinr_cosp.atan2(cosr_cosp);

        let sinp = (2.0 * (self.w * self.y - self.z * self.x)).clamp(-1.0, 1.0);
        let pitch = if sinp.abs() >= 1.0 {
            (0.5 * PI).copysign(sinp)
        } else {
            sinp.asin()
        };

        let siny_cosp = 2.0 * (self.w * self.z + self.x * self.y);
        let cosy_cosp = 1.0 - 2.0 * (self.y * self.y + self.z * self.z);
        let yaw = siny_cosp.atan2(cosy_cosp);

        EulerAnglesRad {
            yaw: sanitize_zero(yaw),
            pitch: sanitize_zero(pitch),
            roll: sanitize_zero(roll),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImuSample {
    pub timestamp_sec: f64,
    pub gyro_rad_s: Vec3,
    pub accel_m_s2: Vec3,
    pub mag_ut: Option<Vec3>,
}

impl ImuSample {
    pub fn validate(&self) -> Result<(), HeadTrackerError> {
        let _ = ensure_finite(self.timestamp_sec, "timestamp_sec")?;
        let _ = self.gyro_rad_s.validate_finite("gyro_rad_s")?;
        let _ = self.accel_m_s2.normalize_checked("accel_m_s2")?;
        if let Some(mag) = self.mag_ut {
            let _ = mag.validate_finite("mag_ut")?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackerConfig {
    pub sample_rate_hz: f64,
    pub still_gyro_threshold_rad_s: f64,
    pub still_accel_tolerance_m_s2: f64,
    pub mahony_kp: f64,
    pub mahony_ki: f64,
    pub max_integral_bias_rad_s: f64,
    pub max_yaw_drift_deg_per_min: f64,
    pub smoothing_alpha: f64,
    pub outlier_jump_deg: f64,
    pub soft_recenter_rate_rad_s: f64,
    pub bias_adapt_rate: f64,
}

impl Default for TrackerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            still_gyro_threshold_rad_s: DEFAULT_STILL_GYRO_THRESHOLD_RAD_S,
            still_accel_tolerance_m_s2: DEFAULT_STILL_ACCEL_TOLERANCE_M_S2,
            mahony_kp: DEFAULT_MAHONY_KP,
            mahony_ki: DEFAULT_MAHONY_KI,
            max_integral_bias_rad_s: DEFAULT_MAX_INTEGRAL_BIAS_RAD_S,
            max_yaw_drift_deg_per_min: DEFAULT_MAX_YAW_DRIFT_DEG_PER_MIN,
            smoothing_alpha: DEFAULT_SMOOTHING_ALPHA,
            outlier_jump_deg: DEFAULT_OUTLIER_JUMP_DEG,
            soft_recenter_rate_rad_s: DEFAULT_SOFT_RECENTER_RATE_RAD_S,
            bias_adapt_rate: DEFAULT_BIAS_ADAPT_RATE,
        }
    }
}

impl TrackerConfig {
    pub fn validate(&self) -> Result<(), HeadTrackerError> {
        let hz = ensure_finite(self.sample_rate_hz, "sample_rate_hz")?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&hz) {
            return Err(HeadTrackerError::InvalidSampleRate {
                hz: hz.round().clamp(0.0, f64::from(u32::MAX)) as u32,
            });
        }
        let gyro_th = ensure_finite(
            self.still_gyro_threshold_rad_s,
            "still_gyro_threshold_rad_s",
        )?;
        if gyro_th <= 0.0 || gyro_th > 2.0 {
            return Err(HeadTrackerError::InvalidParameter {
                field: "still_gyro_threshold_rad_s",
            });
        }
        let accel_tol = ensure_finite(
            self.still_accel_tolerance_m_s2,
            "still_accel_tolerance_m_s2",
        )?;
        if accel_tol <= 0.0 || accel_tol > 5.0 {
            return Err(HeadTrackerError::InvalidParameter {
                field: "still_accel_tolerance_m_s2",
            });
        }
        let kp = ensure_finite(self.mahony_kp, "mahony_kp")?;
        if kp < 0.0 || kp > 20.0 {
            return Err(HeadTrackerError::InvalidParameter { field: "mahony_kp" });
        }
        let ki = ensure_finite(self.mahony_ki, "mahony_ki")?;
        if ki < 0.0 || ki > 5.0 {
            return Err(HeadTrackerError::InvalidParameter { field: "mahony_ki" });
        }
        let max_bias = ensure_finite(self.max_integral_bias_rad_s, "max_integral_bias_rad_s")?;
        if max_bias <= 0.0 || max_bias > 1.0 {
            return Err(HeadTrackerError::InvalidParameter {
                field: "max_integral_bias_rad_s",
            });
        }
        let max_drift = ensure_finite(self.max_yaw_drift_deg_per_min, "max_yaw_drift_deg_per_min")?;
        if max_drift <= 0.0 || max_drift > 180.0 {
            return Err(HeadTrackerError::InvalidParameter {
                field: "max_yaw_drift_deg_per_min",
            });
        }
        let alpha = ensure_finite(self.smoothing_alpha, "smoothing_alpha")?;
        if alpha <= 0.0 || alpha > 1.0 {
            return Err(HeadTrackerError::InvalidParameter {
                field: "smoothing_alpha",
            });
        }
        let jump = ensure_finite(self.outlier_jump_deg, "outlier_jump_deg")?;
        if jump <= 1.0 || jump > 180.0 {
            return Err(HeadTrackerError::InvalidParameter {
                field: "outlier_jump_deg",
            });
        }
        let recenter = ensure_finite(self.soft_recenter_rate_rad_s, "soft_recenter_rate_rad_s")?;
        if recenter < 0.0 || recenter > 2.0 {
            return Err(HeadTrackerError::InvalidParameter {
                field: "soft_recenter_rate_rad_s",
            });
        }
        let adapt = ensure_finite(self.bias_adapt_rate, "bias_adapt_rate")?;
        if !(0.0..=0.5).contains(&adapt) {
            return Err(HeadTrackerError::InvalidParameter {
                field: "bias_adapt_rate",
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalibrationStatus {
    Uncalibrated,
    Ready,
    DriftWarning,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZeroPointCalibration {
    pub reference_orientation: UnitQuat,
    pub gyro_bias_rad_s: Vec3,
    pub gravity_reference: Vec3,
    pub sample_count: usize,
    pub mean_residual_rad_s: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriftMetrics {
    pub estimated_yaw_drift_deg_per_min: f64,
    pub cumulative_integral_bias_norm: f64,
    pub rejected_outlier_count: u64,
    pub still_frame_count: u64,
    pub processed_frame_count: u64,
    pub last_dt_sec: f64,
    pub status: CalibrationStatus,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadPoseOutput {
    pub raw_orientation: UnitQuat,
    pub relative_orientation: UnitQuat,
    pub smoothed_orientation: UnitQuat,
    pub euler_deg: EulerAnglesDeg,
    pub metrics: DriftMetrics,
    pub outlier_rejected: bool,
}

pub fn angular_error_deg(a: UnitQuat, b: UnitQuat) -> f64 {
    a.angular_distance_deg(b)
}

pub fn compute_relative_pose(reference: UnitQuat, current: UnitQuat) -> UnitQuat {
    reference.conjugate().mul(current)
}

pub fn is_sample_stationary(
    sample: &ImuSample,
    gyro_threshold_rad_s: f64,
    accel_tolerance_m_s2: f64,
) -> Result<bool, HeadTrackerError> {
    sample.validate()?;
    let g_th = ensure_finite(gyro_threshold_rad_s, "still_gyro_threshold_rad_s")?;
    let a_tol = ensure_finite(accel_tolerance_m_s2, "still_accel_tolerance_m_s2")?;
    let gyro_still = sample.gyro_rad_s.norm() <= g_th;
    let accel_still = (sample.accel_m_s2.norm() - GRAVITY_M_S2).abs() <= a_tol;
    Ok(gyro_still && accel_still)
}

pub fn estimate_yaw_drift_deg_per_min(bias_z_rad_s: f64) -> f64 {
    sanitize_zero(bias_z_rad_s.abs().to_degrees() * 60.0)
}

pub struct HeadTrackerProcessor {
    config: TrackerConfig,
    calibration: Option<ZeroPointCalibration>,
    fused_orientation: UnitQuat,
    smoothed_orientation: UnitQuat,
    integral_bias: Vec3,
    adaptive_bias: Vec3,
    last_timestamp_sec: Option<f64>,
    rejected_outlier_count: u64,
    still_frame_count: u64,
    processed_frame_count: u64,
    last_dt_sec: f64,
    estimated_yaw_drift_deg_per_min: f64,
    status: CalibrationStatus,
}

impl HeadTrackerProcessor {
    pub fn new(config: TrackerConfig) -> Result<Self, HeadTrackerError> {
        config.validate()?;
        Ok(Self {
            config,
            calibration: None,
            fused_orientation: UnitQuat::identity(),
            smoothed_orientation: UnitQuat::identity(),
            integral_bias: Vec3::zero(),
            adaptive_bias: Vec3::zero(),
            last_timestamp_sec: None,
            rejected_outlier_count: 0,
            still_frame_count: 0,
            processed_frame_count: 0,
            last_dt_sec: 1.0 / config.sample_rate_hz,
            estimated_yaw_drift_deg_per_min: 0.0,
            status: CalibrationStatus::Uncalibrated,
        })
    }

    pub fn config(&self) -> &TrackerConfig {
        &self.config
    }

    pub fn calibration(&self) -> Option<&ZeroPointCalibration> {
        self.calibration.as_ref()
    }

    pub fn status(&self) -> CalibrationStatus {
        self.status
    }

    pub fn current_orientation(&self) -> UnitQuat {
        self.smoothed_orientation
    }

    pub fn calibrate_static(
        &mut self,
        samples: &[ImuSample],
    ) -> Result<ZeroPointCalibration, HeadTrackerError> {
        if samples.len() < MIN_CALIBRATION_SAMPLES {
            return Err(HeadTrackerError::InsufficientCalibrationSamples {
                count: samples.len(),
                min_required: MIN_CALIBRATION_SAMPLES,
            });
        }
        if samples.len() > MAX_CALIBRATION_SAMPLES {
            return Err(HeadTrackerError::TooManyCalibrationSamples {
                count: samples.len(),
                max_allowed: MAX_CALIBRATION_SAMPLES,
            });
        }

        let mut prev_ts: Option<f64> = None;
        let mut gyro_sum = Vec3::zero();
        let mut accel_sum = Vec3::zero();

        for sample in samples {
            sample.validate()?;
            if let Some(prev) = prev_ts {
                let dt = sample.timestamp_sec - prev;
                if dt <= 0.0 {
                    return Err(HeadTrackerError::NonMonotonicTimestamp);
                }
                if dt > MAX_TIMESTAMP_STEP_SEC {
                    return Err(HeadTrackerError::TimestampStepExceeded);
                }
            }
            prev_ts = Some(sample.timestamp_sec);

            let still = is_sample_stationary(
                sample,
                self.config.still_gyro_threshold_rad_s,
                self.config.still_accel_tolerance_m_s2,
            )?;
            if !still {
                return Err(HeadTrackerError::MotionDuringCalibration);
            }

            gyro_sum = gyro_sum.add(sample.gyro_rad_s);
            accel_sum = accel_sum.add(sample.accel_m_s2);
        }

        let inv_n = 1.0 / (samples.len() as f64);
        let bias = gyro_sum.scale(inv_n);
        let gravity_mean = accel_sum.scale(inv_n);
        let gravity_unit = gravity_mean.normalize_checked("accel_m_s2")?;
        let reference_orientation = UnitQuat::from_gravity(gravity_unit)?;

        let mut residual_sq_sum = 0.0;
        for sample in samples {
            let diff = sample.gyro_rad_s.sub(bias);
            residual_sq_sum += diff.norm_sq();
        }
        let mean_residual_rad_s = sanitize_zero((residual_sq_sum * inv_n).sqrt());

        let cal = ZeroPointCalibration {
            reference_orientation,
            gyro_bias_rad_s: bias,
            gravity_reference: gravity_unit,
            sample_count: samples.len(),
            mean_residual_rad_s,
        };

        self.calibration = Some(cal);
        self.fused_orientation = reference_orientation;
        self.smoothed_orientation = UnitQuat::identity();
        self.integral_bias = Vec3::zero();
        self.adaptive_bias = bias;
        self.last_timestamp_sec = prev_ts;
        self.rejected_outlier_count = 0;
        self.still_frame_count = 0;
        self.processed_frame_count = 0;
        self.last_dt_sec = 1.0 / self.config.sample_rate_hz;
        self.estimated_yaw_drift_deg_per_min = 0.0;
        self.status = CalibrationStatus::Ready;
        Ok(cal)
    }

    pub fn recenter_now(&mut self) -> Result<UnitQuat, HeadTrackerError> {
        let cal = self
            .calibration
            .as_mut()
            .ok_or(HeadTrackerError::NotCalibrated)?;
        cal.reference_orientation = self.fused_orientation;
        self.smoothed_orientation = UnitQuat::identity();
        self.integral_bias = Vec3::zero();
        self.estimated_yaw_drift_deg_per_min = 0.0;
        self.status = CalibrationStatus::Ready;
        Ok(cal.reference_orientation)
    }

    pub fn reset_runtime(&mut self) {
        if let Some(cal) = self.calibration {
            self.fused_orientation = cal.reference_orientation;
            self.adaptive_bias = cal.gyro_bias_rad_s;
            self.status = CalibrationStatus::Ready;
        } else {
            self.fused_orientation = UnitQuat::identity();
            self.adaptive_bias = Vec3::zero();
            self.status = CalibrationStatus::Uncalibrated;
        }
        self.smoothed_orientation = UnitQuat::identity();
        self.integral_bias = Vec3::zero();
        self.last_timestamp_sec = None;
        self.rejected_outlier_count = 0;
        self.still_frame_count = 0;
        self.processed_frame_count = 0;
        self.last_dt_sec = 1.0 / self.config.sample_rate_hz;
        self.estimated_yaw_drift_deg_per_min = 0.0;
    }

    pub fn update(&mut self, sample: &ImuSample) -> Result<HeadPoseOutput, HeadTrackerError> {
        let cal = self.calibration.ok_or(HeadTrackerError::NotCalibrated)?;
        sample.validate()?;

        let dt = match self.last_timestamp_sec {
            Some(prev) => {
                let delta = sample.timestamp_sec - prev;
                if delta <= 0.0 {
                    return Err(HeadTrackerError::NonMonotonicTimestamp);
                }
                if delta > MAX_TIMESTAMP_STEP_SEC {
                    return Err(HeadTrackerError::TimestampStepExceeded);
                }
                delta
            }
            None => 1.0 / self.config.sample_rate_hz,
        };
        self.last_timestamp_sec = Some(sample.timestamp_sec);
        self.last_dt_sec = dt;

        let unbiased_gyro = sample.gyro_rad_s.sub(self.adaptive_bias);
        let accel_norm = sample.accel_m_s2.norm();
        let is_still = unbiased_gyro.norm() <= self.config.still_gyro_threshold_rad_s
            && (accel_norm - GRAVITY_M_S2).abs() <= self.config.still_accel_tolerance_m_s2;

        if is_still {
            self.still_frame_count += 1;
            if self.config.bias_adapt_rate > 0.0 {
                let updated = self
                    .adaptive_bias
                    .scale(1.0 - self.config.bias_adapt_rate)
                    .add(sample.gyro_rad_s.scale(self.config.bias_adapt_rate));
                self.adaptive_bias = updated;
            }
            self.estimated_yaw_drift_deg_per_min = estimate_yaw_drift_deg_per_min(unbiased_gyro.z);
        } else {
            self.estimated_yaw_drift_deg_per_min =
                estimate_yaw_drift_deg_per_min(self.integral_bias.z);
        }

        let accel_unit = sample.accel_m_s2.normalize_checked("accel_m_s2")?;
        let est_gravity = self
            .fused_orientation
            .conjugate()
            .rotate_vec(Vec3::new(0.0, 0.0, 1.0));
        let mut error_vec = accel_unit.cross(est_gravity);

        if let Some(mag) = sample.mag_ut
            && mag.norm() > MAG_NORM_MIN_UT
        {
            let mag_unit = mag.normalize_checked("mag_ut")?;
            let h_world = self.fused_orientation.rotate_vec(mag_unit);
            let b_horiz = (h_world.x * h_world.x + h_world.y * h_world.y).sqrt();
            let b_world = Vec3::new(b_horiz, 0.0, h_world.z);
            let est_mag = self.fused_orientation.conjugate().rotate_vec(b_world);
            error_vec = error_vec.add(mag_unit.cross(est_mag));
        }

        if self.config.mahony_ki > 0.0 {
            self.integral_bias = self
                .integral_bias
                .add(error_vec.scale(self.config.mahony_ki * dt))
                .clamp_norm(self.config.max_integral_bias_rad_s);
        }

        let mut omega = if is_still {
            error_vec.scale(self.config.mahony_kp)
        } else {
            unbiased_gyro
                .add(error_vec.scale(self.config.mahony_kp))
                .add(self.integral_bias)
        };

        if is_still && self.config.soft_recenter_rate_rad_s > 0.0 {
            let rel_now = compute_relative_pose(cal.reference_orientation, self.fused_orientation);
            let yaw_err = rel_now.to_euler_zyx().yaw;
            let correction = (-yaw_err).clamp(
                -self.config.soft_recenter_rate_rad_s,
                self.config.soft_recenter_rate_rad_s,
            );
            omega.z += correction;
        }

        let q = self.fused_orientation;
        let half_dt = 0.5 * dt;
        let dq_w = (-q.x * omega.x - q.y * omega.y - q.z * omega.z) * half_dt;
        let dq_x = (q.w * omega.x + q.y * omega.z - q.z * omega.y) * half_dt;
        let dq_y = (q.w * omega.y - q.x * omega.z + q.z * omega.x) * half_dt;
        let dq_z = (q.w * omega.z + q.x * omega.y - q.y * omega.x) * half_dt;
        self.fused_orientation =
            UnitQuat::from_raw(q.w + dq_w, q.x + dq_x, q.y + dq_y, q.z + dq_z)?;

        let relative = compute_relative_pose(cal.reference_orientation, self.fused_orientation);
        let jump_deg = self.smoothed_orientation.angular_distance_deg(relative);
        let outlier_rejected =
            self.processed_frame_count > 0 && jump_deg > self.config.outlier_jump_deg;

        if outlier_rejected {
            self.rejected_outlier_count += 1;
        } else {
            self.smoothed_orientation = self
                .smoothed_orientation
                .slerp(relative, self.config.smoothing_alpha);
        }

        self.processed_frame_count += 1;
        self.status =
            if self.estimated_yaw_drift_deg_per_min > self.config.max_yaw_drift_deg_per_min {
                CalibrationStatus::DriftWarning
            } else {
                CalibrationStatus::Ready
            };

        let metrics = DriftMetrics {
            estimated_yaw_drift_deg_per_min: self.estimated_yaw_drift_deg_per_min,
            cumulative_integral_bias_norm: sanitize_zero(self.integral_bias.norm()),
            rejected_outlier_count: self.rejected_outlier_count,
            still_frame_count: self.still_frame_count,
            processed_frame_count: self.processed_frame_count,
            last_dt_sec: self.last_dt_sec,
            status: self.status,
        };

        Ok(HeadPoseOutput {
            raw_orientation: self.fused_orientation,
            relative_orientation: relative,
            smoothed_orientation: self.smoothed_orientation,
            euler_deg: self.smoothed_orientation.to_euler_zyx().to_degrees(),
            metrics,
            outlier_rejected,
        })
    }

    pub fn process_batch(
        &mut self,
        samples: &[ImuSample],
    ) -> Result<Vec<HeadPoseOutput>, HeadTrackerError> {
        if samples.len() > MAX_BATCH_SAMPLES {
            return Err(HeadTrackerError::BatchLimitExceeded {
                count: samples.len(),
                max_allowed: MAX_BATCH_SAMPLES,
            });
        }
        let mut outputs = Vec::with_capacity(samples.len());
        for sample in samples {
            outputs.push(self.update(sample)?);
        }
        Ok(outputs)
    }

    pub fn validate_drift_budget(&self) -> Result<(), HeadTrackerError> {
        if self.calibration.is_none() {
            return Err(HeadTrackerError::NotCalibrated);
        }
        if self.estimated_yaw_drift_deg_per_min > self.config.max_yaw_drift_deg_per_min {
            return Err(HeadTrackerError::DriftLimitExceeded);
        }
        Ok(())
    }
}
