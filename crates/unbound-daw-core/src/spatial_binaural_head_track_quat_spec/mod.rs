use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const NORM_EPSILON: f64 = 1e-12;
const SLERP_LINEAR_THRESHOLD: f64 = 0.9995;
const GIMBAL_SIN_THRESHOLD: f64 = 0.999_999;

#[derive(Debug, Clone, PartialEq)]
pub enum HeadTrackQuatError {
    NonFiniteComponent,
    DegenerateNorm,
    InvalidInterpolationParam,
    InvalidSampleTimestamp,
    InvalidDriftThreshold,
    InvalidCalibrationPose,
    MissingCalibrationPose,
    InvalidAngleLimit,
}

impl fmt::Display for HeadTrackQuatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteComponent => write!(f, "四元数或欧拉角分量必须为有限实数"),
            Self::DegenerateNorm => write!(f, "四元数范数过小或为零，无法归一化"),
            Self::InvalidInterpolationParam => {
                write!(f, "插值参数 t 必须为有限实数且位于 [0.0, 1.0] 范围内")
            }
            Self::InvalidSampleTimestamp => write!(f, "采样时间戳必须为有限实数且单调非递减"),
            Self::InvalidDriftThreshold => write!(f, "零点漂移阈值必须为有限实数且大于 0"),
            Self::InvalidCalibrationPose => write!(f, "零点校准基准姿态名称不能为空"),
            Self::MissingCalibrationPose => write!(f, "未找到指定的零点校准基准姿态"),
            Self::InvalidAngleLimit => {
                write!(f, "姿态角限幅范围必须为有限实数且满足下界不大于上界")
            }
        }
    }
}

impl std::error::Error for HeadTrackQuatError {}

fn wrap_deg_180(angle_deg: f64) -> f64 {
    let mut wrapped = (angle_deg + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped <= -180.0 {
        wrapped += 360.0;
    }
    if wrapped == -0.0 { 0.0 } else { wrapped }
}

fn validate_limit(limit: (f64, f64)) -> Result<(), HeadTrackQuatError> {
    if !limit.0.is_finite() || !limit.1.is_finite() || limit.0 > limit.1 {
        return Err(HeadTrackQuatError::InvalidAngleLimit);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesRad {
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
}

impl EulerAnglesRad {
    pub fn new(yaw_rad: f64, pitch_rad: f64, roll_rad: f64) -> Result<Self, HeadTrackQuatError> {
        if !yaw_rad.is_finite() || !pitch_rad.is_finite() || !roll_rad.is_finite() {
            return Err(HeadTrackQuatError::NonFiniteComponent);
        }
        Ok(Self {
            yaw_rad,
            pitch_rad,
            roll_rad,
        })
    }

    pub fn to_degrees(&self) -> Result<EulerAnglesDeg, HeadTrackQuatError> {
        EulerAnglesDeg::new(
            self.yaw_rad.to_degrees(),
            self.pitch_rad.to_degrees(),
            self.roll_rad.to_degrees(),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesDeg {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
}

impl EulerAnglesDeg {
    pub fn new(yaw_deg: f64, pitch_deg: f64, roll_deg: f64) -> Result<Self, HeadTrackQuatError> {
        if !yaw_deg.is_finite() || !pitch_deg.is_finite() || !roll_deg.is_finite() {
            return Err(HeadTrackQuatError::NonFiniteComponent);
        }
        Ok(Self {
            yaw_deg,
            pitch_deg,
            roll_deg,
        })
    }

    pub fn normalized(&self) -> Result<Self, HeadTrackQuatError> {
        let valid = Self::new(self.yaw_deg, self.pitch_deg, self.roll_deg)?;
        let pitch_wrapped = wrap_deg_180(valid.pitch_deg);
        if pitch_wrapped > 90.0 {
            return Ok(Self {
                yaw_deg: wrap_deg_180(valid.yaw_deg + 180.0),
                pitch_deg: 180.0 - pitch_wrapped,
                roll_deg: wrap_deg_180(valid.roll_deg + 180.0),
            });
        }
        if pitch_wrapped < -90.0 {
            return Ok(Self {
                yaw_deg: wrap_deg_180(valid.yaw_deg + 180.0),
                pitch_deg: -180.0 - pitch_wrapped,
                roll_deg: wrap_deg_180(valid.roll_deg + 180.0),
            });
        }
        Ok(Self {
            yaw_deg: wrap_deg_180(valid.yaw_deg),
            pitch_deg: pitch_wrapped,
            roll_deg: wrap_deg_180(valid.roll_deg),
        })
    }

    pub fn clamp_limits(
        &self,
        yaw_limit_deg: (f64, f64),
        pitch_limit_deg: (f64, f64),
        roll_limit_deg: (f64, f64),
    ) -> Result<Self, HeadTrackQuatError> {
        validate_limit(yaw_limit_deg)?;
        validate_limit(pitch_limit_deg)?;
        validate_limit(roll_limit_deg)?;
        let norm = self.normalized()?;
        Ok(Self {
            yaw_deg: norm.yaw_deg.clamp(yaw_limit_deg.0, yaw_limit_deg.1),
            pitch_deg: norm.pitch_deg.clamp(pitch_limit_deg.0, pitch_limit_deg.1),
            roll_deg: norm.roll_deg.clamp(roll_limit_deg.0, roll_limit_deg.1),
        })
    }

    pub fn to_radians(&self) -> Result<EulerAnglesRad, HeadTrackQuatError> {
        let valid = Self::new(self.yaw_deg, self.pitch_deg, self.roll_deg)?;
        EulerAnglesRad::new(
            valid.yaw_deg.to_radians(),
            valid.pitch_deg.to_radians(),
            valid.roll_deg.to_radians(),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadQuaternion {
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl HeadQuaternion {
    pub fn identity() -> Self {
        Self {
            w: 1.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn new(w: f64, x: f64, y: f64, z: f64) -> Result<Self, HeadTrackQuatError> {
        if !w.is_finite() || !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err(HeadTrackQuatError::NonFiniteComponent);
        }
        Ok(Self { w, x, y, z })
    }

    pub fn from_euler_ypr_deg(euler: EulerAnglesDeg) -> Result<Self, HeadTrackQuatError> {
        let rad = euler.normalized()?.to_radians()?;
        let (sy, cy) = (rad.yaw_rad * 0.5).sin_cos();
        let (sp, cp) = (rad.pitch_rad * 0.5).sin_cos();
        let (sr, cr) = (rad.roll_rad * 0.5).sin_cos();
        let q = Self::new(
            cy * cp * cr + sy * sp * sr,
            cy * sp * cr + sy * cp * sr,
            sy * cp * cr - cy * sp * sr,
            cy * cp * sr - sy * sp * cr,
        )?;
        q.canonicalized()
    }

    pub fn to_euler_ypr_deg(&self) -> Result<EulerAnglesDeg, HeadTrackQuatError> {
        let q = self.normalized()?;
        let sin_pitch = (2.0 * (q.w * q.x - q.y * q.z)).clamp(-1.0, 1.0);
        if sin_pitch.abs() >= GIMBAL_SIN_THRESHOLD {
            let pitch = (core::f64::consts::FRAC_PI_2).copysign(sin_pitch);
            let yaw = 2.0 * q.y.atan2(q.w);
            return EulerAnglesRad::new(yaw, pitch, 0.0)?
                .to_degrees()?
                .normalized();
        }
        let pitch = sin_pitch.asin();
        let yaw = (2.0 * (q.w * q.y + q.x * q.z)).atan2(1.0 - 2.0 * (q.x * q.x + q.y * q.y));
        let roll = (2.0 * (q.w * q.z + q.x * q.y)).atan2(1.0 - 2.0 * (q.x * q.x + q.z * q.z));
        EulerAnglesRad::new(yaw, pitch, roll)?
            .to_degrees()?
            .normalized()
    }

    pub fn norm_sq(&self) -> f64 {
        self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z
    }

    pub fn norm(&self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn normalized(&self) -> Result<Self, HeadTrackQuatError> {
        let valid = Self::new(self.w, self.x, self.y, self.z)?;
        let n = valid.norm();
        if !n.is_finite() || n <= NORM_EPSILON {
            return Err(HeadTrackQuatError::DegenerateNorm);
        }
        Self::new(valid.w / n, valid.x / n, valid.y / n, valid.z / n)
    }

    pub fn canonicalized(&self) -> Result<Self, HeadTrackQuatError> {
        let n = self.normalized()?;
        if n.w < 0.0 {
            return Self::new(-n.w, -n.x, -n.y, -n.z);
        }
        Ok(n)
    }

    pub fn conjugate(&self) -> Self {
        Self {
            w: self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }

    pub fn inverse(&self) -> Result<Self, HeadTrackQuatError> {
        let valid = Self::new(self.w, self.x, self.y, self.z)?;
        let nsq = valid.norm_sq();
        if !nsq.is_finite() || nsq <= NORM_EPSILON * NORM_EPSILON {
            return Err(HeadTrackQuatError::DegenerateNorm);
        }
        Self::new(
            valid.w / nsq,
            -valid.x / nsq,
            -valid.y / nsq,
            -valid.z / nsq,
        )
    }

    pub fn dot(&self, other: &Self) -> f64 {
        self.w * other.w + self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn mul(&self, rhs: &Self) -> Result<Self, HeadTrackQuatError> {
        let a = Self::new(self.w, self.x, self.y, self.z)?;
        let b = Self::new(rhs.w, rhs.x, rhs.y, rhs.z)?;
        Self::new(
            a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
            a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
            a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
            a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
        )
    }

    pub fn angular_distance_deg(&self, other: &Self) -> Result<f64, HeadTrackQuatError> {
        let a = self.normalized()?;
        let b = other.normalized()?;
        let dot_abs = a.dot(&b).abs().clamp(0.0, 1.0);
        let rad = 2.0 * dot_abs.acos();
        Ok(rad.to_degrees())
    }

    pub fn rotate_vector(&self, v: [f64; 3]) -> Result<[f64; 3], HeadTrackQuatError> {
        if !v[0].is_finite() || !v[1].is_finite() || !v[2].is_finite() {
            return Err(HeadTrackQuatError::NonFiniteComponent);
        }
        let q = self.normalized()?;
        let p = Self::new(0.0, v[0], v[1], v[2])?;
        let r = q.mul(&p)?.mul(&q.conjugate())?;
        Ok([r.x, r.y, r.z])
    }

    pub fn slerp(&self, target: &Self, t: f64) -> Result<Self, HeadTrackQuatError> {
        self.slerp_with_options(target, t, true)
    }

    pub fn slerp_with_options(
        &self,
        target: &Self,
        t: f64,
        shortest_path: bool,
    ) -> Result<Self, HeadTrackQuatError> {
        if !t.is_finite() || !(0.0..=1.0).contains(&t) {
            return Err(HeadTrackQuatError::InvalidInterpolationParam);
        }
        let q0 = self.normalized()?;
        let mut q1 = target.normalized()?;
        let mut cos_theta = q0.dot(&q1);
        if shortest_path && cos_theta < 0.0 {
            q1 = Self::new(-q1.w, -q1.x, -q1.y, -q1.z)?;
            cos_theta = -cos_theta;
        }
        cos_theta = cos_theta.clamp(-1.0, 1.0);
        if cos_theta > SLERP_LINEAR_THRESHOLD {
            let blended = Self::new(
                q0.w + (q1.w - q0.w) * t,
                q0.x + (q1.x - q0.x) * t,
                q0.y + (q1.y - q0.y) * t,
                q0.z + (q1.z - q0.z) * t,
            )?;
            return blended.canonicalized();
        }
        let theta = cos_theta.acos();
        let sin_theta = theta.sin();
        if sin_theta.abs() <= NORM_EPSILON {
            return q0.canonicalized();
        }
        let w0 = ((1.0 - t) * theta).sin() / sin_theta;
        let w1 = (t * theta).sin() / sin_theta;
        let blended = Self::new(
            q0.w * w0 + q1.w * w1,
            q0.x * w0 + q1.x * w1,
            q0.y * w0 + q1.y * w1,
            q0.z * w0 + q1.z * w1,
        )?;
        blended.canonicalized()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZeroPointCalibration {
    pub profile_name: String,
    pub reference_quat: HeadQuaternion,
    pub drift_threshold_deg: f64,
}

impl ZeroPointCalibration {
    pub fn new(
        profile_name: &str,
        reference_quat: HeadQuaternion,
        drift_threshold_deg: f64,
    ) -> Result<Self, HeadTrackQuatError> {
        let trimmed = profile_name.trim();
        if trimmed.is_empty() {
            return Err(HeadTrackQuatError::InvalidCalibrationPose);
        }
        if !drift_threshold_deg.is_finite() || drift_threshold_deg <= 0.0 {
            return Err(HeadTrackQuatError::InvalidDriftThreshold);
        }
        Ok(Self {
            profile_name: trimmed.to_string(),
            reference_quat: reference_quat.canonicalized()?,
            drift_threshold_deg,
        })
    }

    pub fn apply(&self, raw: &HeadQuaternion) -> Result<HeadQuaternion, HeadTrackQuatError> {
        let inv_ref = self.reference_quat.inverse()?;
        let normalized_raw = raw.normalized()?;
        inv_ref.mul(&normalized_raw)?.canonicalized()
    }

    pub fn drift_deg(&self, sample: &HeadQuaternion) -> Result<f64, HeadTrackQuatError> {
        self.reference_quat.angular_distance_deg(sample)
    }

    pub fn needs_recalibration(&self, sample: &HeadQuaternion) -> Result<bool, HeadTrackQuatError> {
        Ok(self.drift_deg(sample)? > self.drift_threshold_deg)
    }

    pub fn recalibrate(&mut self, new_reference: HeadQuaternion) -> Result<(), HeadTrackQuatError> {
        self.reference_quat = new_reference.canonicalized()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadPoseSample {
    pub timestamp_ms: f64,
    pub raw_quat: HeadQuaternion,
}

impl HeadPoseSample {
    pub fn new(timestamp_ms: f64, raw_quat: HeadQuaternion) -> Result<Self, HeadTrackQuatError> {
        if !timestamp_ms.is_finite() {
            return Err(HeadTrackQuatError::InvalidSampleTimestamp);
        }
        Ok(Self {
            timestamp_ms,
            raw_quat: raw_quat.canonicalized()?,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct HeadTrackCalibrationRegistry {
    profiles: BTreeMap<String, ZeroPointCalibration>,
}

impl HeadTrackCalibrationRegistry {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
        }
    }

    pub fn register_profile(
        &mut self,
        calibration: ZeroPointCalibration,
    ) -> Result<(), HeadTrackQuatError> {
        if calibration.profile_name.trim().is_empty() {
            return Err(HeadTrackQuatError::InvalidCalibrationPose);
        }
        self.profiles
            .insert(calibration.profile_name.clone(), calibration);
        Ok(())
    }

    pub fn get_profile(&self, name: &str) -> Result<&ZeroPointCalibration, HeadTrackQuatError> {
        self.profiles
            .get(name.trim())
            .ok_or(HeadTrackQuatError::MissingCalibrationPose)
    }

    pub fn remove_profile(
        &mut self,
        name: &str,
    ) -> Result<ZeroPointCalibration, HeadTrackQuatError> {
        self.profiles
            .remove(name.trim())
            .ok_or(HeadTrackQuatError::MissingCalibrationPose)
    }

    pub fn profile_names(&self) -> BTreeSet<String> {
        self.profiles.keys().cloned().collect()
    }

    pub fn apply_profile(
        &self,
        name: &str,
        raw: &HeadQuaternion,
    ) -> Result<HeadQuaternion, HeadTrackQuatError> {
        let profile = self.get_profile(name)?;
        profile.apply(raw)
    }

    pub fn interpolate_track(
        &self,
        name: &str,
        from: &HeadPoseSample,
        to: &HeadPoseSample,
        query_time_ms: f64,
    ) -> Result<HeadQuaternion, HeadTrackQuatError> {
        if !from.timestamp_ms.is_finite()
            || !to.timestamp_ms.is_finite()
            || !query_time_ms.is_finite()
            || to.timestamp_ms < from.timestamp_ms
            || query_time_ms < from.timestamp_ms
            || query_time_ms > to.timestamp_ms
        {
            return Err(HeadTrackQuatError::InvalidSampleTimestamp);
        }
        let cal_from = self.apply_profile(name, &from.raw_quat)?;
        let span = to.timestamp_ms - from.timestamp_ms;
        if span <= NORM_EPSILON {
            return Ok(cal_from);
        }
        let cal_to = self.apply_profile(name, &to.raw_quat)?;
        let t = (query_time_ms - from.timestamp_ms) / span;
        cal_from.slerp(&cal_to, t)
    }

    pub fn recenter_average(
        &mut self,
        name: &str,
        samples: &[HeadQuaternion],
    ) -> Result<HeadQuaternion, HeadTrackQuatError> {
        if samples.is_empty() {
            return Err(HeadTrackQuatError::DegenerateNorm);
        }
        let profile = self
            .profiles
            .get_mut(name.trim())
            .ok_or(HeadTrackQuatError::MissingCalibrationPose)?;
        let mut acc = samples[0].canonicalized()?;
        for (idx, sample) in samples.iter().enumerate().skip(1) {
            let weight = 1.0 / ((idx + 1) as f64);
            acc = acc.slerp(sample, weight)?;
        }
        profile.recalibrate(acc)?;
        Ok(acc)
    }
}

#[cfg(test)]
mod tests;
