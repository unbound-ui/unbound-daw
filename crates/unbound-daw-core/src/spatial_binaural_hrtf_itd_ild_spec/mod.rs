use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{FRAC_PI_2, PI};
use std::fmt;

#[cfg(test)]
mod tests;

const DEFAULT_HEAD_RADIUS_M: f64 = 0.0875;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_REFERENCE_DISTANCE_M: f64 = 1.0;
const DEFAULT_MIN_DISTANCE_M: f64 = 0.15;
const DEFAULT_ALPHA_MIN: f64 = 0.1;
const DEFAULT_THETA_MIN_DEG: f64 = 150.0;
const EPSILON: f64 = 1e-9;
const ANGLE_SCALE_CDEG: f64 = 100.0;

const STANDARD_BANDS_HZ: [u32; 9] = [125, 250, 500, 1_000, 2_000, 4_000, 8_000, 12_000, 16_000];

#[derive(Clone, Debug, PartialEq)]
pub enum BinauralHrtfError {
    NonFiniteParameter { field: &'static str },
    OutOfRangeParameter { field: &'static str, detail: String },
    ZeroQuaternionNorm,
    InvalidFrequencyBand { freq_hz: u32 },
    EmptyLookupTable,
    IncompleteLookupGrid { detail: String },
}

impl fmt::Display for BinauralHrtfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteParameter { field } => {
                write!(f, "参数 `{field}` 包含非有限数值（NaN 或无穷大）")
            }
            Self::OutOfRangeParameter { field, detail } => {
                write!(f, "参数 `{field}` 超出有效范围：{detail}")
            }
            Self::ZeroQuaternionNorm => {
                write!(f, "头动追踪四元数模长接近零，无法归一化")
            }
            Self::InvalidFrequencyBand { freq_hz } => {
                write!(
                    f,
                    "无效的频带中心频率：{freq_hz} Hz，必须位于 20 Hz 至 24000 Hz 之间"
                )
            }
            Self::EmptyLookupTable => {
                write!(f, "头影 ILD 查表为空，至少需要一个有效网格节点")
            }
            Self::IncompleteLookupGrid { detail } => {
                write!(f, "头影 ILD 查表网格不完整：{detail}")
            }
        }
    }
}

impl std::error::Error for BinauralHrtfError {}

fn ensure_finite(field: &'static str, value: f64) -> Result<f64, BinauralHrtfError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(BinauralHrtfError::NonFiniteParameter { field })
    }
}

fn wrap_azimuth_deg(deg: f64) -> f64 {
    let mut wrapped = (deg + 180.0).rem_euclid(360.0) - 180.0;
    if (wrapped - 180.0).abs() <= EPSILON {
        wrapped = -180.0;
    }
    if wrapped.abs() <= EPSILON {
        0.0
    } else {
        wrapped
    }
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    20.0 * linear.max(1e-12).log10()
}

fn deg_to_cdeg(deg: f64) -> i32 {
    (deg * ANGLE_SCALE_CDEG).round() as i32
}

fn cdeg_to_deg(cdeg: i32) -> f64 {
    f64::from(cdeg) / ANGLE_SCALE_CDEG
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, BinauralHrtfError> {
        ensure_finite("x", x)?;
        ensure_finite("y", y)?;
        ensure_finite("z", z)?;
        Ok(Self { x, y, z })
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn norm(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn distance(self, other: Self) -> f64 {
        self.sub(other).norm()
    }

    pub fn normalized(self) -> Result<Self, BinauralHrtfError> {
        let len = self.norm();
        if len <= EPSILON {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "vec3",
                detail: "向量模长接近零，无法归一化".to_owned(),
            });
        }
        Ok(Self {
            x: self.x / len,
            y: self.y / len,
            z: self.z / len,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SphericalDirection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

impl SphericalDirection {
    pub fn new(
        azimuth_deg: f64,
        elevation_deg: f64,
        distance_m: f64,
    ) -> Result<Self, BinauralHrtfError> {
        ensure_finite("azimuth_deg", azimuth_deg)?;
        ensure_finite("elevation_deg", elevation_deg)?;
        ensure_finite("distance_m", distance_m)?;
        if !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "elevation_deg",
                detail: "仰角必须位于 -90.0 至 90.0 度之间".to_owned(),
            });
        }
        if distance_m <= 0.0 {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "distance_m",
                detail: "声源距离必须严格大于 0.0 米".to_owned(),
            });
        }
        Ok(Self {
            azimuth_deg: wrap_azimuth_deg(azimuth_deg),
            elevation_deg,
            distance_m,
        })
    }

    pub fn to_cartesian(self) -> Vec3 {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        Vec3 {
            x: self.distance_m * az.sin() * cos_el,
            y: self.distance_m * az.cos() * cos_el,
            z: self.distance_m * el.sin(),
        }
    }

    pub fn from_cartesian(pos: Vec3) -> Result<Self, BinauralHrtfError> {
        ensure_finite("x", pos.x)?;
        ensure_finite("y", pos.y)?;
        ensure_finite("z", pos.z)?;
        let distance_m = pos.norm();
        if distance_m <= EPSILON {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "distance_m",
                detail: "声源坐标与听者重合，距离必须大于零".to_owned(),
            });
        }
        let el_sin = (pos.z / distance_m).clamp(-1.0, 1.0);
        let elevation_deg = el_sin.asin().to_degrees();
        let horizontal_norm = (pos.x * pos.x + pos.y * pos.y).sqrt();
        let azimuth_deg = if horizontal_norm <= EPSILON {
            0.0
        } else {
            wrap_azimuth_deg(pos.x.atan2(pos.y).to_degrees())
        };
        Ok(Self {
            azimuth_deg,
            elevation_deg,
            distance_m,
        })
    }

    pub fn interaural_lateral_angle_rad(self) -> f64 {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        (az.sin() * el.cos()).clamp(-1.0, 1.0).asin()
    }

    pub fn angular_distance_rad(self, other: Self) -> f64 {
        let u = Self {
            distance_m: 1.0,
            ..self
        }
        .to_cartesian();
        let v = Self {
            distance_m: 1.0,
            ..other
        }
        .to_cartesian();
        u.dot(v).clamp(-1.0, 1.0).acos()
    }

    pub fn interpolate_spherical(self, other: Self, t: f64) -> Result<Self, BinauralHrtfError> {
        ensure_finite("t", t)?;
        if !(0.0..=1.0).contains(&t) {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "t",
                detail: "球面插值系数必须位于 0.0 至 1.0 之间".to_owned(),
            });
        }
        let u = Self {
            distance_m: 1.0,
            ..self
        }
        .to_cartesian();
        let v = Self {
            distance_m: 1.0,
            ..other
        }
        .to_cartesian();
        let dot = u.dot(v).clamp(-1.0, 1.0);
        let omega = dot.acos();
        let dir = if omega <= 1e-6 {
            Vec3 {
                x: u.x + (v.x - u.x) * t,
                y: u.y + (v.y - u.y) * t,
                z: u.z + (v.z - u.z) * t,
            }
        } else if (PI - omega).abs() <= 1e-6 {
            let az_delta = wrap_azimuth_deg(other.azimuth_deg - self.azimuth_deg);
            let az = wrap_azimuth_deg(self.azimuth_deg + az_delta * t);
            let el = self.elevation_deg + (other.elevation_deg - self.elevation_deg) * t;
            let dist = self.distance_m + (other.distance_m - self.distance_m) * t;
            return Self::new(az, el, dist);
        } else {
            let sin_omega = omega.sin();
            let w0 = ((1.0 - t) * omega).sin() / sin_omega;
            let w1 = (t * omega).sin() / sin_omega;
            Vec3 {
                x: w0 * u.x + w1 * v.x,
                y: w0 * u.y + w1 * v.y,
                z: w0 * u.z + w1 * v.z,
            }
        };
        let unit = dir.normalized()?;
        let dist = self.distance_m + (other.distance_m - self.distance_m) * t;
        Self::from_cartesian(Vec3 {
            x: unit.x * dist,
            y: unit.y * dist,
            z: unit.z * dist,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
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

    pub fn new(w: f64, x: f64, y: f64, z: f64) -> Result<Self, BinauralHrtfError> {
        ensure_finite("w", w)?;
        ensure_finite("x", x)?;
        ensure_finite("y", y)?;
        ensure_finite("z", z)?;
        let raw = Self { w, x, y, z };
        raw.normalized()
    }

    pub fn from_yaw_pitch_roll_deg(
        yaw_deg: f64,
        pitch_deg: f64,
        roll_deg: f64,
    ) -> Result<Self, BinauralHrtfError> {
        ensure_finite("yaw_deg", yaw_deg)?;
        ensure_finite("pitch_deg", pitch_deg)?;
        ensure_finite("roll_deg", roll_deg)?;
        let half_yaw = (-yaw_deg).to_radians() * 0.5;
        let half_pitch = pitch_deg.to_radians() * 0.5;
        let half_roll = roll_deg.to_radians() * 0.5;

        let qz = Self {
            w: half_yaw.cos(),
            x: 0.0,
            y: 0.0,
            z: half_yaw.sin(),
        };
        let qx = Self {
            w: half_pitch.cos(),
            x: half_pitch.sin(),
            y: 0.0,
            z: 0.0,
        };
        let qy = Self {
            w: half_roll.cos(),
            x: 0.0,
            y: half_roll.sin(),
            z: 0.0,
        };
        qz.multiply(qx).multiply(qy).normalized()
    }

    pub fn norm(self) -> f64 {
        (self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn normalized(self) -> Result<Self, BinauralHrtfError> {
        let len = self.norm();
        if len <= EPSILON {
            return Err(BinauralHrtfError::ZeroQuaternionNorm);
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

    pub fn multiply(self, rhs: Self) -> Self {
        Self {
            w: self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z,
            x: self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y,
            y: self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x,
            z: self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w,
        }
    }

    pub fn rotate_vec3(self, v: Vec3) -> Vec3 {
        let qv = Self {
            w: 0.0,
            x: v.x,
            y: v.y,
            z: v.z,
        };
        let rotated = self.multiply(qv).multiply(self.conjugate());
        Vec3 {
            x: rotated.x,
            y: rotated.y,
            z: rotated.z,
        }
    }

    pub fn slerp(self, other: Self, t: f64) -> Result<Self, BinauralHrtfError> {
        ensure_finite("t", t)?;
        if !(0.0..=1.0).contains(&t) {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "t",
                detail: "四元数球面线性插值系数必须位于 0.0 至 1.0 之间".to_owned(),
            });
        }
        let a = self.normalized()?;
        let mut b = other.normalized()?;
        let mut dot = a.w * b.w + a.x * b.x + a.y * b.y + a.z * b.z;
        if dot < 0.0 {
            dot = -dot;
            b = Self {
                w: -b.w,
                x: -b.x,
                y: -b.y,
                z: -b.z,
            };
        }
        if dot > 0.999_995 {
            return Self {
                w: a.w + (b.w - a.w) * t,
                x: a.x + (b.x - a.x) * t,
                y: a.y + (b.y - a.y) * t,
                z: a.z + (b.z - a.z) * t,
            }
            .normalized();
        }
        let theta = dot.clamp(-1.0, 1.0).acos();
        let sin_theta = theta.sin();
        let w0 = ((1.0 - t) * theta).sin() / sin_theta;
        let w1 = (t * theta).sin() / sin_theta;
        Self {
            w: w0 * a.w + w1 * b.w,
            x: w0 * a.x + w1 * b.x,
            y: w0 * a.y + w1 * b.y,
            z: w0 * a.z + w1 * b.z,
        }
        .normalized()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadTrackingPose {
    pub listener_position_m: Vec3,
    pub head_orientation: Quaternion,
}

impl HeadTrackingPose {
    pub fn origin() -> Self {
        Self {
            listener_position_m: Vec3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            head_orientation: Quaternion::identity(),
        }
    }

    pub fn new(
        listener_position_m: Vec3,
        head_orientation: Quaternion,
    ) -> Result<Self, BinauralHrtfError> {
        let valid_pos = Vec3::new(
            listener_position_m.x,
            listener_position_m.y,
            listener_position_m.z,
        )?;
        let valid_quat = head_orientation.normalized()?;
        Ok(Self {
            listener_position_m: valid_pos,
            head_orientation: valid_quat,
        })
    }

    pub fn world_to_head_local(&self, source_world_pos: Vec3) -> Result<Vec3, BinauralHrtfError> {
        let valid_src = Vec3::new(source_world_pos.x, source_world_pos.y, source_world_pos.z)?;
        let relative = valid_src.sub(self.listener_position_m);
        Ok(self.head_orientation.conjugate().rotate_vec3(relative))
    }

    pub fn world_to_head_spherical(
        &self,
        source_world_pos: Vec3,
    ) -> Result<SphericalDirection, BinauralHrtfError> {
        let local = self.world_to_head_local(source_world_pos)?;
        SphericalDirection::from_cartesian(local)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItdModel {
    Woodworth,
    KuhnLowFrequency,
    HybridBlended,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AcousticHeadConfig {
    pub head_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: f64,
    pub itd_model: ItdModel,
}

impl Default for AcousticHeadConfig {
    fn default() -> Self {
        Self {
            head_radius_m: DEFAULT_HEAD_RADIUS_M,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            itd_model: ItdModel::Woodworth,
        }
    }
}

impl AcousticHeadConfig {
    pub fn validate(&self) -> Result<(), BinauralHrtfError> {
        ensure_finite("head_radius_m", self.head_radius_m)?;
        ensure_finite("speed_of_sound_mps", self.speed_of_sound_mps)?;
        ensure_finite("sample_rate_hz", self.sample_rate_hz)?;
        if !(0.05..=0.14).contains(&self.head_radius_m) {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "head_radius_m",
                detail: "球头半径必须位于 0.05 至 0.14 米之间".to_owned(),
            });
        }
        if !(250.0..=450.0).contains(&self.speed_of_sound_mps) {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "speed_of_sound_mps",
                detail: "声速必须位于 250.0 至 450.0 米/秒之间".to_owned(),
            });
        }
        if !(8_000.0..=384_000.0).contains(&self.sample_rate_hz) {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "sample_rate_hz",
                detail: "采样率必须位于 8000 至 384000 Hz 之间".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EarDelaySplit {
    pub total_samples: f64,
    pub integer_samples: u32,
    pub fractional_samples: f64,
    pub thiran_allpass_coeff: f64,
}

impl EarDelaySplit {
    pub fn from_samples(total_samples: f64) -> Self {
        let clamped = total_samples.max(0.0);
        let integer_samples = clamped.floor() as u32;
        let fractional_samples = clamped - f64::from(integer_samples);
        let thiran_allpass_coeff = (1.0 - fractional_samples) / (1.0 + fractional_samples);
        Self {
            total_samples: clamped,
            integer_samples,
            fractional_samples,
            thiran_allpass_coeff,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItdComputation {
    pub lateral_angle_deg: f64,
    pub itd_seconds: f64,
    pub itd_microseconds: f64,
    pub itd_samples: f64,
    pub left_ear_delay: EarDelaySplit,
    pub right_ear_delay: EarDelaySplit,
}

pub fn compute_woodworth_itd(
    direction: SphericalDirection,
    config: &AcousticHeadConfig,
) -> Result<ItdComputation, BinauralHrtfError> {
    config.validate()?;
    let lateral_rad = direction.interaural_lateral_angle_rad();
    let ratio = config.head_radius_m / config.speed_of_sound_mps;
    let woodworth_sec = ratio * (lateral_rad.sin() + lateral_rad);
    let kuhn_sec = 3.0 * ratio * lateral_rad.sin();
    let itd_seconds = match config.itd_model {
        ItdModel::Woodworth => woodworth_sec,
        ItdModel::KuhnLowFrequency => kuhn_sec,
        ItdModel::HybridBlended => 0.65 * woodworth_sec + 0.35 * kuhn_sec,
    };
    let itd_microseconds = itd_seconds * 1_000_000.0;
    let itd_samples = itd_seconds * config.sample_rate_hz;
    let (left_samples, right_samples) = if itd_samples >= 0.0 {
        (itd_samples, 0.0)
    } else {
        (0.0, -itd_samples)
    };
    Ok(ItdComputation {
        lateral_angle_deg: lateral_rad.to_degrees(),
        itd_seconds,
        itd_microseconds,
        itd_samples,
        left_ear_delay: EarDelaySplit::from_samples(left_samples),
        right_ear_delay: EarDelaySplit::from_samples(right_samples),
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EarBandGain {
    pub left_gain_db: f64,
    pub right_gain_db: f64,
}

impl EarBandGain {
    pub fn new(left_gain_db: f64, right_gain_db: f64) -> Result<Self, BinauralHrtfError> {
        ensure_finite("left_gain_db", left_gain_db)?;
        ensure_finite("right_gain_db", right_gain_db)?;
        Ok(Self {
            left_gain_db,
            right_gain_db,
        })
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            left_gain_db: self.left_gain_db + (other.left_gain_db - self.left_gain_db) * t,
            right_gain_db: self.right_gain_db + (other.right_gain_db - self.right_gain_db) * t,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IldBandResponse {
    pub freq_hz: u32,
    pub left_gain_db: f64,
    pub right_gain_db: f64,
    pub ild_db: f64,
    pub left_linear_gain: f64,
    pub right_linear_gain: f64,
}

impl IldBandResponse {
    fn from_ear_gain(freq_hz: u32, gain: EarBandGain) -> Self {
        Self {
            freq_hz,
            left_gain_db: gain.left_gain_db,
            right_gain_db: gain.right_gain_db,
            ild_db: gain.right_gain_db - gain.left_gain_db,
            left_linear_gain: db_to_linear(gain.left_gain_db),
            right_linear_gain: db_to_linear(gain.right_gain_db),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct HrtfIldLookupTable {
    grid: BTreeMap<i32, BTreeMap<i32, BTreeMap<u32, EarBandGain>>>,
    bands_hz: BTreeSet<u32>,
}

impl HrtfIldLookupTable {
    pub fn empty() -> Self {
        Self {
            grid: BTreeMap::new(),
            bands_hz: BTreeSet::new(),
        }
    }

    pub fn insert_entry(
        &mut self,
        elevation_deg: f64,
        azimuth_deg: f64,
        freq_hz: u32,
        gain: EarBandGain,
    ) -> Result<(), BinauralHrtfError> {
        ensure_finite("elevation_deg", elevation_deg)?;
        ensure_finite("azimuth_deg", azimuth_deg)?;
        if !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "elevation_deg",
                detail: "仰角网格节点必须位于 -90.0 至 90.0 度之间".to_owned(),
            });
        }
        if !(20..=24_000).contains(&freq_hz) {
            return Err(BinauralHrtfError::InvalidFrequencyBand { freq_hz });
        }
        let valid_gain = EarBandGain::new(gain.left_gain_db, gain.right_gain_db)?;
        let el_key = deg_to_cdeg(elevation_deg);
        let az_key = deg_to_cdeg(wrap_azimuth_deg(azimuth_deg));
        self.grid
            .entry(el_key)
            .or_default()
            .entry(az_key)
            .or_default()
            .insert(freq_hz, valid_gain);
        self.bands_hz.insert(freq_hz);
        Ok(())
    }

    pub fn build_brown_duda_spherical_table(
        config: &AcousticHeadConfig,
        elevation_step_deg: i32,
        azimuth_step_deg: i32,
    ) -> Result<Self, BinauralHrtfError> {
        config.validate()?;
        if elevation_step_deg <= 0 || 90 % elevation_step_deg != 0 {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "elevation_step_deg",
                detail: "仰角步进必须为正整数且能整除 90".to_owned(),
            });
        }
        if azimuth_step_deg <= 0 || 180 % azimuth_step_deg != 0 {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "azimuth_step_deg",
                detail: "方位角步进必须为正整数且能整除 180".to_owned(),
            });
        }
        let mut table = Self::empty();
        let mut el = -90;
        while el <= 90 {
            let mut az = -180;
            while az < 180 {
                let dir = SphericalDirection::new(f64::from(az), f64::from(el), 1.0)?;
                for &freq_hz in &STANDARD_BANDS_HZ {
                    let gain = analytical_head_shadow_ear_gain(dir, f64::from(freq_hz), config);
                    table.insert_entry(f64::from(el), f64::from(az), freq_hz, gain)?;
                }
                az += azimuth_step_deg;
            }
            el += elevation_step_deg;
        }
        Ok(table)
    }

    pub fn bands_hz(&self) -> &BTreeSet<u32> {
        &self.bands_hz
    }

    pub fn elevation_node_count(&self) -> usize {
        self.grid.len()
    }

    pub fn query_band(
        &self,
        azimuth_deg: f64,
        elevation_deg: f64,
        freq_hz: u32,
    ) -> Result<IldBandResponse, BinauralHrtfError> {
        ensure_finite("azimuth_deg", azimuth_deg)?;
        ensure_finite("elevation_deg", elevation_deg)?;
        if !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "elevation_deg",
                detail: "查询仰角必须位于 -90.0 至 90.0 度之间".to_owned(),
            });
        }
        if !(20..=24_000).contains(&freq_hz) {
            return Err(BinauralHrtfError::InvalidFrequencyBand { freq_hz });
        }
        if self.grid.is_empty() {
            return Err(BinauralHrtfError::EmptyLookupTable);
        }
        let wrapped_az = wrap_azimuth_deg(azimuth_deg);
        let el_cdeg = deg_to_cdeg(elevation_deg);
        let (el_lo, el_hi, el_t) = bracket_linear(&self.grid, el_cdeg)?;
        let gain_lo = self.query_elevation_slice(el_lo, wrapped_az, freq_hz)?;
        let gain_hi = if el_lo == el_hi {
            gain_lo
        } else {
            self.query_elevation_slice(el_hi, wrapped_az, freq_hz)?
        };
        let interpolated = gain_lo.lerp(gain_hi, el_t);
        Ok(IldBandResponse::from_ear_gain(freq_hz, interpolated))
    }

    pub fn query_all_bands(
        &self,
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<BTreeMap<u32, IldBandResponse>, BinauralHrtfError> {
        if self.bands_hz.is_empty() {
            return Err(BinauralHrtfError::EmptyLookupTable);
        }
        let mut results = BTreeMap::new();
        for &freq_hz in &self.bands_hz {
            let response = self.query_band(azimuth_deg, elevation_deg, freq_hz)?;
            results.insert(freq_hz, response);
        }
        Ok(results)
    }

    fn query_elevation_slice(
        &self,
        el_cdeg: i32,
        wrapped_az_deg: f64,
        freq_hz: u32,
    ) -> Result<EarBandGain, BinauralHrtfError> {
        let az_map = match self.grid.get(&el_cdeg) {
            Some(m) if !m.is_empty() => m,
            _ => {
                return Err(BinauralHrtfError::IncompleteLookupGrid {
                    detail: format!("仰角切片 {} 度缺少方位角节点", cdeg_to_deg(el_cdeg)),
                });
            }
        };
        let az_cdeg = deg_to_cdeg(wrapped_az_deg);
        let (az_lo, az_hi, az_t) = bracket_circular_azimuth(az_map, az_cdeg)?;
        let freq_lo = match az_map.get(&az_lo) {
            Some(f) if !f.is_empty() => f,
            _ => {
                return Err(BinauralHrtfError::IncompleteLookupGrid {
                    detail: "方位角低端节点缺少频带数据".to_owned(),
                });
            }
        };
        let gain_lo = interpolate_frequency_map(freq_lo, freq_hz)?;
        let gain_hi = if az_lo == az_hi {
            gain_lo
        } else {
            let freq_hi = match az_map.get(&az_hi) {
                Some(f) if !f.is_empty() => f,
                _ => {
                    return Err(BinauralHrtfError::IncompleteLookupGrid {
                        detail: "方位角高端节点缺少频带数据".to_owned(),
                    });
                }
            };
            interpolate_frequency_map(freq_hi, freq_hz)?
        };
        Ok(gain_lo.lerp(gain_hi, az_t))
    }
}

fn bracket_linear<V>(
    map: &BTreeMap<i32, V>,
    target: i32,
) -> Result<(i32, i32, f64), BinauralHrtfError> {
    let first = match map.keys().next() {
        Some(&k) => k,
        None => return Err(BinauralHrtfError::EmptyLookupTable),
    };
    let last = match map.keys().next_back() {
        Some(&k) => k,
        None => return Err(BinauralHrtfError::EmptyLookupTable),
    };
    if target <= first {
        return Ok((first, first, 0.0));
    }
    if target >= last {
        return Ok((last, last, 0.0));
    }
    let lo = match map.range(..=target).next_back() {
        Some((&k, _)) => k,
        None => first,
    };
    let hi = match map.range(target..).next() {
        Some((&k, _)) => k,
        None => last,
    };
    if lo == hi {
        Ok((lo, hi, 0.0))
    } else {
        let t = f64::from(target - lo) / f64::from(hi - lo);
        Ok((lo, hi, t.clamp(0.0, 1.0)))
    }
}

fn bracket_circular_azimuth<V>(
    map: &BTreeMap<i32, V>,
    target: i32,
) -> Result<(i32, i32, f64), BinauralHrtfError> {
    let first = match map.keys().next() {
        Some(&k) => k,
        None => return Err(BinauralHrtfError::EmptyLookupTable),
    };
    let last = match map.keys().next_back() {
        Some(&k) => k,
        None => return Err(BinauralHrtfError::EmptyLookupTable),
    };
    if first == last {
        return Ok((first, first, 0.0));
    }
    if target < first || target > last {
        let full_turn = 36_000;
        let span = (first + full_turn) - last;
        if span <= 0 {
            return Ok((last, first, 0.0));
        }
        let offset = if target > last {
            target - last
        } else {
            (target + full_turn) - last
        };
        let t = f64::from(offset) / f64::from(span);
        return Ok((last, first, t.clamp(0.0, 1.0)));
    }
    let lo = match map.range(..=target).next_back() {
        Some((&k, _)) => k,
        None => first,
    };
    let hi = match map.range(target..).next() {
        Some((&k, _)) => k,
        None => last,
    };
    if lo == hi {
        Ok((lo, hi, 0.0))
    } else {
        let t = f64::from(target - lo) / f64::from(hi - lo);
        Ok((lo, hi, t.clamp(0.0, 1.0)))
    }
}

fn interpolate_frequency_map(
    freq_map: &BTreeMap<u32, EarBandGain>,
    freq_hz: u32,
) -> Result<EarBandGain, BinauralHrtfError> {
    let (&first_f, &first_g) = match freq_map.iter().next() {
        Some(pair) => pair,
        None => return Err(BinauralHrtfError::EmptyLookupTable),
    };
    let (&last_f, &last_g) = match freq_map.iter().next_back() {
        Some(pair) => pair,
        None => return Err(BinauralHrtfError::EmptyLookupTable),
    };
    if freq_hz <= first_f {
        return Ok(first_g);
    }
    if freq_hz >= last_f {
        return Ok(last_g);
    }
    let (&lo_f, &lo_g) = match freq_map.range(..=freq_hz).next_back() {
        Some(pair) => pair,
        None => (&first_f, &first_g),
    };
    let (&hi_f, &hi_g) = match freq_map.range(freq_hz..).next() {
        Some(pair) => pair,
        None => (&last_f, &last_g),
    };
    if lo_f == hi_f {
        return Ok(lo_g);
    }
    let log_lo = f64::from(lo_f).ln();
    let log_hi = f64::from(hi_f).ln();
    let log_target = f64::from(freq_hz).ln();
    let t = ((log_target - log_lo) / (log_hi - log_lo)).clamp(0.0, 1.0);
    Ok(lo_g.lerp(hi_g, t))
}

fn brown_duda_single_ear_magnitude(
    incidence_angle_rad: f64,
    freq_hz: f64,
    config: &AcousticHeadConfig,
) -> f64 {
    let theta_min_rad = DEFAULT_THETA_MIN_DEG.to_radians();
    let clamped_angle = incidence_angle_rad.clamp(0.0, PI);
    let alpha = if clamped_angle >= theta_min_rad {
        DEFAULT_ALPHA_MIN
    } else {
        (1.0 + DEFAULT_ALPHA_MIN * 0.5)
            + (1.0 - DEFAULT_ALPHA_MIN * 0.5) * (clamped_angle * PI / theta_min_rad).cos()
    };
    let omega_0 = 2.0 * config.speed_of_sound_mps / config.head_radius_m;
    let omega = 2.0 * PI * freq_hz;
    let ratio = omega / omega_0;
    let num = (1.0 + (alpha * ratio) * (alpha * ratio)).sqrt();
    let den = (1.0 + ratio * ratio).sqrt();
    (num / den).max(1e-6)
}

pub fn analytical_head_shadow_ear_gain(
    direction: SphericalDirection,
    freq_hz: f64,
    config: &AcousticHeadConfig,
) -> EarBandGain {
    let lateral_rad = direction.interaural_lateral_angle_rad();
    let right_incidence = (FRAC_PI_2 - lateral_rad).clamp(0.0, PI);
    let left_incidence = (FRAC_PI_2 + lateral_rad).clamp(0.0, PI);
    let right_mag = brown_duda_single_ear_magnitude(right_incidence, freq_hz, config);
    let left_mag = brown_duda_single_ear_magnitude(left_incidence, freq_hz, config);
    let ref_mag = brown_duda_single_ear_magnitude(FRAC_PI_2, freq_hz, config);
    EarBandGain {
        left_gain_db: linear_to_db(left_mag / ref_mag),
        right_gain_db: linear_to_db(right_mag / ref_mag),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NearFieldConfig {
    pub reference_distance_m: f64,
    pub min_distance_m: f64,
    pub rolloff_factor: f64,
    pub max_proximity_boost_db: f64,
    pub air_absorption_db_per_m_at_8khz: f64,
}

impl Default for NearFieldConfig {
    fn default() -> Self {
        Self {
            reference_distance_m: DEFAULT_REFERENCE_DISTANCE_M,
            min_distance_m: DEFAULT_MIN_DISTANCE_M,
            rolloff_factor: 1.0,
            max_proximity_boost_db: 6.0,
            air_absorption_db_per_m_at_8khz: 0.12,
        }
    }
}

impl NearFieldConfig {
    pub fn validate(&self, head_radius_m: f64) -> Result<(), BinauralHrtfError> {
        ensure_finite("reference_distance_m", self.reference_distance_m)?;
        ensure_finite("min_distance_m", self.min_distance_m)?;
        ensure_finite("rolloff_factor", self.rolloff_factor)?;
        ensure_finite("max_proximity_boost_db", self.max_proximity_boost_db)?;
        ensure_finite(
            "air_absorption_db_per_m_at_8khz",
            self.air_absorption_db_per_m_at_8khz,
        )?;
        if self.min_distance_m <= head_radius_m {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "min_distance_m",
                detail: "最小安全距离必须严格大于球头半径".to_owned(),
            });
        }
        if self.reference_distance_m < self.min_distance_m {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "reference_distance_m",
                detail: "参考距离不能小于最小安全距离".to_owned(),
            });
        }
        if !(0.0..=3.0).contains(&self.rolloff_factor) {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "rolloff_factor",
                detail: "距离衰减因子必须位于 0.0 至 3.0 之间".to_owned(),
            });
        }
        if !(0.0..=18.0).contains(&self.max_proximity_boost_db) {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "max_proximity_boost_db",
                detail: "最大近场低频补偿增益必须位于 0.0 至 18.0 dB 之间".to_owned(),
            });
        }
        if !(0.0..=2.0).contains(&self.air_absorption_db_per_m_at_8khz) {
            return Err(BinauralHrtfError::OutOfRangeParameter {
                field: "air_absorption_db_per_m_at_8khz",
                detail: "空气高频吸收系数必须位于 0.0 至 2.0 dB/m 之间".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NearFieldCompensation {
    pub clamped_distance_m: f64,
    pub left_ear_distance_m: f64,
    pub right_ear_distance_m: f64,
    pub distance_attenuation_db: f64,
    pub parallax_left_gain_db: f64,
    pub parallax_right_gain_db: f64,
    pub parallax_ild_boost_db: f64,
    pub low_freq_proximity_boost_db: f64,
}

pub fn compute_near_field_compensation(
    direction: SphericalDirection,
    head_config: &AcousticHeadConfig,
    near_field_config: &NearFieldConfig,
) -> Result<NearFieldCompensation, BinauralHrtfError> {
    head_config.validate()?;
    near_field_config.validate(head_config.head_radius_m)?;
    let clamped_distance_m = direction.distance_m.max(near_field_config.min_distance_m);
    let clamped_dir = SphericalDirection {
        distance_m: clamped_distance_m,
        ..direction
    };
    let pos = clamped_dir.to_cartesian();
    let left_ear_pos = Vec3 {
        x: -head_config.head_radius_m,
        y: 0.0,
        z: 0.0,
    };
    let right_ear_pos = Vec3 {
        x: head_config.head_radius_m,
        y: 0.0,
        z: 0.0,
    };
    let left_ear_distance_m = pos.distance(left_ear_pos).max(1e-4);
    let right_ear_distance_m = pos.distance(right_ear_pos).max(1e-4);

    let distance_gain = (near_field_config.reference_distance_m
        / (near_field_config.reference_distance_m
            + near_field_config.rolloff_factor
                * (clamped_distance_m - near_field_config.reference_distance_m).max(0.0)))
    .clamp(1e-6, 1.0);
    let near_boost_linear = if clamped_distance_m < near_field_config.reference_distance_m {
        (near_field_config.reference_distance_m / clamped_distance_m).powf(0.5)
    } else {
        1.0
    };
    let distance_attenuation_db = linear_to_db(distance_gain * near_boost_linear);

    let parallax_left_gain_db = linear_to_db(clamped_distance_m / left_ear_distance_m);
    let parallax_right_gain_db = linear_to_db(clamped_distance_m / right_ear_distance_m);
    let parallax_ild_boost_db = parallax_right_gain_db - parallax_left_gain_db;

    let low_freq_proximity_boost_db = if clamped_distance_m < near_field_config.reference_distance_m
    {
        let closeness = (near_field_config.reference_distance_m / clamped_distance_m - 1.0)
            / (near_field_config.reference_distance_m / near_field_config.min_distance_m - 1.0)
                .max(1e-6);
        (closeness.clamp(0.0, 1.0)) * near_field_config.max_proximity_boost_db
    } else {
        0.0
    };

    Ok(NearFieldCompensation {
        clamped_distance_m,
        left_ear_distance_m,
        right_ear_distance_m,
        distance_attenuation_db,
        parallax_left_gain_db,
        parallax_right_gain_db,
        parallax_ild_boost_db,
        low_freq_proximity_boost_db,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CombinedBandGain {
    pub freq_hz: u32,
    pub left_total_db: f64,
    pub right_total_db: f64,
    pub total_ild_db: f64,
    pub left_linear: f64,
    pub right_linear: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BinauralRenderFrame {
    pub head_local_cartesian: Vec3,
    pub head_local_spherical: SphericalDirection,
    pub itd: ItdComputation,
    pub near_field: NearFieldCompensation,
    pub ild_bands: BTreeMap<u32, IldBandResponse>,
    pub combined_bands: BTreeMap<u32, CombinedBandGain>,
    pub broadband_ild_db: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BinauralHrtfSpecEngine {
    head_config: AcousticHeadConfig,
    near_field_config: NearFieldConfig,
    ild_table: HrtfIldLookupTable,
}

impl BinauralHrtfSpecEngine {
    pub fn new(
        head_config: AcousticHeadConfig,
        near_field_config: NearFieldConfig,
        ild_table: HrtfIldLookupTable,
    ) -> Result<Self, BinauralHrtfError> {
        head_config.validate()?;
        near_field_config.validate(head_config.head_radius_m)?;
        if ild_table.elevation_node_count() == 0 {
            return Err(BinauralHrtfError::EmptyLookupTable);
        }
        Ok(Self {
            head_config,
            near_field_config,
            ild_table,
        })
    }

    pub fn with_default_spherical_table(
        head_config: AcousticHeadConfig,
        near_field_config: NearFieldConfig,
    ) -> Result<Self, BinauralHrtfError> {
        let table = HrtfIldLookupTable::build_brown_duda_spherical_table(&head_config, 15, 15)?;
        Self::new(head_config, near_field_config, table)
    }

    pub fn head_config(&self) -> &AcousticHeadConfig {
        &self.head_config
    }

    pub fn near_field_config(&self) -> &NearFieldConfig {
        &self.near_field_config
    }

    pub fn ild_table(&self) -> &HrtfIldLookupTable {
        &self.ild_table
    }

    pub fn evaluate_world_source(
        &self,
        source_world_pos: Vec3,
        head_pose: &HeadTrackingPose,
    ) -> Result<BinauralRenderFrame, BinauralHrtfError> {
        let head_local_cartesian = head_pose.world_to_head_local(source_world_pos)?;
        let head_local_spherical = SphericalDirection::from_cartesian(head_local_cartesian)?;
        let itd = compute_woodworth_itd(head_local_spherical, &self.head_config)?;
        let near_field = compute_near_field_compensation(
            head_local_spherical,
            &self.head_config,
            &self.near_field_config,
        )?;
        let ild_bands = self.ild_table.query_all_bands(
            head_local_spherical.azimuth_deg,
            head_local_spherical.elevation_deg,
        )?;
        let extra_distance =
            (near_field.clamped_distance_m - self.near_field_config.reference_distance_m).max(0.0);

        let mut combined_bands = BTreeMap::new();
        let mut ild_sum = 0.0;
        for (&freq_hz, band) in &ild_bands {
            let low_freq_weight = if freq_hz <= 250 {
                1.0
            } else if freq_hz <= 1_000 {
                (1_000.0 - f64::from(freq_hz)) / 750.0
            } else {
                0.0
            };
            let air_atten_db = -self.near_field_config.air_absorption_db_per_m_at_8khz
                * extra_distance
                * (f64::from(freq_hz) / 8_000.0).powf(1.5);
            let proximity_db = near_field.low_freq_proximity_boost_db * low_freq_weight;
            let left_total_db = band.left_gain_db
                + near_field.distance_attenuation_db
                + near_field.parallax_left_gain_db
                + proximity_db
                + air_atten_db;
            let right_total_db = band.right_gain_db
                + near_field.distance_attenuation_db
                + near_field.parallax_right_gain_db
                + proximity_db
                + air_atten_db;
            let total_ild_db = right_total_db - left_total_db;
            ild_sum += total_ild_db;
            combined_bands.insert(
                freq_hz,
                CombinedBandGain {
                    freq_hz,
                    left_total_db,
                    right_total_db,
                    total_ild_db,
                    left_linear: db_to_linear(left_total_db),
                    right_linear: db_to_linear(right_total_db),
                },
            );
        }
        let broadband_ild_db = if combined_bands.is_empty() {
            0.0
        } else {
            ild_sum / (combined_bands.len() as f64)
        };
        Ok(BinauralRenderFrame {
            head_local_cartesian,
            head_local_spherical,
            itd,
            near_field,
            ild_bands,
            combined_bands,
            broadband_ild_db,
        })
    }
}
