use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const QUAT_EPSILON: f64 = 1.0e-12;
const SLERP_NLERP_THRESHOLD: f64 = 0.9995;
const DEG_TO_RAD: f64 = std::f64::consts::PI / 180.0;
const RAD_TO_DEG: f64 = 180.0 / std::f64::consts::PI;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MAX_TELEMETRY_HISTORY: usize = 256;

#[derive(Debug, Clone, PartialEq)]
pub enum HeadTrackerError {
    NonFiniteValue { field: &'static str },
    ZeroNormQuaternion { context: &'static str },
    InvalidInterpolationFactor { value: f64 },
    InvalidSteps { steps: usize },
    InvalidFrameCount { frame_count: usize },
    InvalidConfidence { value: f64 },
    InvalidTimeStep { previous_us: u64, current_us: u64 },
    InvalidSampleRate { rate_hz: f64 },
    InvalidThreshold { field: &'static str, value: f64 },
    EmptyIdentifier { field: &'static str },
    DuplicateProfile { device_id: String },
    ProfileNotFound { device_id: String },
    ZeroAxisVector,
}

impl fmt::Display for HeadTrackerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => {
                write!(f, "字段「{field}」包含非有限数值（NaN 或无穷大）")
            }
            Self::ZeroNormQuaternion { context } => {
                write!(f, "四元数在「{context}」中范数过小，无法执行归一化")
            }
            Self::InvalidInterpolationFactor { value } => {
                write!(f, "插值参数 t={value} 超出合法区间 [0.0, 1.0]")
            }
            Self::InvalidSteps { steps } => {
                write!(f, "插值采样步数 {steps} 非法，必须至少为 2")
            }
            Self::InvalidFrameCount { frame_count } => {
                write!(f, "音频块帧数 {frame_count} 非法，必须大于 0")
            }
            Self::InvalidConfidence { value } => {
                write!(f, "传感器置信度 {value} 超出合法区间 [0.0, 1.0]")
            }
            Self::InvalidTimeStep {
                previous_us,
                current_us,
            } => {
                write!(
                    f,
                    "时间戳非单调递增：上一帧 {previous_us} 微秒，当前帧 {current_us} 微秒"
                )
            }
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率 {rate_hz} Hz 非法，必须为有限正数且不超过 10000 Hz"
                )
            }
            Self::InvalidThreshold { field, value } => {
                write!(f, "阈值参数「{field}」取值 {value} 非法，必须为非负有限数")
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "标识符字段「{field}」不能为空或仅含空白字符")
            }
            Self::DuplicateProfile { device_id } => {
                write!(f, "设备配置「{device_id}」已存在，无法重复注册")
            }
            Self::ProfileNotFound { device_id } => {
                write!(f, "未找到设备配置「{device_id}」")
            }
            Self::ZeroAxisVector => {
                write!(f, "旋转轴向量长度过小，无法构建轴角四元数")
            }
        }
    }
}

impl Error for HeadTrackerError {}

fn ensure_finite(value: f64, field: &'static str) -> Result<f64, HeadTrackerError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(HeadTrackerError::NonFiniteValue { field })
    }
}

fn ensure_non_empty<'a>(text: &'a str, field: &'static str) -> Result<&'a str, HeadTrackerError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        Err(HeadTrackerError::EmptyIdentifier { field })
    } else {
        Ok(trimmed)
    }
}

fn clamp_unit(value: f64) -> f64 {
    if value < -1.0 {
        -1.0
    } else if value > 1.0 {
        1.0
    } else {
        value
    }
}

fn wrap_angle_deg(angle: f64) -> f64 {
    let mut wrapped = angle % 360.0;
    if wrapped > 180.0 {
        wrapped -= 360.0;
    } else if wrapped <= -180.0 {
        wrapped += 360.0;
    }
    wrapped
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, HeadTrackerError> {
        Ok(Self {
            x: ensure_finite(x, "vec3.x")?,
            y: ensure_finite(y, "vec3.y")?,
            z: ensure_finite(z, "vec3.z")?,
        })
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    pub fn norm_squared(self) -> f64 {
        self.dot(self)
    }

    pub fn norm(self) -> f64 {
        self.norm_squared().sqrt()
    }

    pub fn normalize(self) -> Result<Self, HeadTrackerError> {
        let len = self.norm();
        if !len.is_finite() || len <= QUAT_EPSILON {
            return Err(HeadTrackerError::ZeroAxisVector);
        }
        Ok(Self {
            x: self.x / len,
            y: self.y / len,
            z: self.z / len,
        })
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
            z: self.z * factor,
        }
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesDeg {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
}

impl EulerAnglesDeg {
    pub fn new(yaw_deg: f64, pitch_deg: f64, roll_deg: f64) -> Result<Self, HeadTrackerError> {
        Ok(Self {
            yaw_deg: wrap_angle_deg(ensure_finite(yaw_deg, "euler.yaw_deg")?),
            pitch_deg: wrap_angle_deg(ensure_finite(pitch_deg, "euler.pitch_deg")?),
            roll_deg: wrap_angle_deg(ensure_finite(roll_deg, "euler.roll_deg")?),
        })
    }

    pub fn zero() -> Self {
        Self {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quaternion {
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Quaternion {
    pub fn identity() -> Self {
        Self {
            w: 1.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn new_normalized(w: f64, x: f64, y: f64, z: f64) -> Result<Self, HeadTrackerError> {
        let raw = Self {
            w: ensure_finite(w, "quat.w")?,
            x: ensure_finite(x, "quat.x")?,
            y: ensure_finite(y, "quat.y")?,
            z: ensure_finite(z, "quat.z")?,
        };
        raw.normalize("构建四元数")
    }

    pub fn from_axis_angle(axis: Vec3, angle_rad: f64) -> Result<Self, HeadTrackerError> {
        let angle = ensure_finite(angle_rad, "axis_angle.angle_rad")?;
        let unit_axis = axis.normalize()?;
        let half = angle * 0.5;
        let (s, c) = half.sin_cos();
        Ok(Self {
            w: c,
            x: unit_axis.x * s,
            y: unit_axis.y * s,
            z: unit_axis.z * s,
        })
    }

    pub fn from_euler_deg(euler: EulerAnglesDeg) -> Result<Self, HeadTrackerError> {
        let yaw = ensure_finite(euler.yaw_deg, "euler.yaw_deg")? * DEG_TO_RAD;
        let pitch = ensure_finite(euler.pitch_deg, "euler.pitch_deg")? * DEG_TO_RAD;
        let roll = ensure_finite(euler.roll_deg, "euler.roll_deg")? * DEG_TO_RAD;

        let q_yaw = Self::from_axis_angle(
            Vec3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
            yaw,
        )?;
        let q_pitch = Self::from_axis_angle(
            Vec3 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            },
            pitch,
        )?;
        let q_roll = Self::from_axis_angle(
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
            roll,
        )?;
        q_yaw.mul(q_pitch).mul(q_roll).normalize("欧拉角转换四元数")
    }

    pub fn to_euler_deg(self) -> Result<EulerAnglesDeg, HeadTrackerError> {
        let q = self.normalize("四元数转换欧拉角")?;
        let sin_pitch = clamp_unit(2.0 * (q.w * q.x - q.y * q.z));
        let pitch = sin_pitch.asin();
        let yaw = (2.0 * (q.w * q.y + q.x * q.z)).atan2(1.0 - 2.0 * (q.x * q.x + q.y * q.y));
        let roll = (2.0 * (q.w * q.z + q.x * q.y)).atan2(1.0 - 2.0 * (q.x * q.x + q.z * q.z));

        EulerAnglesDeg::new(yaw * RAD_TO_DEG, pitch * RAD_TO_DEG, roll * RAD_TO_DEG)
    }

    pub fn norm_squared(self) -> f64 {
        self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z
    }

    pub fn norm(self) -> f64 {
        self.norm_squared().sqrt()
    }

    pub fn normalize(self, context: &'static str) -> Result<Self, HeadTrackerError> {
        let _ = ensure_finite(self.w, "quat.w")?;
        let _ = ensure_finite(self.x, "quat.x")?;
        let _ = ensure_finite(self.y, "quat.y")?;
        let _ = ensure_finite(self.z, "quat.z")?;
        let len = self.norm();
        if !len.is_finite() || len <= QUAT_EPSILON {
            return Err(HeadTrackerError::ZeroNormQuaternion { context });
        }
        Ok(Self {
            w: self.w / len,
            x: self.x / len,
            y: self.y / len,
            z: self.z / len,
        })
    }

    pub fn conjugate(self) -> Self {
        Self {
            w: self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }

    pub fn inverse(self) -> Result<Self, HeadTrackerError> {
        let n2 = self.norm_squared();
        if !n2.is_finite() || n2 <= QUAT_EPSILON {
            return Err(HeadTrackerError::ZeroNormQuaternion {
                context: "求四元数逆",
            });
        }
        Ok(Self {
            w: self.w / n2,
            x: -self.x / n2,
            y: -self.y / n2,
            z: -self.z / n2,
        })
    }

    pub fn negate(self) -> Self {
        Self {
            w: -self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }

    pub fn dot(self, other: Self) -> f64 {
        self.w * other.w + self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn mul(self, rhs: Self) -> Self {
        Self {
            w: self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z,
            x: self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y,
            y: self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x,
            z: self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w,
        }
    }

    pub fn shortest_arc_align(self, target: Self) -> Self {
        if self.dot(target) < 0.0 {
            target.negate()
        } else {
            target
        }
    }

    pub fn angular_distance_rad(self, other: Self) -> Result<f64, HeadTrackerError> {
        let a = self.normalize("计算角距离起始四元数")?;
        let b = other.normalize("计算角距离目标四元数")?;
        let d = clamp_unit(a.dot(b).abs());
        Ok(2.0 * d.acos())
    }

    pub fn angular_distance_deg(self, other: Self) -> Result<f64, HeadTrackerError> {
        Ok(self.angular_distance_rad(other)? * RAD_TO_DEG)
    }

    pub fn rotate_vec3(self, v: Vec3) -> Result<Vec3, HeadTrackerError> {
        let q = self.normalize("旋转三维向量")?;
        let qv = Vec3 {
            x: q.x,
            y: q.y,
            z: q.z,
        };
        let t = qv.cross(v).scale(2.0);
        Ok(v.add(t.scale(q.w)).add(qv.cross(t)))
    }

    pub fn to_rotation_matrix_3x3(self) -> Result<[[f64; 3]; 3], HeadTrackerError> {
        let q = self.normalize("四元数转换旋转矩阵")?;
        let xx = q.x * q.x;
        let yy = q.y * q.y;
        let zz = q.z * q.z;
        let xy = q.x * q.y;
        let xz = q.x * q.z;
        let yz = q.y * q.z;
        let wx = q.w * q.x;
        let wy = q.w * q.y;
        let wz = q.w * q.z;

        Ok([
            [1.0 - 2.0 * (yy + zz), 2.0 * (xy - wz), 2.0 * (xz + wy)],
            [2.0 * (xy + wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz - wx)],
            [2.0 * (xz - wy), 2.0 * (yz + wx), 1.0 - 2.0 * (xx + yy)],
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterpolationMode {
    Slerp,
    Nlerp,
    LinearClamped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlerpPathPolicy {
    ShortestArc,
    PreserveHemisphere,
}

pub fn nlerp(
    start: Quaternion,
    end: Quaternion,
    t: f64,
    policy: SlerpPathPolicy,
) -> Result<Quaternion, HeadTrackerError> {
    if !t.is_finite() || !(0.0..=1.0).contains(&t) {
        return Err(HeadTrackerError::InvalidInterpolationFactor { value: t });
    }
    let a = start.normalize("NLERP 起始四元数")?;
    let mut b = end.normalize("NLERP 目标四元数")?;
    if matches!(policy, SlerpPathPolicy::ShortestArc) {
        b = a.shortest_arc_align(b);
    }
    let inv = 1.0 - t;
    let blended = Quaternion {
        w: a.w * inv + b.w * t,
        x: a.x * inv + b.x * t,
        y: a.y * inv + b.y * t,
        z: a.z * inv + b.z * t,
    };
    blended.normalize("NLERP 结果归一化")
}

pub fn slerp(
    start: Quaternion,
    end: Quaternion,
    t: f64,
    policy: SlerpPathPolicy,
) -> Result<Quaternion, HeadTrackerError> {
    if !t.is_finite() || !(0.0..=1.0).contains(&t) {
        return Err(HeadTrackerError::InvalidInterpolationFactor { value: t });
    }
    let a = start.normalize("SLERP 起始四元数")?;
    let mut b = end.normalize("SLERP 目标四元数")?;
    let mut dot = a.dot(b);
    if matches!(policy, SlerpPathPolicy::ShortestArc) && dot < 0.0 {
        b = b.negate();
        dot = -dot;
    }
    let clamped_dot = clamp_unit(dot);
    if clamped_dot > SLERP_NLERP_THRESHOLD {
        return nlerp(a, b, t, SlerpPathPolicy::PreserveHemisphere);
    }
    let theta_0 = clamped_dot.acos();
    let sin_theta_0 = theta_0.sin();
    if sin_theta_0.abs() <= QUAT_EPSILON {
        return nlerp(a, b, t, SlerpPathPolicy::PreserveHemisphere);
    }
    let theta = theta_0 * t;
    let sin_theta = theta.sin();
    let weight_a = ((theta_0 - theta).sin()) / sin_theta_0;
    let weight_b = sin_theta / sin_theta_0;

    Quaternion {
        w: a.w * weight_a + b.w * weight_b,
        x: a.x * weight_a + b.x * weight_b,
        y: a.y * weight_a + b.y * weight_b,
        z: a.z * weight_a + b.z * weight_b,
    }
    .normalize("SLERP 结果归一化")
}

pub fn interpolate_orientation(
    start: Quaternion,
    end: Quaternion,
    t: f64,
    mode: InterpolationMode,
    policy: SlerpPathPolicy,
) -> Result<Quaternion, HeadTrackerError> {
    match mode {
        InterpolationMode::Slerp => slerp(start, end, t, policy),
        InterpolationMode::Nlerp => nlerp(start, end, t, policy),
        InterpolationMode::LinearClamped => {
            if !t.is_finite() || !(0.0..=1.0).contains(&t) {
                return Err(HeadTrackerError::InvalidInterpolationFactor { value: t });
            }
            let a = start.normalize("线性插值起始四元数")?;
            let mut b = end.normalize("线性插值目标四元数")?;
            if matches!(policy, SlerpPathPolicy::ShortestArc) {
                b = a.shortest_arc_align(b);
            }
            let eased = t * t * (3.0 - 2.0 * t);
            slerp(a, b, eased, SlerpPathPolicy::PreserveHemisphere)
        }
    }
}

pub fn sample_slerp_trajectory(
    start: Quaternion,
    end: Quaternion,
    steps: usize,
    mode: InterpolationMode,
    policy: SlerpPathPolicy,
) -> Result<Vec<Quaternion>, HeadTrackerError> {
    if steps < 2 {
        return Err(HeadTrackerError::InvalidSteps { steps });
    }
    let mut out = Vec::with_capacity(steps);
    let denom = (steps - 1) as f64;
    for idx in 0..steps {
        let t = (idx as f64) / denom;
        out.push(interpolate_orientation(start, end, t, mode, policy)?);
    }
    Ok(out)
}

pub fn slerp_audio_block(
    previous: Quaternion,
    target: Quaternion,
    frame_count: usize,
    mode: InterpolationMode,
    policy: SlerpPathPolicy,
) -> Result<Vec<Quaternion>, HeadTrackerError> {
    if frame_count == 0 {
        return Err(HeadTrackerError::InvalidFrameCount { frame_count });
    }
    let mut frames = Vec::with_capacity(frame_count);
    let denom = frame_count as f64;
    for idx in 0..frame_count {
        let t = ((idx + 1) as f64) / denom;
        frames.push(interpolate_orientation(previous, target, t, mode, policy)?);
    }
    Ok(frames)
}

pub fn compute_angular_velocity_rad_per_sec(
    previous: Quaternion,
    current: Quaternion,
    dt_sec: f64,
) -> Result<f64, HeadTrackerError> {
    let valid_dt = ensure_finite(dt_sec, "angular_velocity.dt_sec")?;
    if valid_dt <= QUAT_EPSILON {
        return Err(HeadTrackerError::InvalidThreshold {
            field: "angular_velocity.dt_sec",
            value: valid_dt,
        });
    }
    Ok(previous.angular_distance_rad(current)? / valid_dt)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SensorSource {
    Imu6Dof,
    Imu9DofMagnetometer,
    OpticalHybrid,
    ManualOverride,
    Simulated,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadTrackerPose {
    pub timestamp_us: u64,
    pub orientation: Quaternion,
    pub angular_vel_rad_s: f64,
    pub confidence: f64,
    pub source: SensorSource,
}

impl HeadTrackerPose {
    pub fn new(
        timestamp_us: u64,
        orientation: Quaternion,
        angular_vel_rad_s: f64,
        confidence: f64,
        source: SensorSource,
    ) -> Result<Self, HeadTrackerError> {
        let normalized = orientation.normalize("姿态采样四元数")?;
        let vel = ensure_finite(angular_vel_rad_s, "pose.angular_vel_rad_s")?;
        if vel < 0.0 {
            return Err(HeadTrackerError::InvalidThreshold {
                field: "pose.angular_vel_rad_s",
                value: vel,
            });
        }
        let conf = ensure_finite(confidence, "pose.confidence")?;
        if !(0.0..=1.0).contains(&conf) {
            return Err(HeadTrackerError::InvalidConfidence { value: conf });
        }
        Ok(Self {
            timestamp_us,
            orientation: normalized,
            angular_vel_rad_s: vel,
            confidence: conf,
            source,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecenterMode {
    Full3D,
    YawOnly,
    YawAndPitch,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZeroReferenceFrame {
    pub reference: Quaternion,
    pub inverse_reference: Quaternion,
    pub calibrated_at_us: u64,
    pub mode: RecenterMode,
}

impl ZeroReferenceFrame {
    pub fn identity(calibrated_at_us: u64, mode: RecenterMode) -> Self {
        Self {
            reference: Quaternion::identity(),
            inverse_reference: Quaternion::identity(),
            calibrated_at_us,
            mode,
        }
    }

    pub fn from_raw_pose(
        raw_orientation: Quaternion,
        calibrated_at_us: u64,
        mode: RecenterMode,
    ) -> Result<Self, HeadTrackerError> {
        let q = raw_orientation.normalize("零点校准原始姿态")?;
        let reference = match mode {
            RecenterMode::Full3D => q,
            RecenterMode::YawOnly => {
                let euler = q.to_euler_deg()?;
                Quaternion::from_euler_deg(EulerAnglesDeg::new(euler.yaw_deg, 0.0, 0.0)?)?
            }
            RecenterMode::YawAndPitch => {
                let euler = q.to_euler_deg()?;
                Quaternion::from_euler_deg(EulerAnglesDeg::new(
                    euler.yaw_deg,
                    euler.pitch_deg,
                    0.0,
                )?)?
            }
        };
        let inverse_reference = reference.inverse()?;
        Ok(Self {
            reference,
            inverse_reference,
            calibrated_at_us,
            mode,
        })
    }

    pub fn apply(&self, raw_orientation: Quaternion) -> Result<Quaternion, HeadTrackerError> {
        let q = raw_orientation.normalize("应用零点参考帧")?;
        self.inverse_reference
            .mul(q)
            .normalize("相对零点姿态归一化")
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftCorrectionPolicy {
    pub yaw_drift_rate_deg_per_sec_threshold: f64,
    pub fast_drift_deg_threshold: f64,
    pub static_gyro_threshold_rad_s: f64,
    pub recenter_gain: f64,
    pub max_correction_step_deg: f64,
    pub auto_recenter_hold_ms: u64,
    pub min_confidence: f64,
    pub allow_pitch_roll_gravity_align: bool,
    pub smoothing_alpha: f64,
}

impl DriftCorrectionPolicy {
    pub fn balanced_default() -> Self {
        Self {
            yaw_drift_rate_deg_per_sec_threshold: 0.35,
            fast_drift_deg_threshold: 12.0,
            static_gyro_threshold_rad_s: 0.04,
            recenter_gain: 0.08,
            max_correction_step_deg: 2.0,
            auto_recenter_hold_ms: 1500,
            min_confidence: 0.35,
            allow_pitch_roll_gravity_align: true,
            smoothing_alpha: 0.35,
        }
    }

    pub fn validate(&self) -> Result<(), HeadTrackerError> {
        let pairs = [
            (
                "yaw_drift_rate_deg_per_sec_threshold",
                self.yaw_drift_rate_deg_per_sec_threshold,
            ),
            ("fast_drift_deg_threshold", self.fast_drift_deg_threshold),
            (
                "static_gyro_threshold_rad_s",
                self.static_gyro_threshold_rad_s,
            ),
            ("max_correction_step_deg", self.max_correction_step_deg),
        ];
        for (field, value) in pairs {
            if !value.is_finite() || value < 0.0 {
                return Err(HeadTrackerError::InvalidThreshold { field, value });
            }
        }
        if !self.recenter_gain.is_finite() || !(0.0..=1.0).contains(&self.recenter_gain) {
            return Err(HeadTrackerError::InvalidInterpolationFactor {
                value: self.recenter_gain,
            });
        }
        if !self.smoothing_alpha.is_finite() || !(0.0..=1.0).contains(&self.smoothing_alpha) {
            return Err(HeadTrackerError::InvalidInterpolationFactor {
                value: self.smoothing_alpha,
            });
        }
        if !self.min_confidence.is_finite() || !(0.0..=1.0).contains(&self.min_confidence) {
            return Err(HeadTrackerError::InvalidConfidence {
                value: self.min_confidence,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DriftState {
    Stable,
    SlowDriftDetected,
    FastDriftAlert,
    Recentering,
    LowConfidenceHold,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftTelemetryPoint {
    pub timestamp_us: u64,
    pub drift_deg: f64,
    pub drift_rate_deg_per_sec: f64,
    pub state: DriftState,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftSampleReport {
    pub timestamp_us: u64,
    pub raw_orientation: Quaternion,
    pub relative_orientation: Quaternion,
    pub smoothed_orientation: Quaternion,
    pub estimated_drift_deg: f64,
    pub drift_rate_deg_per_sec: f64,
    pub state: DriftState,
    pub correction_applied_deg: f64,
    pub confidence: f64,
}

#[derive(Debug, Clone)]
pub struct DriftCorrector {
    policy: DriftCorrectionPolicy,
    interpolation_mode: InterpolationMode,
    path_policy: SlerpPathPolicy,
    zero_frame: ZeroReferenceFrame,
    last_relative: Quaternion,
    last_smoothed: Quaternion,
    last_timestamp_us: Option<u64>,
    static_hold_us: u64,
    total_samples: u64,
    recenter_count: u64,
    drift_alert_count: u64,
    max_drift_deg: f64,
    telemetry: Vec<DriftTelemetryPoint>,
}

impl DriftCorrector {
    pub fn new(
        policy: DriftCorrectionPolicy,
        interpolation_mode: InterpolationMode,
        path_policy: SlerpPathPolicy,
        recenter_mode: RecenterMode,
    ) -> Result<Self, HeadTrackerError> {
        policy.validate()?;
        Ok(Self {
            policy,
            interpolation_mode,
            path_policy,
            zero_frame: ZeroReferenceFrame::identity(0, recenter_mode),
            last_relative: Quaternion::identity(),
            last_smoothed: Quaternion::identity(),
            last_timestamp_us: None,
            static_hold_us: 0,
            total_samples: 0,
            recenter_count: 0,
            drift_alert_count: 0,
            max_drift_deg: 0.0,
            telemetry: Vec::new(),
        })
    }

    pub fn zero_frame(&self) -> ZeroReferenceFrame {
        self.zero_frame
    }

    pub fn total_samples(&self) -> u64 {
        self.total_samples
    }

    pub fn recenter_count(&self) -> u64 {
        self.recenter_count
    }

    pub fn drift_alert_count(&self) -> u64 {
        self.drift_alert_count
    }

    pub fn max_drift_deg(&self) -> f64 {
        self.max_drift_deg
    }

    pub fn telemetry(&self) -> &[DriftTelemetryPoint] {
        &self.telemetry
    }

    pub fn reset(&mut self) {
        let mode = self.zero_frame.mode;
        self.zero_frame = ZeroReferenceFrame::identity(0, mode);
        self.last_relative = Quaternion::identity();
        self.last_smoothed = Quaternion::identity();
        self.last_timestamp_us = None;
        self.static_hold_us = 0;
        self.total_samples = 0;
        self.recenter_count = 0;
        self.drift_alert_count = 0;
        self.max_drift_deg = 0.0;
        self.telemetry.clear();
    }

    pub fn recenter_now(
        &mut self,
        raw_pose: HeadTrackerPose,
        mode: RecenterMode,
    ) -> Result<ZeroReferenceFrame, HeadTrackerError> {
        let frame =
            ZeroReferenceFrame::from_raw_pose(raw_pose.orientation, raw_pose.timestamp_us, mode)?;
        self.zero_frame = frame;
        self.static_hold_us = 0;
        self.recenter_count = self.recenter_count.saturating_add(1);
        self.last_relative = frame.apply(raw_pose.orientation)?;
        Ok(frame)
    }

    pub fn process_pose(
        &mut self,
        pose: HeadTrackerPose,
    ) -> Result<DriftSampleReport, HeadTrackerError> {
        let validated_orientation = pose.orientation.normalize("处理头部追踪姿态")?;
        if !pose.confidence.is_finite() || !(0.0..=1.0).contains(&pose.confidence) {
            return Err(HeadTrackerError::InvalidConfidence {
                value: pose.confidence,
            });
        }

        let dt_us = match self.last_timestamp_us {
            Some(prev) => {
                if pose.timestamp_us <= prev {
                    return Err(HeadTrackerError::InvalidTimeStep {
                        previous_us: prev,
                        current_us: pose.timestamp_us,
                    });
                }
                pose.timestamp_us - prev
            }
            None => 0,
        };
        let dt_sec = (dt_us as f64) / 1_000_000.0;

        self.total_samples = self.total_samples.saturating_add(1);
        self.last_timestamp_us = Some(pose.timestamp_us);

        if pose.confidence < self.policy.min_confidence {
            let report = DriftSampleReport {
                timestamp_us: pose.timestamp_us,
                raw_orientation: validated_orientation,
                relative_orientation: self.last_relative,
                smoothed_orientation: self.last_smoothed,
                estimated_drift_deg: self
                    .last_smoothed
                    .angular_distance_deg(self.last_relative)?,
                drift_rate_deg_per_sec: 0.0,
                state: DriftState::LowConfidenceHold,
                correction_applied_deg: 0.0,
                confidence: pose.confidence,
            };
            self.push_telemetry(
                report.timestamp_us,
                report.estimated_drift_deg,
                0.0,
                report.state,
            );
            return Ok(report);
        }

        let mut relative = self.zero_frame.apply(validated_orientation)?;
        let step_angle_deg = self.last_relative.angular_distance_deg(relative)?;
        let drift_rate_deg_per_sec = if dt_sec > QUAT_EPSILON {
            step_angle_deg / dt_sec
        } else {
            0.0
        };

        let is_static = pose.angular_vel_rad_s <= self.policy.static_gyro_threshold_rad_s;
        if is_static {
            self.static_hold_us = self.static_hold_us.saturating_add(dt_us);
        } else {
            self.static_hold_us = 0;
        }

        let estimated_drift_deg = relative.angular_distance_deg(Quaternion::identity())?;
        if estimated_drift_deg > self.max_drift_deg {
            self.max_drift_deg = estimated_drift_deg;
        }

        let hold_threshold_us = self.policy.auto_recenter_hold_ms.saturating_mul(1000);
        let mut correction_applied_deg = 0.0;
        let state = if is_static
            && self.static_hold_us >= hold_threshold_us
            && estimated_drift_deg > 0.01
        {
            let desired_step = (estimated_drift_deg * self.policy.recenter_gain)
                .min(self.policy.max_correction_step_deg);
            let t = clamp_unit(desired_step / estimated_drift_deg);
            let target_ref = if self.policy.allow_pitch_roll_gravity_align {
                validated_orientation
            } else {
                let euler = validated_orientation.to_euler_deg()?;
                Quaternion::from_euler_deg(EulerAnglesDeg::new(euler.yaw_deg, 0.0, 0.0)?)?
            };
            let new_ref = slerp(
                self.zero_frame.reference,
                target_ref,
                t,
                SlerpPathPolicy::ShortestArc,
            )?;
            self.zero_frame = ZeroReferenceFrame {
                reference: new_ref,
                inverse_reference: new_ref.inverse()?,
                calibrated_at_us: pose.timestamp_us,
                mode: self.zero_frame.mode,
            };
            relative = self.zero_frame.apply(validated_orientation)?;
            correction_applied_deg = desired_step;
            self.recenter_count = self.recenter_count.saturating_add(1);
            DriftState::Recentering
        } else if estimated_drift_deg >= self.policy.fast_drift_deg_threshold && is_static {
            self.drift_alert_count = self.drift_alert_count.saturating_add(1);
            DriftState::FastDriftAlert
        } else if is_static
            && drift_rate_deg_per_sec > self.policy.yaw_drift_rate_deg_per_sec_threshold
        {
            DriftState::SlowDriftDetected
        } else {
            DriftState::Stable
        };

        let smoothed = if self.total_samples == 1 {
            relative
        } else {
            interpolate_orientation(
                self.last_smoothed,
                relative,
                self.policy.smoothing_alpha,
                self.interpolation_mode,
                self.path_policy,
            )?
        };

        self.last_relative = relative;
        self.last_smoothed = smoothed;

        let report = DriftSampleReport {
            timestamp_us: pose.timestamp_us,
            raw_orientation: validated_orientation,
            relative_orientation: relative,
            smoothed_orientation: smoothed,
            estimated_drift_deg,
            drift_rate_deg_per_sec,
            state,
            correction_applied_deg,
            confidence: pose.confidence,
        };
        self.push_telemetry(
            report.timestamp_us,
            report.estimated_drift_deg,
            report.drift_rate_deg_per_sec,
            report.state,
        );
        Ok(report)
    }

    fn push_telemetry(
        &mut self,
        timestamp_us: u64,
        drift_deg: f64,
        drift_rate_deg_per_sec: f64,
        state: DriftState,
    ) {
        if self.telemetry.len() >= MAX_TELEMETRY_HISTORY {
            self.telemetry.remove(0);
        }
        self.telemetry.push(DriftTelemetryPoint {
            timestamp_us,
            drift_deg,
            drift_rate_deg_per_sec,
            state,
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoordinateHandedness {
    RightHandedYUp,
    LeftHandedYUp,
    RightHandedZUp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadTrackerProfile {
    pub device_id: String,
    pub display_name: String,
    pub interpolation_mode: InterpolationMode,
    pub path_policy: SlerpPathPolicy,
    pub recenter_mode: RecenterMode,
    pub drift_policy: DriftCorrectionPolicy,
    pub sample_rate_hz: f64,
    pub handedness: CoordinateHandedness,
}

impl HeadTrackerProfile {
    pub fn validate(&self) -> Result<(), HeadTrackerError> {
        let _ = ensure_non_empty(&self.device_id, "profile.device_id")?;
        let _ = ensure_non_empty(&self.display_name, "profile.display_name")?;
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz <= 0.0
            || self.sample_rate_hz > 10_000.0
        {
            return Err(HeadTrackerError::InvalidSampleRate {
                rate_hz: self.sample_rate_hz,
            });
        }
        self.drift_policy.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadTrackerSessionSummary {
    pub profile_count: usize,
    pub active_devices: BTreeSet<String>,
    pub alerted_devices: BTreeSet<String>,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Default)]
pub struct HeadTrackerRegistry {
    profiles: BTreeMap<String, HeadTrackerProfile>,
    active_devices: BTreeSet<String>,
    alerted_devices: BTreeSet<String>,
}

impl HeadTrackerRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, profile: HeadTrackerProfile) -> Result<(), HeadTrackerError> {
        profile.validate()?;
        let key = profile.device_id.trim().to_string();
        if self.profiles.contains_key(&key) {
            return Err(HeadTrackerError::DuplicateProfile { device_id: key });
        }
        self.profiles.insert(key, profile);
        Ok(())
    }

    pub fn get(&self, device_id: &str) -> Result<&HeadTrackerProfile, HeadTrackerError> {
        let key = ensure_non_empty(device_id, "device_id")?;
        self.profiles
            .get(key)
            .ok_or_else(|| HeadTrackerError::ProfileNotFound {
                device_id: key.to_string(),
            })
    }

    pub fn set_active(&mut self, device_id: &str, active: bool) -> Result<(), HeadTrackerError> {
        let key = ensure_non_empty(device_id, "device_id")?;
        if !self.profiles.contains_key(key) {
            return Err(HeadTrackerError::ProfileNotFound {
                device_id: key.to_string(),
            });
        }
        if active {
            self.active_devices.insert(key.to_string());
        } else {
            self.active_devices.remove(key);
        }
        Ok(())
    }

    pub fn set_alerted(&mut self, device_id: &str, alerted: bool) -> Result<(), HeadTrackerError> {
        let key = ensure_non_empty(device_id, "device_id")?;
        if !self.profiles.contains_key(key) {
            return Err(HeadTrackerError::ProfileNotFound {
                device_id: key.to_string(),
            });
        }
        if alerted {
            self.alerted_devices.insert(key.to_string());
        } else {
            self.alerted_devices.remove(key);
        }
        Ok(())
    }

    pub fn remove(&mut self, device_id: &str) -> Result<HeadTrackerProfile, HeadTrackerError> {
        let key = ensure_non_empty(device_id, "device_id")?;
        self.active_devices.remove(key);
        self.alerted_devices.remove(key);
        self.profiles
            .remove(key)
            .ok_or_else(|| HeadTrackerError::ProfileNotFound {
                device_id: key.to_string(),
            })
    }

    pub fn summary(&self) -> HeadTrackerSessionSummary {
        let mut hash = FNV_OFFSET_BASIS;
        for (id, profile) in &self.profiles {
            fnv1a_update(&mut hash, id.as_bytes());
            fnv1a_update(&mut hash, b"|");
            fnv1a_update(&mut hash, profile.display_name.as_bytes());
            fnv1a_update(&mut hash, b"|");
            fnv1a_update(&mut hash, &profile.sample_rate_hz.to_le_bytes());
            fnv1a_update(&mut hash, b"|");
            let active_flag = u8::from(self.active_devices.contains(id));
            let alert_flag = u8::from(self.alerted_devices.contains(id));
            fnv1a_update(&mut hash, &[active_flag, alert_flag]);
        }
        HeadTrackerSessionSummary {
            profile_count: self.profiles.len(),
            active_devices: self.active_devices.clone(),
            alerted_devices: self.alerted_devices.clone(),
            fingerprint: format!("htq-v1:{hash:016x}"),
        }
    }
}

#[cfg(test)]
mod tests;
