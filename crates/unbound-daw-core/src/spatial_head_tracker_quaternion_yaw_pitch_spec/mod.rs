use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub enum HeadTrackerSpecError {
    NonFiniteComponent {
        field: &'static str,
        value: f64,
    },
    NearZeroNorm {
        norm: f64,
        min_norm: f64,
    },
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidThresholdOrder {
        enter_deg: f64,
        exit_deg: f64,
    },
    EmptySequence,
    UnknownProfileId {
        id: String,
    },
    DuplicateChannelId {
        channel: String,
    },
}

impl fmt::Display for HeadTrackerSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteComponent { field, value } => {
                write!(f, "字段 {field} 包含非有限浮点数值: {value}")
            }
            Self::NearZeroNorm { norm, min_norm } => {
                write!(f, "四元数或向量模长过小: {norm}，小于最小阈值 {min_norm}")
            }
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "字段 {field} 超出允许范围 [{min}, {max}]，当前值: {value}"
                )
            }
            Self::InvalidThresholdOrder {
                enter_deg,
                exit_deg,
            } => {
                write!(
                    f,
                    "万向锁进入阈值 {enter_deg} 度必须大于退出阈值 {exit_deg} 度"
                )
            }
            Self::EmptySequence => {
                write!(f, "输入姿态序列不能为空")
            }
            Self::UnknownProfileId { id } => {
                write!(f, "未找到指定的头部追踪规范配置: {id}")
            }
            Self::DuplicateChannelId { channel } => {
                write!(f, "存在重复的声道标识: {channel}")
            }
        }
    }
}

impl std::error::Error for HeadTrackerSpecError {}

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

    pub fn new(w: f64, x: f64, y: f64, z: f64) -> Result<Self, HeadTrackerSpecError> {
        ensure_finite("w", w)?;
        ensure_finite("x", x)?;
        ensure_finite("y", y)?;
        ensure_finite("z", z)?;
        Ok(Self { w, x, y, z })
    }

    pub fn is_finite(&self) -> bool {
        self.w.is_finite() && self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn norm_squared(&self) -> f64 {
        self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z
    }

    pub fn norm(&self) -> f64 {
        self.norm_squared().sqrt()
    }

    pub fn conjugate(&self) -> Self {
        Self {
            w: self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }

    pub fn canonicalize_hemisphere(&self) -> Self {
        let should_flip = if self.w != 0.0 {
            self.w < 0.0
        } else if self.x != 0.0 {
            self.x < 0.0
        } else if self.y != 0.0 {
            self.y < 0.0
        } else {
            self.z < 0.0
        };
        if should_flip {
            Self {
                w: -self.w,
                x: -self.x,
                y: -self.y,
                z: -self.z,
            }
        } else {
            *self
        }
    }

    pub fn normalize(&self, min_norm: f64) -> Result<UnitQuaternion, HeadTrackerSpecError> {
        ensure_finite("min_norm", min_norm)?;
        if min_norm <= 0.0 {
            return Err(HeadTrackerSpecError::OutOfRange {
                field: "min_norm",
                value: min_norm,
                min: 1e-15,
                max: 1.0,
            });
        }
        ensure_finite("w", self.w)?;
        ensure_finite("x", self.x)?;
        ensure_finite("y", self.y)?;
        ensure_finite("z", self.z)?;
        let n = self.norm();
        if !n.is_finite() || n < min_norm {
            return Err(HeadTrackerSpecError::NearZeroNorm { norm: n, min_norm });
        }
        let inv = 1.0 / n;
        let normalized = Self {
            w: self.w * inv,
            x: self.x * inv,
            y: self.y * inv,
            z: self.z * inv,
        }
        .canonicalize_hemisphere();
        Ok(UnitQuaternion { inner: normalized })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitQuaternion {
    inner: Quaternion,
}

impl UnitQuaternion {
    pub fn identity() -> Self {
        Self {
            inner: Quaternion::identity(),
        }
    }

    pub fn w(&self) -> f64 {
        self.inner.w
    }

    pub fn x(&self) -> f64 {
        self.inner.x
    }

    pub fn y(&self) -> f64 {
        self.inner.y
    }

    pub fn z(&self) -> f64 {
        self.inner.z
    }

    pub fn as_quaternion(&self) -> Quaternion {
        self.inner
    }

    pub fn from_raw(
        w: f64,
        x: f64,
        y: f64,
        z: f64,
        min_norm: f64,
    ) -> Result<Self, HeadTrackerSpecError> {
        Quaternion::new(w, x, y, z)?.normalize(min_norm)
    }

    pub fn from_axis_angle(
        axis: [f64; 3],
        angle_rad: f64,
        min_norm: f64,
    ) -> Result<Self, HeadTrackerSpecError> {
        ensure_finite("axis_x", axis[0])?;
        ensure_finite("axis_y", axis[1])?;
        ensure_finite("axis_z", axis[2])?;
        ensure_finite("angle_rad", angle_rad)?;
        let axis_norm = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        if !axis_norm.is_finite() || axis_norm < min_norm {
            return Err(HeadTrackerSpecError::NearZeroNorm {
                norm: axis_norm,
                min_norm,
            });
        }
        let half = 0.5 * angle_rad;
        let sin_half = half.sin();
        let cos_half = half.cos();
        let scale = sin_half / axis_norm;
        Quaternion::new(cos_half, axis[0] * scale, axis[1] * scale, axis[2] * scale)?
            .normalize(min_norm)
    }

    pub fn conjugate(&self) -> Self {
        Self {
            inner: self.inner.conjugate(),
        }
    }

    pub fn canonicalize_hemisphere(&self) -> Self {
        Self {
            inner: self.inner.canonicalize_hemisphere(),
        }
    }

    pub fn mul(&self, rhs: &Self) -> Self {
        let a = self.inner;
        let b = rhs.inner;
        let product = Quaternion {
            w: a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
            x: a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
            y: a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
            z: a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
        };
        let n = product.norm();
        if n > 0.0 && n.is_finite() {
            let inv = 1.0 / n;
            Self {
                inner: Quaternion {
                    w: product.w * inv,
                    x: product.x * inv,
                    y: product.y * inv,
                    z: product.z * inv,
                }
                .canonicalize_hemisphere(),
            }
        } else {
            Self::identity()
        }
    }

    pub fn dot(&self, rhs: &Self) -> f64 {
        let a = self.inner;
        let b = rhs.inner;
        a.w * b.w + a.x * b.x + a.y * b.y + a.z * b.z
    }

    pub fn angular_distance_rad(&self, other: &Self) -> f64 {
        let d = self.dot(other).abs().clamp(0.0, 1.0);
        2.0 * d.acos()
    }

    pub fn slerp(&self, other: &Self, t: f64) -> Result<Self, HeadTrackerSpecError> {
        ensure_finite("t", t)?;
        if !(0.0..=1.0).contains(&t) {
            return Err(HeadTrackerSpecError::OutOfRange {
                field: "t",
                value: t,
                min: 0.0,
                max: 1.0,
            });
        }
        let mut dot = self.dot(other);
        let target = if dot < 0.0 {
            dot = -dot;
            Quaternion {
                w: -other.inner.w,
                x: -other.inner.x,
                y: -other.inner.y,
                z: -other.inner.z,
            }
        } else {
            other.inner
        };
        let a = self.inner;
        let blended = if dot > 0.9995 {
            Quaternion {
                w: a.w + t * (target.w - a.w),
                x: a.x + t * (target.x - a.x),
                y: a.y + t * (target.y - a.y),
                z: a.z + t * (target.z - a.z),
            }
        } else {
            let theta = dot.clamp(-1.0, 1.0).acos();
            let sin_theta = theta.sin();
            if sin_theta.abs() < 1e-12 {
                a
            } else {
                let w0 = ((1.0 - t) * theta).sin() / sin_theta;
                let w1 = (t * theta).sin() / sin_theta;
                Quaternion {
                    w: w0 * a.w + w1 * target.w,
                    x: w0 * a.x + w1 * target.x,
                    y: w0 * a.y + w1 * target.y,
                    z: w0 * a.z + w1 * target.z,
                }
            }
        };
        blended.normalize(1e-9)
    }

    pub fn rotate_vector(&self, v: [f64; 3]) -> Result<[f64; 3], HeadTrackerSpecError> {
        ensure_finite("vx", v[0])?;
        ensure_finite("vy", v[1])?;
        ensure_finite("vz", v[2])?;
        let p = Quaternion {
            w: 0.0,
            x: v[0],
            y: v[1],
            z: v[2],
        };
        let q = self.inner;
        let qc = q.conjugate();
        let qp = Quaternion {
            w: q.w * p.w - q.x * p.x - q.y * p.y - q.z * p.z,
            x: q.w * p.x + q.x * p.w + q.y * p.z - q.z * p.y,
            y: q.w * p.y - q.x * p.z + q.y * p.w + q.z * p.x,
            z: q.w * p.z + q.x * p.y - q.y * p.x + q.z * p.w,
        };
        let out_x = qp.w * qc.x + qp.x * qc.w + qp.y * qc.z - qp.z * qc.y;
        let out_y = qp.w * qc.y - qp.x * qc.z + qp.y * qc.w + qp.z * qc.x;
        let out_z = qp.w * qc.z + qp.x * qc.y - qp.y * qc.x + qp.z * qc.w;
        Ok([out_x, out_y, out_z])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GimbalLockState {
    Clear,
    Approaching,
    Locked,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesDeg {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
    pub gimbal_state: GimbalLockState,
    pub sin_pitch: f64,
    pub pole_sign: i8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerConversionConfig {
    pub min_norm: f64,
    pub gimbal_enter_deg: f64,
    pub gimbal_exit_deg: f64,
    pub lock_clamp_deg: f64,
}

impl Default for EulerConversionConfig {
    fn default() -> Self {
        Self {
            min_norm: 1e-9,
            gimbal_enter_deg: 85.0,
            gimbal_exit_deg: 80.0,
            lock_clamp_deg: 89.5,
        }
    }
}

impl EulerConversionConfig {
    pub fn validate(&self) -> Result<(), HeadTrackerSpecError> {
        ensure_finite("min_norm", self.min_norm)?;
        ensure_finite("gimbal_enter_deg", self.gimbal_enter_deg)?;
        ensure_finite("gimbal_exit_deg", self.gimbal_exit_deg)?;
        ensure_finite("lock_clamp_deg", self.lock_clamp_deg)?;
        if self.min_norm <= 0.0 || self.min_norm > 1.0 {
            return Err(HeadTrackerSpecError::OutOfRange {
                field: "min_norm",
                value: self.min_norm,
                min: 1e-15,
                max: 1.0,
            });
        }
        if self.gimbal_exit_deg <= 0.0 || self.gimbal_exit_deg >= 90.0 {
            return Err(HeadTrackerSpecError::OutOfRange {
                field: "gimbal_exit_deg",
                value: self.gimbal_exit_deg,
                min: 0.0,
                max: 90.0,
            });
        }
        if self.gimbal_enter_deg <= 0.0 || self.gimbal_enter_deg >= 90.0 {
            return Err(HeadTrackerSpecError::OutOfRange {
                field: "gimbal_enter_deg",
                value: self.gimbal_enter_deg,
                min: 0.0,
                max: 90.0,
            });
        }
        if self.gimbal_enter_deg <= self.gimbal_exit_deg {
            return Err(HeadTrackerSpecError::InvalidThresholdOrder {
                enter_deg: self.gimbal_enter_deg,
                exit_deg: self.gimbal_exit_deg,
            });
        }
        if self.lock_clamp_deg < self.gimbal_enter_deg || self.lock_clamp_deg > 90.0 {
            return Err(HeadTrackerSpecError::OutOfRange {
                field: "lock_clamp_deg",
                value: self.lock_clamp_deg,
                min: self.gimbal_enter_deg,
                max: 90.0,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecenterCalibration {
    pub reference: UnitQuaternion,
    pub sample_count: usize,
    pub max_deviation_deg: f64,
}

impl RecenterCalibration {
    pub fn identity() -> Self {
        Self {
            reference: UnitQuaternion::identity(),
            sample_count: 1,
            max_deviation_deg: 0.0,
        }
    }

    pub fn from_single_sample(sample: UnitQuaternion) -> Self {
        Self {
            reference: sample.canonicalize_hemisphere(),
            sample_count: 1,
            max_deviation_deg: 0.0,
        }
    }

    pub fn from_samples(
        samples: &[UnitQuaternion],
        min_norm: f64,
    ) -> Result<Self, HeadTrackerSpecError> {
        if samples.is_empty() {
            return Err(HeadTrackerSpecError::EmptySequence);
        }
        let anchor = samples[0];
        let mut sum_w = 0.0;
        let mut sum_x = 0.0;
        let mut sum_y = 0.0;
        let mut sum_z = 0.0;
        for sample in samples {
            let sign = if anchor.dot(sample) < 0.0 { -1.0 } else { 1.0 };
            sum_w += sign * sample.w();
            sum_x += sign * sample.x();
            sum_y += sign * sample.y();
            sum_z += sign * sample.z();
        }
        let reference = Quaternion::new(sum_w, sum_x, sum_y, sum_z)?.normalize(min_norm)?;
        let mut max_dev = 0.0_f64;
        for sample in samples {
            let dev_deg = reference.angular_distance_rad(sample).to_degrees();
            if dev_deg > max_dev {
                max_dev = dev_deg;
            }
        }
        Ok(Self {
            reference,
            sample_count: samples.len(),
            max_deviation_deg: max_dev,
        })
    }

    pub fn apply(&self, raw: &UnitQuaternion) -> UnitQuaternion {
        self.reference
            .conjugate()
            .mul(raw)
            .canonicalize_hemisphere()
    }

    pub fn yaw_offset_deg(
        &self,
        config: &EulerConversionConfig,
    ) -> Result<f64, HeadTrackerSpecError> {
        let euler = quaternion_to_euler_zyx(&self.reference, GimbalLockState::Clear, 0.0, config)?;
        Ok(euler.yaw_deg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadTrackerPoseSample {
    pub timestamp_ms: u64,
    pub raw_quaternion: UnitQuaternion,
    pub calibrated_quaternion: UnitQuaternion,
    pub euler: EulerAnglesDeg,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadTrackerSpecProfile {
    pub id: String,
    pub config: EulerConversionConfig,
    pub calibration: RecenterCalibration,
    pub channel_priorities: BTreeMap<String, u32>,
    pub enabled_features: BTreeSet<String>,
}

pub fn wrap_angle_deg(angle_deg: f64) -> Result<f64, HeadTrackerSpecError> {
    ensure_finite("angle_deg", angle_deg)?;
    let mut wrapped = (angle_deg + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped == -180.0 && angle_deg > 0.0 {
        wrapped = 180.0;
    }
    Ok(wrapped)
}

pub fn quaternion_to_euler_zyx(
    q: &UnitQuaternion,
    prev_state: GimbalLockState,
    prev_yaw_deg: f64,
    config: &EulerConversionConfig,
) -> Result<EulerAnglesDeg, HeadTrackerSpecError> {
    config.validate()?;
    ensure_finite("prev_yaw_deg", prev_yaw_deg)?;
    let w = q.w();
    let x = q.x();
    let y = q.y();
    let z = q.z();
    let sin_pitch = (2.0 * (w * y - z * x)).clamp(-1.0, 1.0);
    let raw_pitch_deg = sin_pitch.asin().to_degrees();
    let abs_pitch = raw_pitch_deg.abs();

    let gimbal_state = if abs_pitch >= config.gimbal_enter_deg {
        GimbalLockState::Locked
    } else if prev_state == GimbalLockState::Locked && abs_pitch > config.gimbal_exit_deg {
        GimbalLockState::Locked
    } else if abs_pitch >= config.gimbal_exit_deg {
        GimbalLockState::Approaching
    } else {
        GimbalLockState::Clear
    };

    if gimbal_state == GimbalLockState::Locked {
        let pole_sign: i8 = if raw_pitch_deg >= 0.0 { 1 } else { -1 };
        let clamped_pitch = if pole_sign > 0 {
            raw_pitch_deg.min(config.lock_clamp_deg)
        } else {
            raw_pitch_deg.max(-config.lock_clamp_deg)
        };
        let yaw_deg = if x.hypot(w) < config.min_norm {
            wrap_angle_deg(prev_yaw_deg)?
        } else {
            let sign_f = f64::from(pole_sign);
            wrap_angle_deg((2.0 * sign_f * x.atan2(w)).to_degrees())?
        };
        return Ok(EulerAnglesDeg {
            yaw_deg,
            pitch_deg: clamped_pitch,
            roll_deg: 0.0,
            gimbal_state,
            sin_pitch,
            pole_sign,
        });
    }

    let sin_roll_cos_pitch = 2.0 * (w * x + y * z);
    let cos_roll_cos_pitch = 1.0 - 2.0 * (x * x + y * y);
    let roll_deg = wrap_angle_deg(sin_roll_cos_pitch.atan2(cos_roll_cos_pitch).to_degrees())?;

    let sin_yaw_cos_pitch = 2.0 * (w * z + x * y);
    let cos_yaw_cos_pitch = 1.0 - 2.0 * (y * y + z * z);
    let yaw_deg = wrap_angle_deg(sin_yaw_cos_pitch.atan2(cos_yaw_cos_pitch).to_degrees())?;

    let pole_sign = if gimbal_state == GimbalLockState::Approaching {
        if raw_pitch_deg >= 0.0 { 1 } else { -1 }
    } else {
        0
    };

    Ok(EulerAnglesDeg {
        yaw_deg,
        pitch_deg: raw_pitch_deg,
        roll_deg,
        gimbal_state,
        sin_pitch,
        pole_sign,
    })
}

pub fn euler_zyx_to_quaternion(
    yaw_deg: f64,
    pitch_deg: f64,
    roll_deg: f64,
) -> Result<UnitQuaternion, HeadTrackerSpecError> {
    ensure_finite("yaw_deg", yaw_deg)?;
    ensure_finite("pitch_deg", pitch_deg)?;
    ensure_finite("roll_deg", roll_deg)?;
    let half_y = 0.5 * yaw_deg.to_radians();
    let half_p = 0.5 * pitch_deg.to_radians();
    let half_r = 0.5 * roll_deg.to_radians();
    let cy = half_y.cos();
    let sy = half_y.sin();
    let cp = half_p.cos();
    let sp = half_p.sin();
    let cr = half_r.cos();
    let sr = half_r.sin();
    let w = cr * cp * cy + sr * sp * sy;
    let x = sr * cp * cy - cr * sp * sy;
    let y = cr * sp * cy + sr * cp * sy;
    let z = cr * cp * sy - sr * sp * cy;
    Quaternion::new(w, x, y, z)?.normalize(1e-9)
}

pub fn process_pose_sequence(
    samples: &[Quaternion],
    calibration: &RecenterCalibration,
    config: &EulerConversionConfig,
    dt_ms: u64,
) -> Result<Vec<HeadTrackerPoseSample>, HeadTrackerSpecError> {
    config.validate()?;
    if samples.is_empty() {
        return Err(HeadTrackerSpecError::EmptySequence);
    }
    let mut output = Vec::with_capacity(samples.len());
    let mut prev_state = GimbalLockState::Clear;
    let mut prev_yaw = 0.0_f64;
    for (idx, raw) in samples.iter().enumerate() {
        let unit = raw.normalize(config.min_norm)?;
        let calibrated = calibration.apply(&unit);
        let euler = quaternion_to_euler_zyx(&calibrated, prev_state, prev_yaw, config)?;
        prev_state = euler.gimbal_state;
        prev_yaw = euler.yaw_deg;
        output.push(HeadTrackerPoseSample {
            timestamp_ms: (idx as u64).saturating_mul(dt_ms),
            raw_quaternion: unit,
            calibrated_quaternion: calibrated,
            euler,
        });
    }
    Ok(output)
}

pub fn build_default_profiles() -> BTreeMap<String, HeadTrackerSpecProfile> {
    let mut profiles = BTreeMap::new();

    let mut studio_channels = BTreeMap::new();
    studio_channels.insert("head_yaw".to_string(), 1);
    studio_channels.insert("head_pitch".to_string(), 2);
    studio_channels.insert("head_roll".to_string(), 3);
    let mut studio_features = BTreeSet::new();
    studio_features.insert("hemisphere_canonicalize".to_string());
    studio_features.insert("hysteresis_gimbal_guard".to_string());
    studio_features.insert("multi_sample_recenter".to_string());
    profiles.insert(
        "studio_binaural".to_string(),
        HeadTrackerSpecProfile {
            id: "studio_binaural".to_string(),
            config: EulerConversionConfig {
                min_norm: 1e-9,
                gimbal_enter_deg: 85.0,
                gimbal_exit_deg: 80.0,
                lock_clamp_deg: 89.5,
            },
            calibration: RecenterCalibration::identity(),
            channel_priorities: studio_channels,
            enabled_features: studio_features,
        },
    );

    let mut xr_channels = BTreeMap::new();
    xr_channels.insert("head_yaw".to_string(), 1);
    xr_channels.insert("head_pitch".to_string(), 1);
    xr_channels.insert("head_roll".to_string(), 2);
    let mut xr_features = BTreeSet::new();
    xr_features.insert("hemisphere_canonicalize".to_string());
    xr_features.insert("hysteresis_gimbal_guard".to_string());
    xr_features.insert("slerp_smoothing".to_string());
    profiles.insert(
        "xr_strict_guard".to_string(),
        HeadTrackerSpecProfile {
            id: "xr_strict_guard".to_string(),
            config: EulerConversionConfig {
                min_norm: 1e-8,
                gimbal_enter_deg: 82.0,
                gimbal_exit_deg: 76.0,
                lock_clamp_deg: 88.5,
            },
            calibration: RecenterCalibration::identity(),
            channel_priorities: xr_channels,
            enabled_features: xr_features,
        },
    );

    profiles
}

pub fn resolve_profile(
    profiles: &BTreeMap<String, HeadTrackerSpecProfile>,
    id: &str,
) -> Result<HeadTrackerSpecProfile, HeadTrackerSpecError> {
    profiles
        .get(id)
        .cloned()
        .ok_or_else(|| HeadTrackerSpecError::UnknownProfileId { id: id.to_string() })
}

pub fn register_channel_priority(
    table: &mut BTreeMap<String, u32>,
    channel: &str,
    priority: u32,
) -> Result<(), HeadTrackerSpecError> {
    if table.contains_key(channel) {
        return Err(HeadTrackerSpecError::DuplicateChannelId {
            channel: channel.to_string(),
        });
    }
    table.insert(channel.to_string(), priority);
    Ok(())
}

fn ensure_finite(field: &'static str, value: f64) -> Result<(), HeadTrackerSpecError> {
    if !value.is_finite() {
        return Err(HeadTrackerSpecError::NonFiniteComponent { field, value });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
