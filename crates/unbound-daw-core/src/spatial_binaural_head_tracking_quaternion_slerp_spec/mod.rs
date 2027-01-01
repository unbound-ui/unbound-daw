use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const EPSILON: f64 = 1e-12;
const SLERP_NLERP_DOT_THRESHOLD: f64 = 0.9995;
const GIMBAL_LOCK_SIN_THRESHOLD: f64 = 1.0 - 1e-7;
const MIN_EXTRAPOLATION_MS: f64 = 5.0;
const MAX_EXTRAPOLATION_MS: f64 = 30.0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

pub fn slerp_nlerp_dot_threshold() -> f64 {
    SLERP_NLERP_DOT_THRESHOLD
}

pub fn gimbal_lock_sin_threshold() -> f64 {
    GIMBAL_LOCK_SIN_THRESHOLD
}

pub fn latency_extrapolation_min_ms() -> f64 {
    MIN_EXTRAPOLATION_MS
}

pub fn latency_extrapolation_max_ms() -> f64 {
    MAX_EXTRAPOLATION_MS
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    NonFiniteQuaternion,
    ZeroNormQuaternion,
    NonFiniteVector,
    ZeroNormAxis,
    NonFiniteAngle,
    InvalidInterpolationFactor,
    InvalidDeltaTime,
    InvalidAngularSpeedLimit,
    InvalidExtrapolationLatency,
    InvalidExtrapolationAngleLimit,
    InvalidDriftConfig,
    EmptySequence,
    NonMonotonicTimestamp,
    EmptySourceMap,
    InvalidSourceName,
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::NonFiniteQuaternion => "四元数包含非有限数值，拒绝处理",
            Self::ZeroNormQuaternion => "四元数范数为零，无法执行归一化或求逆",
            Self::NonFiniteVector => "三维向量包含非有限数值，拒绝处理",
            Self::ZeroNormAxis => "旋转轴向量范数为零，无法构建单位四元数",
            Self::NonFiniteAngle => "旋转角度包含非有限数值，拒绝处理",
            Self::InvalidInterpolationFactor => "球面插值系数必须为有限数值且位于零至一闭区间内",
            Self::InvalidDeltaTime => "时间步长必须为有限正数",
            Self::InvalidAngularSpeedLimit => "最大角速度限幅必须为有限正数",
            Self::InvalidExtrapolationLatency => {
                "延迟补偿外推时长必须为有限数值且位于五至三十毫秒区间内"
            }
            Self::InvalidExtrapolationAngleLimit => "外推最大角度上限必须为有限正数",
            Self::InvalidDriftConfig => "自动居中漂移补偿参数无效，须均为有限正数",
            Self::EmptySequence => "姿态采样序列不能为空",
            Self::NonMonotonicTimestamp => "姿态采样时间戳必须严格递增且为有限数值",
            Self::EmptySourceMap => "世界坐标系声源集合不能为空",
            Self::InvalidSourceName => "声源标识名称不能为空字符串",
        };
        f.write_str(message)
    }
}

impl std::error::Error for SpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, SpecError> {
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err(SpecError::NonFiniteVector);
        }
        Ok(Self { x, y, z })
    }

    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if !self.x.is_finite() || !self.y.is_finite() || !self.z.is_finite() {
            return Err(SpecError::NonFiniteVector);
        }
        Ok(())
    }

    pub fn norm_squared(&self) -> f64 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    pub fn norm(&self) -> f64 {
        self.norm_squared().sqrt()
    }

    pub fn normalize(&self) -> Result<Self, SpecError> {
        self.validate()?;
        let n = self.norm();
        if !n.is_finite() || n <= EPSILON {
            return Err(SpecError::ZeroNormAxis);
        }
        Ok(Self {
            x: self.x / n,
            y: self.y / n,
            z: self.z / n,
        })
    }

    pub fn sub(&self, rhs: Self) -> Result<Self, SpecError> {
        self.validate()?;
        rhs.validate()?;
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }

    pub fn dot(&self, rhs: Self) -> f64 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    pub fn cross(&self, rhs: Self) -> Self {
        Self {
            x: self.y * rhs.z - self.z * rhs.y,
            y: self.z * rhs.x - self.x * rhs.z,
            z: self.x * rhs.y - self.y * rhs.x,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EulerOrder {
    Yxz,
    Zyx,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesRad {
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
}

impl EulerAnglesRad {
    pub fn new(yaw: f64, pitch: f64, roll: f64) -> Result<Self, SpecError> {
        if !yaw.is_finite() || !pitch.is_finite() || !roll.is_finite() {
            return Err(SpecError::NonFiniteAngle);
        }
        Ok(Self { yaw, pitch, roll })
    }

    pub fn to_degrees(&self) -> EulerAnglesDeg {
        EulerAnglesDeg {
            yaw: self.yaw.to_degrees(),
            pitch: self.pitch.to_degrees(),
            roll: self.roll.to_degrees(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesDeg {
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
}

impl EulerAnglesDeg {
    pub fn new(yaw: f64, pitch: f64, roll: f64) -> Result<Self, SpecError> {
        if !yaw.is_finite() || !pitch.is_finite() || !roll.is_finite() {
            return Err(SpecError::NonFiniteAngle);
        }
        Ok(Self { yaw, pitch, roll })
    }

    pub fn to_radians(&self) -> Result<EulerAnglesRad, SpecError> {
        EulerAnglesRad::new(
            self.yaw.to_radians(),
            self.pitch.to_radians(),
            self.roll.to_radians(),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotationMatrix3x3 {
    pub rows: [[f64; 3]; 3],
}

impl RotationMatrix3x3 {
    pub fn mul_vec3(&self, v: Vec3) -> Result<Vec3, SpecError> {
        v.validate()?;
        Vec3::new(
            self.rows[0][0] * v.x + self.rows[0][1] * v.y + self.rows[0][2] * v.z,
            self.rows[1][0] * v.x + self.rows[1][1] * v.y + self.rows[1][2] * v.z,
            self.rows[2][0] * v.x + self.rows[2][1] * v.y + self.rows[2][2] * v.z,
        )
    }

    pub fn transpose(&self) -> Self {
        Self {
            rows: [
                [self.rows[0][0], self.rows[1][0], self.rows[2][0]],
                [self.rows[0][1], self.rows[1][1], self.rows[2][1]],
                [self.rows[0][2], self.rows[1][2], self.rows[2][2]],
            ],
        }
    }

    pub fn determinant(&self) -> f64 {
        let m = self.rows;
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    }

    pub fn orthogonality_error(&self) -> f64 {
        let rt = self.transpose();
        let mut max_err = 0.0_f64;
        for i in 0..3 {
            for j in 0..3 {
                let prod = self.rows[i][0] * rt.rows[0][j]
                    + self.rows[i][1] * rt.rows[1][j]
                    + self.rows[i][2] * rt.rows[2][j];
                let expected = if i == j { 1.0 } else { 0.0 };
                let err = (prod - expected).abs();
                if err > max_err {
                    max_err = err;
                }
            }
        }
        max_err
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

    pub fn from_raw(w: f64, x: f64, y: f64, z: f64) -> Result<Self, SpecError> {
        let q = Self { w, x, y, z };
        q.normalize()
    }

    pub fn from_axis_angle(axis: Vec3, angle_rad: f64) -> Result<Self, SpecError> {
        if !angle_rad.is_finite() {
            return Err(SpecError::NonFiniteAngle);
        }
        let unit_axis = axis.normalize()?;
        let half = 0.5 * angle_rad;
        let (s, c) = half.sin_cos();
        Self::from_raw(c, unit_axis.x * s, unit_axis.y * s, unit_axis.z * s)
    }

    pub fn from_euler_rad(angles: EulerAnglesRad, order: EulerOrder) -> Result<Self, SpecError> {
        if !angles.yaw.is_finite() || !angles.pitch.is_finite() || !angles.roll.is_finite() {
            return Err(SpecError::NonFiniteAngle);
        }
        match order {
            EulerOrder::Yxz => {
                let qy = Self::from_axis_angle(Vec3::new(0.0, 1.0, 0.0)?, angles.yaw)?;
                let qx = Self::from_axis_angle(Vec3::new(1.0, 0.0, 0.0)?, angles.pitch)?;
                let qz = Self::from_axis_angle(Vec3::new(0.0, 0.0, 1.0)?, angles.roll)?;
                qy.mul(qx)?.mul(qz)
            }
            EulerOrder::Zyx => {
                let qz = Self::from_axis_angle(Vec3::new(0.0, 0.0, 1.0)?, angles.yaw)?;
                let qy = Self::from_axis_angle(Vec3::new(0.0, 1.0, 0.0)?, angles.pitch)?;
                let qx = Self::from_axis_angle(Vec3::new(1.0, 0.0, 0.0)?, angles.roll)?;
                qz.mul(qy)?.mul(qx)
            }
        }
    }

    pub fn from_euler_deg(angles: EulerAnglesDeg, order: EulerOrder) -> Result<Self, SpecError> {
        let rad = angles.to_radians()?;
        Self::from_euler_rad(rad, order)
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if !self.w.is_finite() || !self.x.is_finite() || !self.y.is_finite() || !self.z.is_finite()
        {
            return Err(SpecError::NonFiniteQuaternion);
        }
        Ok(())
    }

    pub fn norm_squared(&self) -> f64 {
        self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z
    }

    pub fn norm(&self) -> f64 {
        self.norm_squared().sqrt()
    }

    pub fn normalize(&self) -> Result<Self, SpecError> {
        self.validate()?;
        let n = self.norm();
        if !n.is_finite() || n <= EPSILON {
            return Err(SpecError::ZeroNormQuaternion);
        }
        Ok(Self {
            w: self.w / n,
            x: self.x / n,
            y: self.y / n,
            z: self.z / n,
        })
    }

    pub fn canonical_hemisphere(&self) -> Result<Self, SpecError> {
        let q = self.normalize()?;
        if q.w < 0.0 { Ok(q.negate()) } else { Ok(q) }
    }

    pub fn negate(&self) -> Self {
        Self {
            w: -self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }

    pub fn conjugate(&self) -> Result<Self, SpecError> {
        self.validate()?;
        Ok(Self {
            w: self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        })
    }

    pub fn inverse(&self) -> Result<Self, SpecError> {
        self.validate()?;
        let ns = self.norm_squared();
        if !ns.is_finite() || ns <= EPSILON {
            return Err(SpecError::ZeroNormQuaternion);
        }
        Ok(Self {
            w: self.w / ns,
            x: -self.x / ns,
            y: -self.y / ns,
            z: -self.z / ns,
        })
    }

    pub fn dot(&self, rhs: Self) -> Result<f64, SpecError> {
        self.validate()?;
        rhs.validate()?;
        Ok(self.w * rhs.w + self.x * rhs.x + self.y * rhs.y + self.z * rhs.z)
    }

    pub fn mul(&self, rhs: Self) -> Result<Self, SpecError> {
        self.validate()?;
        rhs.validate()?;
        Self::from_raw(
            self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z,
            self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y,
            self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x,
            self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w,
        )
    }

    pub fn rotate_vec3(&self, v: Vec3) -> Result<Vec3, SpecError> {
        v.validate()?;
        let q = self.normalize()?;
        let u = Vec3 {
            x: q.x,
            y: q.y,
            z: q.z,
        };
        let t = u.cross(v);
        let t2 = Vec3 {
            x: 2.0 * t.x,
            y: 2.0 * t.y,
            z: 2.0 * t.z,
        };
        let u_cross_t2 = u.cross(t2);
        Vec3::new(
            v.x + q.w * t2.x + u_cross_t2.x,
            v.y + q.w * t2.y + u_cross_t2.y,
            v.z + q.w * t2.z + u_cross_t2.z,
        )
    }

    pub fn to_rotation_matrix(&self) -> Result<RotationMatrix3x3, SpecError> {
        let q = self.normalize()?;
        let xx = q.x * q.x;
        let yy = q.y * q.y;
        let zz = q.z * q.z;
        let xy = q.x * q.y;
        let xz = q.x * q.z;
        let yz = q.y * q.z;
        let wx = q.w * q.x;
        let wy = q.w * q.y;
        let wz = q.w * q.z;
        Ok(RotationMatrix3x3 {
            rows: [
                [1.0 - 2.0 * (yy + zz), 2.0 * (xy - wz), 2.0 * (xz + wy)],
                [2.0 * (xy + wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz - wx)],
                [2.0 * (xz - wy), 2.0 * (yz + wx), 1.0 - 2.0 * (xx + yy)],
            ],
        })
    }

    pub fn to_euler_rad(&self, order: EulerOrder) -> Result<EulerAnglesRad, SpecError> {
        let m = self.to_rotation_matrix()?.rows;
        match order {
            EulerOrder::Yxz => {
                let sin_pitch = (-m[1][2]).clamp(-1.0, 1.0);
                let pitch = sin_pitch.asin();
                if sin_pitch.abs() >= GIMBAL_LOCK_SIN_THRESHOLD {
                    let yaw = (-m[2][0]).atan2(m[0][0]);
                    EulerAnglesRad::new(yaw, pitch, 0.0)
                } else {
                    let yaw = m[0][2].atan2(m[2][2]);
                    let roll = m[1][0].atan2(m[1][1]);
                    EulerAnglesRad::new(yaw, pitch, roll)
                }
            }
            EulerOrder::Zyx => {
                let sin_pitch = (-m[2][0]).clamp(-1.0, 1.0);
                let pitch = sin_pitch.asin();
                if sin_pitch.abs() >= GIMBAL_LOCK_SIN_THRESHOLD {
                    let yaw = (-m[0][1]).atan2(m[1][1]);
                    EulerAnglesRad::new(yaw, pitch, 0.0)
                } else {
                    let yaw = m[1][0].atan2(m[0][0]);
                    let roll = m[2][1].atan2(m[2][2]);
                    EulerAnglesRad::new(yaw, pitch, roll)
                }
            }
        }
    }

    pub fn to_euler_deg(&self, order: EulerOrder) -> Result<EulerAnglesDeg, SpecError> {
        Ok(self.to_euler_rad(order)?.to_degrees())
    }

    pub fn angular_distance_rad(&self, rhs: Self) -> Result<f64, SpecError> {
        let a = self.normalize()?;
        let b = rhs.normalize()?;
        let abs_dot = a.dot(b)?.abs().clamp(0.0, 1.0);
        Ok(2.0 * abs_dot.acos())
    }

    pub fn angular_distance_deg(&self, rhs: Self) -> Result<f64, SpecError> {
        Ok(self.angular_distance_rad(rhs)?.to_degrees())
    }
}

pub fn shortest_arc_slerp(
    from: Quaternion,
    to: Quaternion,
    t: f64,
) -> Result<Quaternion, SpecError> {
    if !t.is_finite() || !(0.0..=1.0).contains(&t) {
        return Err(SpecError::InvalidInterpolationFactor);
    }
    let q0 = from.normalize()?;
    let mut q1 = to.normalize()?;
    let mut dot = q0.dot(q1)?;
    if dot < 0.0 {
        q1 = q1.negate();
        dot = -dot;
    }
    dot = dot.clamp(0.0, 1.0);
    if dot > SLERP_NLERP_DOT_THRESHOLD {
        let s0 = 1.0 - t;
        let s1 = t;
        return Quaternion::from_raw(
            s0 * q0.w + s1 * q1.w,
            s0 * q0.x + s1 * q1.x,
            s0 * q0.y + s1 * q1.y,
            s0 * q0.z + s1 * q1.z,
        );
    }
    let theta = dot.acos();
    let sin_theta = theta.sin();
    let w0 = ((1.0 - t) * theta).sin() / sin_theta;
    let w1 = (t * theta).sin() / sin_theta;
    Quaternion::from_raw(
        w0 * q0.w + w1 * q1.w,
        w0 * q0.x + w1 * q1.x,
        w0 * q0.y + w1 * q1.y,
        w0 * q0.z + w1 * q1.z,
    )
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlewRateStepResult {
    pub pose: Quaternion,
    pub requested_angle_deg: f64,
    pub applied_angle_deg: f64,
    pub clamped: bool,
}

pub fn apply_angular_slew_rate_limit(
    current: Quaternion,
    target: Quaternion,
    dt_sec: f64,
    max_angular_speed_deg_per_sec: f64,
) -> Result<SlewRateStepResult, SpecError> {
    if !dt_sec.is_finite() || dt_sec <= 0.0 {
        return Err(SpecError::InvalidDeltaTime);
    }
    if !max_angular_speed_deg_per_sec.is_finite() || max_angular_speed_deg_per_sec <= 0.0 {
        return Err(SpecError::InvalidAngularSpeedLimit);
    }
    let q_curr = current.normalize()?;
    let q_target = target.normalize()?;
    let delta_rad = q_curr.angular_distance_rad(q_target)?;
    let requested_angle_deg = delta_rad.to_degrees();
    let max_step_rad = max_angular_speed_deg_per_sec.to_radians() * dt_sec;
    if delta_rad <= max_step_rad || delta_rad <= EPSILON {
        let aligned = if q_curr.dot(q_target)? < 0.0 {
            q_target.negate()
        } else {
            q_target
        };
        return Ok(SlewRateStepResult {
            pose: aligned,
            requested_angle_deg,
            applied_angle_deg: requested_angle_deg,
            clamped: false,
        });
    }
    let ratio = (max_step_rad / delta_rad).clamp(0.0, 1.0);
    let limited = shortest_arc_slerp(q_curr, q_target, ratio)?;
    let applied_angle_deg = q_curr.angular_distance_deg(limited)?;
    Ok(SlewRateStepResult {
        pose: limited,
        requested_angle_deg,
        applied_angle_deg,
        clamped: true,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TareCalibration {
    reference_pose: Quaternion,
    reference_inverse: Quaternion,
}

impl TareCalibration {
    pub fn identity() -> Self {
        let id = Quaternion::identity();
        Self {
            reference_pose: id,
            reference_inverse: id,
        }
    }

    pub fn from_reference(raw_pose: Quaternion) -> Result<Self, SpecError> {
        let unit = raw_pose.normalize()?;
        let inv = unit.conjugate()?;
        Ok(Self {
            reference_pose: unit,
            reference_inverse: inv,
        })
    }

    pub fn tare(&mut self, raw_pose: Quaternion) -> Result<(), SpecError> {
        let unit = raw_pose.normalize()?;
        self.reference_pose = unit;
        self.reference_inverse = unit.conjugate()?;
        Ok(())
    }

    pub fn reference_pose(&self) -> Quaternion {
        self.reference_pose
    }

    pub fn apply(&self, raw_pose: Quaternion) -> Result<Quaternion, SpecError> {
        let unit = raw_pose.normalize()?;
        self.reference_inverse.mul(unit)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadMotionState {
    Stationary,
    ActiveTurn,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoRecenterDriftConfig {
    pub stationary_speed_threshold_deg_per_sec: f64,
    pub max_drift_capture_deg: f64,
    pub drift_time_constant_sec: f64,
    pub max_recenter_rate_deg_per_sec: f64,
}

impl AutoRecenterDriftConfig {
    pub fn new(
        stationary_speed_threshold_deg_per_sec: f64,
        max_drift_capture_deg: f64,
        drift_time_constant_sec: f64,
        max_recenter_rate_deg_per_sec: f64,
    ) -> Result<Self, SpecError> {
        if !stationary_speed_threshold_deg_per_sec.is_finite()
            || stationary_speed_threshold_deg_per_sec <= 0.0
            || !max_drift_capture_deg.is_finite()
            || max_drift_capture_deg <= 0.0
            || !drift_time_constant_sec.is_finite()
            || drift_time_constant_sec <= 0.0
            || !max_recenter_rate_deg_per_sec.is_finite()
            || max_recenter_rate_deg_per_sec <= 0.0
        {
            return Err(SpecError::InvalidDriftConfig);
        }
        Ok(Self {
            stationary_speed_threshold_deg_per_sec,
            max_drift_capture_deg,
            drift_time_constant_sec,
            max_recenter_rate_deg_per_sec,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftFilterOutput {
    pub calibrated_pose: Quaternion,
    pub motion_state: HeadMotionState,
    pub angular_speed_deg_per_sec: f64,
    pub drift_correction_applied_deg: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoRecenterDriftFilter {
    config: AutoRecenterDriftConfig,
    tare: TareCalibration,
    last_raw_pose: Option<Quaternion>,
}

impl AutoRecenterDriftFilter {
    pub fn new(config: AutoRecenterDriftConfig, tare: TareCalibration) -> Self {
        Self {
            config,
            tare,
            last_raw_pose: None,
        }
    }

    pub fn tare_calibration(&self) -> TareCalibration {
        self.tare
    }

    pub fn recenter_now(&mut self, raw_pose: Quaternion) -> Result<(), SpecError> {
        self.tare.tare(raw_pose)?;
        self.last_raw_pose = Some(raw_pose.normalize()?);
        Ok(())
    }

    pub fn update(
        &mut self,
        raw_pose: Quaternion,
        dt_sec: f64,
    ) -> Result<DriftFilterOutput, SpecError> {
        if !dt_sec.is_finite() || dt_sec <= 0.0 {
            return Err(SpecError::InvalidDeltaTime);
        }
        let raw_unit = raw_pose.normalize()?;
        let angular_speed_deg_per_sec = match self.last_raw_pose {
            Some(prev) => prev.angular_distance_deg(raw_unit)? / dt_sec,
            None => 0.0,
        };
        let offset_deg = self.tare.reference_pose().angular_distance_deg(raw_unit)?;
        let is_stationary = angular_speed_deg_per_sec
            <= self.config.stationary_speed_threshold_deg_per_sec
            && offset_deg <= self.config.max_drift_capture_deg;
        let mut drift_correction_applied_deg = 0.0;
        let motion_state = if is_stationary {
            if offset_deg > EPSILON {
                let alpha =
                    (1.0 - (-dt_sec / self.config.drift_time_constant_sec).exp()).clamp(0.0, 1.0);
                let exp_step_deg = offset_deg * alpha;
                let max_step_deg = self.config.max_recenter_rate_deg_per_sec * dt_sec;
                let step_deg = exp_step_deg.min(max_step_deg);
                let ratio = (step_deg / offset_deg).clamp(0.0, 1.0);
                let updated_ref = shortest_arc_slerp(self.tare.reference_pose(), raw_unit, ratio)?;
                drift_correction_applied_deg = self
                    .tare
                    .reference_pose()
                    .angular_distance_deg(updated_ref)?;
                self.tare.tare(updated_ref)?;
            }
            HeadMotionState::Stationary
        } else {
            HeadMotionState::ActiveTurn
        };
        self.last_raw_pose = Some(raw_unit);
        let calibrated_pose = self.tare.apply(raw_unit)?;
        Ok(DriftFilterOutput {
            calibrated_pose,
            motion_state,
            angular_speed_deg_per_sec,
            drift_correction_applied_deg,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LatencyExtrapolationConfig {
    pub lookahead_ms: f64,
    pub max_extrapolation_angle_deg: f64,
}

impl LatencyExtrapolationConfig {
    pub fn new(lookahead_ms: f64, max_extrapolation_angle_deg: f64) -> Result<Self, SpecError> {
        if !lookahead_ms.is_finite()
            || !(MIN_EXTRAPOLATION_MS..=MAX_EXTRAPOLATION_MS).contains(&lookahead_ms)
        {
            return Err(SpecError::InvalidExtrapolationLatency);
        }
        if !max_extrapolation_angle_deg.is_finite() || max_extrapolation_angle_deg <= 0.0 {
            return Err(SpecError::InvalidExtrapolationAngleLimit);
        }
        Ok(Self {
            lookahead_ms,
            max_extrapolation_angle_deg,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtrapolationResult {
    pub predicted_pose: Quaternion,
    pub angular_velocity_deg_per_sec: f64,
    pub extrapolated_angle_deg: f64,
    pub clamped: bool,
}

pub fn extrapolate_head_pose(
    previous_pose: Quaternion,
    current_pose: Quaternion,
    dt_sec: f64,
    config: LatencyExtrapolationConfig,
) -> Result<ExtrapolationResult, SpecError> {
    if !dt_sec.is_finite() || dt_sec <= 0.0 {
        return Err(SpecError::InvalidDeltaTime);
    }
    let q_prev = previous_pose.normalize()?;
    let q_curr = current_pose.normalize()?;
    let mut delta = q_curr.mul(q_prev.conjugate()?)?;
    if delta.w < 0.0 {
        delta = delta.negate();
    }
    let angle_rad = 2.0 * delta.w.clamp(-1.0, 1.0).acos();
    if angle_rad <= EPSILON {
        return Ok(ExtrapolationResult {
            predicted_pose: q_curr,
            angular_velocity_deg_per_sec: 0.0,
            extrapolated_angle_deg: 0.0,
            clamped: false,
        });
    }
    let vec_part = Vec3::new(delta.x, delta.y, delta.z)?;
    let axis = vec_part.normalize()?;
    let omega_rad_per_sec = angle_rad / dt_sec;
    let raw_extrap_rad = omega_rad_per_sec * (config.lookahead_ms * 1e-3);
    let max_extrap_rad = config.max_extrapolation_angle_deg.to_radians();
    let (extrap_rad, clamped) = if raw_extrap_rad > max_extrap_rad {
        (max_extrap_rad, true)
    } else {
        (raw_extrap_rad, false)
    };
    let delta_pred = Quaternion::from_axis_angle(axis, extrap_rad)?;
    let predicted_pose = delta_pred.mul(q_curr)?;
    Ok(ExtrapolationResult {
        predicted_pose,
        angular_velocity_deg_per_sec: omega_rad_per_sec.to_degrees(),
        extrapolated_angle_deg: extrap_rad.to_degrees(),
        clamped,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralSphericalCoords {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance: f64,
}

impl BinauralSphericalCoords {
    pub fn to_unit_direction(&self) -> Result<Vec3, SpecError> {
        if !self.azimuth_deg.is_finite() || !self.elevation_deg.is_finite() {
            return Err(SpecError::NonFiniteAngle);
        }
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        Vec3::new(cos_el * az.sin(), el.sin(), -cos_el * az.cos())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadLocalSourceProjection {
    pub head_local_vector: Vec3,
    pub spherical: BinauralSphericalCoords,
    pub norm_invariance_error: f64,
}

pub fn world_to_head_local(
    source_world: Vec3,
    listener_world: Vec3,
    head_pose: Quaternion,
) -> Result<HeadLocalSourceProjection, SpecError> {
    let rel_world = source_world.sub(listener_world)?;
    let world_norm = rel_world.norm();
    let head_inv = head_pose.normalize()?.conjugate()?;
    let head_local_vector = head_inv.rotate_vec3(rel_world)?;
    let local_norm = head_local_vector.norm();
    let norm_invariance_error = (local_norm - world_norm).abs();
    let (azimuth_deg, elevation_deg) = if local_norm <= EPSILON {
        (0.0, 0.0)
    } else {
        let forward = -head_local_vector.z;
        let right = head_local_vector.x;
        let up = head_local_vector.y;
        let horiz = (right * right + forward * forward).sqrt();
        (
            right.atan2(forward).to_degrees(),
            up.atan2(horiz).to_degrees(),
        )
    };
    Ok(HeadLocalSourceProjection {
        head_local_vector,
        spherical: BinauralSphericalCoords {
            azimuth_deg,
            elevation_deg,
            distance: local_norm,
        },
        norm_invariance_error,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImuPoseSample {
    pub timestamp_ms: f64,
    pub raw_pose: Quaternion,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadTrackingPipelineConfig {
    pub drift: AutoRecenterDriftConfig,
    pub extrapolation: LatencyExtrapolationConfig,
    pub max_angular_slew_deg_per_sec: f64,
    pub listener_world: Vec3,
}

impl HeadTrackingPipelineConfig {
    pub fn new(
        drift: AutoRecenterDriftConfig,
        extrapolation: LatencyExtrapolationConfig,
        max_angular_slew_deg_per_sec: f64,
        listener_world: Vec3,
    ) -> Result<Self, SpecError> {
        if !max_angular_slew_deg_per_sec.is_finite() || max_angular_slew_deg_per_sec <= 0.0 {
            return Err(SpecError::InvalidAngularSpeedLimit);
        }
        listener_world.validate()?;
        Ok(Self {
            drift,
            extrapolation,
            max_angular_slew_deg_per_sec,
            listener_world,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadTrackingFrameOutput {
    pub timestamp_ms: f64,
    pub calibrated_pose: Quaternion,
    pub predicted_pose: Quaternion,
    pub smoothed_pose: Quaternion,
    pub motion_state: HeadMotionState,
    pub slew_clamped: bool,
    pub source_projections: BTreeMap<String, HeadLocalSourceProjection>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrajectoryEvaluationReport {
    pub frames: Vec<HeadTrackingFrameOutput>,
    pub source_names: BTreeSet<String>,
    pub max_norm_invariance_error: f64,
    pub max_orthogonality_error: f64,
    pub slew_clamped_frames: usize,
    pub stationary_frames: usize,
    pub active_turn_frames: usize,
    pub digest_fnv1a64: u64,
}

pub fn evaluate_head_tracking_trajectory(
    samples: &[ImuPoseSample],
    sources_world: &BTreeMap<String, Vec3>,
    config: &HeadTrackingPipelineConfig,
    initial_tare: Option<Quaternion>,
) -> Result<TrajectoryEvaluationReport, SpecError> {
    if samples.is_empty() {
        return Err(SpecError::EmptySequence);
    }
    if sources_world.is_empty() {
        return Err(SpecError::EmptySourceMap);
    }
    let mut source_names = BTreeSet::new();
    for (name, pos) in sources_world {
        if name.trim().is_empty() {
            return Err(SpecError::InvalidSourceName);
        }
        pos.validate()?;
        source_names.insert(name.clone());
    }
    for (idx, sample) in samples.iter().enumerate() {
        if !sample.timestamp_ms.is_finite() {
            return Err(SpecError::NonMonotonicTimestamp);
        }
        sample.raw_pose.normalize()?;
        if idx > 0 && sample.timestamp_ms <= samples[idx - 1].timestamp_ms {
            return Err(SpecError::NonMonotonicTimestamp);
        }
    }

    let tare = match initial_tare {
        Some(q) => TareCalibration::from_reference(q)?,
        None => TareCalibration::from_reference(samples[0].raw_pose)?,
    };
    let mut drift_filter = AutoRecenterDriftFilter::new(config.drift, tare);

    let mut frames = Vec::with_capacity(samples.len());
    let mut prev_calibrated: Option<Quaternion> = None;
    let mut prev_smoothed: Option<Quaternion> = None;
    let mut prev_timestamp_ms: Option<f64> = None;
    let mut max_norm_invariance_error = 0.0_f64;
    let mut max_orthogonality_error = 0.0_f64;
    let mut slew_clamped_frames = 0_usize;
    let mut stationary_frames = 0_usize;
    let mut active_turn_frames = 0_usize;

    for sample in samples {
        let dt_sec = match prev_timestamp_ms {
            Some(prev_ms) => (sample.timestamp_ms - prev_ms) * 1e-3,
            None => 0.01,
        };
        let drift_out = drift_filter.update(sample.raw_pose, dt_sec)?;
        match drift_out.motion_state {
            HeadMotionState::Stationary => stationary_frames += 1,
            HeadMotionState::ActiveTurn => active_turn_frames += 1,
        }

        let predicted_pose = match prev_calibrated {
            Some(prev_cal) => {
                extrapolate_head_pose(
                    prev_cal,
                    drift_out.calibrated_pose,
                    dt_sec,
                    config.extrapolation,
                )?
                .predicted_pose
            }
            None => drift_out.calibrated_pose,
        };

        let (smoothed_pose, slew_clamped) = match prev_smoothed {
            Some(prev_sm) => {
                let step = apply_angular_slew_rate_limit(
                    prev_sm,
                    predicted_pose,
                    dt_sec,
                    config.max_angular_slew_deg_per_sec,
                )?;
                (step.pose, step.clamped)
            }
            None => (predicted_pose, false),
        };
        if slew_clamped {
            slew_clamped_frames += 1;
        }

        let ortho_err = smoothed_pose.to_rotation_matrix()?.orthogonality_error();
        if ortho_err > max_orthogonality_error {
            max_orthogonality_error = ortho_err;
        }

        let mut source_projections = BTreeMap::new();
        for (name, pos) in sources_world {
            let proj = world_to_head_local(*pos, config.listener_world, smoothed_pose)?;
            if proj.norm_invariance_error > max_norm_invariance_error {
                max_norm_invariance_error = proj.norm_invariance_error;
            }
            source_projections.insert(name.clone(), proj);
        }

        frames.push(HeadTrackingFrameOutput {
            timestamp_ms: sample.timestamp_ms,
            calibrated_pose: drift_out.calibrated_pose,
            predicted_pose,
            smoothed_pose,
            motion_state: drift_out.motion_state,
            slew_clamped,
            source_projections,
        });

        prev_calibrated = Some(drift_out.calibrated_pose);
        prev_smoothed = Some(smoothed_pose);
        prev_timestamp_ms = Some(sample.timestamp_ms);
    }

    let digest_fnv1a64 = compute_trajectory_digest_fnv1a64(&frames)?;
    Ok(TrajectoryEvaluationReport {
        frames,
        source_names,
        max_norm_invariance_error,
        max_orthogonality_error,
        slew_clamped_frames,
        stationary_frames,
        active_turn_frames,
        digest_fnv1a64,
    })
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_update_quantized_f64(hash: &mut u64, value: f64) {
    let cleaned = if value.abs() < 1e-12 { 0.0 } else { value };
    let scaled = (cleaned * 1_000_000.0).round() as i64;
    fnv1a_update(hash, &scaled.to_le_bytes());
}

pub fn compute_trajectory_digest_fnv1a64(
    frames: &[HeadTrackingFrameOutput],
) -> Result<u64, SpecError> {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update(&mut hash, &(frames.len() as u64).to_le_bytes());
    for frame in frames {
        fnv1a_update_quantized_f64(&mut hash, frame.timestamp_ms);
        let q = frame.smoothed_pose.canonical_hemisphere()?;
        fnv1a_update_quantized_f64(&mut hash, q.w);
        fnv1a_update_quantized_f64(&mut hash, q.x);
        fnv1a_update_quantized_f64(&mut hash, q.y);
        fnv1a_update_quantized_f64(&mut hash, q.z);
        let state_tag: u8 = match frame.motion_state {
            HeadMotionState::Stationary => 1,
            HeadMotionState::ActiveTurn => 2,
        };
        fnv1a_update(&mut hash, &[state_tag, u8::from(frame.slew_clamped)]);
        for (name, proj) in &frame.source_projections {
            fnv1a_update(&mut hash, name.as_bytes());
            fnv1a_update(&mut hash, &[0xff]);
            fnv1a_update_quantized_f64(&mut hash, proj.spherical.azimuth_deg);
            fnv1a_update_quantized_f64(&mut hash, proj.spherical.elevation_deg);
            fnv1a_update_quantized_f64(&mut hash, proj.spherical.distance);
        }
    }
    Ok(hash)
}

#[cfg(test)]
mod tests;
