use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const EPSILON: f64 = 1.0e-9;
const MAX_SOURCES: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeadTrackerError {
    InvalidValue(&'static str),
    InvalidAddress(String),
    SampleOrder { previous_ms: u64, current_ms: u64 },
    Timeout { elapsed_ms: u64, limit_ms: u64 },
    CalibrationEmpty,
    UnknownSource(String),
    SourceMuted(String),
    CapacityExceeded { limit: usize },
    MissingField(&'static str),
}

impl fmt::Display for HeadTrackerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidValue(name) => write!(f, "参数取值无效: {}", name),
            Self::InvalidAddress(addr) => write!(f, "协议地址格式无效: {}", addr),
            Self::SampleOrder {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "采样时间戳乱序: 上一帧 {} 毫秒，当前帧 {} 毫秒",
                previous_ms, current_ms
            ),
            Self::Timeout {
                elapsed_ms,
                limit_ms,
            } => write!(
                f,
                "头部追踪信号超时: 已间隔 {} 毫秒，上限 {} 毫秒",
                elapsed_ms, limit_ms
            ),
            Self::CalibrationEmpty => write!(f, "零偏校准采样集合为空"),
            Self::UnknownSource(id) => write!(f, "未注册的追踪源: {}", id),
            Self::SourceMuted(id) => write!(f, "追踪源已静音禁用: {}", id),
            Self::CapacityExceeded { limit } => write!(f, "追踪源数量超过上限: {}", limit),
            Self::MissingField(name) => write!(f, "缺少必要字段: {}", name),
        }
    }
}

impl Error for HeadTrackerError {}

fn ensure_finite(value: f64, label: &'static str) -> Result<f64, HeadTrackerError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(HeadTrackerError::InvalidValue(label))
    }
}

fn wrap_deg_180(angle_deg: f64) -> f64 {
    let mut a = angle_deg % 360.0;
    if a >= 180.0 {
        a -= 360.0;
    } else if a < -180.0 {
        a += 360.0;
    }
    if a.abs() < EPSILON { 0.0 } else { a }
}

fn clamp_unit(v: f64) -> f64 {
    v.clamp(-1.0, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn validate(&self, label: &'static str) -> Result<(), HeadTrackerError> {
        ensure_finite(self.x, label)?;
        ensure_finite(self.y, label)?;
        ensure_finite(self.z, label)?;
        Ok(())
    }

    pub fn norm(&self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn normalized(&self) -> Result<Self, HeadTrackerError> {
        self.validate("向量")?;
        let n = self.norm();
        if n <= EPSILON {
            return Err(HeadTrackerError::InvalidValue("零向量无法归一化"));
        }
        Ok(Self {
            x: self.x / n,
            y: self.y / n,
            z: self.z / n,
        })
    }

    pub fn dot(&self, rhs: &Self) -> f64 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    pub fn cross(&self, rhs: &Self) -> Self {
        Self {
            x: self.y * rhs.z - self.z * rhs.y,
            y: self.z * rhs.x - self.x * rhs.z,
            z: self.x * rhs.y - self.y * rhs.x,
        }
    }

    pub fn scale(&self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
            z: self.z * factor,
        }
    }

    pub fn add(&self, rhs: &Self) -> Self {
        Self {
            x: self.x + rhs.x,
            y: self.y + rhs.y,
            z: self.z + rhs.z,
        }
    }

    pub fn sub(&self, rhs: &Self) -> Self {
        Self {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
            z: self.z - rhs.z,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerDeg {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
}

impl EulerDeg {
    pub fn new(yaw_deg: f64, pitch_deg: f64, roll_deg: f64) -> Self {
        Self {
            yaw_deg,
            pitch_deg,
            roll_deg,
        }
    }

    pub fn validate(&self) -> Result<(), HeadTrackerError> {
        ensure_finite(self.yaw_deg, "偏航角")?;
        ensure_finite(self.pitch_deg, "俯仰角")?;
        ensure_finite(self.roll_deg, "滚转角")?;
        Ok(())
    }

    pub fn normalized(&self) -> Result<Self, HeadTrackerError> {
        self.validate()?;
        Ok(Self {
            yaw_deg: wrap_deg_180(self.yaw_deg),
            pitch_deg: wrap_deg_180(self.pitch_deg),
            roll_deg: wrap_deg_180(self.roll_deg),
        })
    }

    pub fn delta_shortest(&self, target: &Self) -> Result<Self, HeadTrackerError> {
        self.validate()?;
        target.validate()?;
        Ok(Self {
            yaw_deg: wrap_deg_180(target.yaw_deg - self.yaw_deg),
            pitch_deg: wrap_deg_180(target.pitch_deg - self.pitch_deg),
            roll_deg: wrap_deg_180(target.roll_deg - self.roll_deg),
        })
    }

    pub fn clamped(&self, pitch_limit_deg: f64, roll_limit_deg: f64) -> Self {
        Self {
            yaw_deg: wrap_deg_180(self.yaw_deg),
            pitch_deg: self.pitch_deg.clamp(-pitch_limit_deg, pitch_limit_deg),
            roll_deg: self.roll_deg.clamp(-roll_limit_deg, roll_limit_deg),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quat {
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Quat {
    pub fn identity() -> Self {
        Self {
            w: 1.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn new(w: f64, x: f64, y: f64, z: f64) -> Self {
        Self { w, x, y, z }
    }

    pub fn validate(&self) -> Result<(), HeadTrackerError> {
        ensure_finite(self.w, "四元数实部")?;
        ensure_finite(self.x, "四元数虚部X")?;
        ensure_finite(self.y, "四元数虚部Y")?;
        ensure_finite(self.z, "四元数虚部Z")?;
        Ok(())
    }

    pub fn normalized(&self) -> Result<Self, HeadTrackerError> {
        self.validate()?;
        let n = (self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
        if n <= EPSILON {
            return Err(HeadTrackerError::InvalidValue("零四元数无法归一化"));
        }
        let sign = if self.w < 0.0 { -1.0 } else { 1.0 };
        Ok(Self {
            w: (self.w / n) * sign,
            x: (self.x / n) * sign,
            y: (self.y / n) * sign,
            z: (self.z / n) * sign,
        })
    }

    pub fn conjugate(&self) -> Self {
        Self {
            w: self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }

    pub fn multiply(&self, rhs: &Self) -> Self {
        Self {
            w: self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z,
            x: self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y,
            y: self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x,
            z: self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w,
        }
    }

    pub fn dot(&self, rhs: &Self) -> f64 {
        self.w * rhs.w + self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    pub fn angular_distance_deg(&self, rhs: &Self) -> Result<f64, HeadTrackerError> {
        let a = self.normalized()?;
        let b = rhs.normalized()?;
        let d = clamp_unit(a.dot(&b).abs());
        Ok((2.0 * d.acos()).to_degrees())
    }

    pub fn slerp(&self, target: &Self, t: f64) -> Result<Self, HeadTrackerError> {
        ensure_finite(t, "插值系数")?;
        let alpha = t.clamp(0.0, 1.0);
        let a = self.normalized()?;
        let mut b = target.normalized()?;
        let mut dot = a.dot(&b);
        if dot < 0.0 {
            dot = -dot;
            b = Self {
                w: -b.w,
                x: -b.x,
                y: -b.y,
                z: -b.z,
            };
        }
        if dot > 0.9995 {
            return Self {
                w: a.w + alpha * (b.w - a.w),
                x: a.x + alpha * (b.x - a.x),
                y: a.y + alpha * (b.y - a.y),
                z: a.z + alpha * (b.z - a.z),
            }
            .normalized();
        }
        let theta_0 = clamp_unit(dot).acos();
        let theta = theta_0 * alpha;
        let sin_theta = theta.sin();
        let sin_theta_0 = theta_0.sin();
        let s0 = theta.cos() - dot * sin_theta / sin_theta_0;
        let s1 = sin_theta / sin_theta_0;
        Self {
            w: s0 * a.w + s1 * b.w,
            x: s0 * a.x + s1 * b.x,
            y: s0 * a.y + s1 * b.y,
            z: s0 * a.z + s1 * b.z,
        }
        .normalized()
    }

    pub fn from_euler_ypr_deg(euler: &EulerDeg) -> Result<Self, HeadTrackerError> {
        euler.validate()?;
        let hy = (euler.yaw_deg.to_radians()) * 0.5;
        let hp = (euler.pitch_deg.to_radians()) * 0.5;
        let hr = (euler.roll_deg.to_radians()) * 0.5;
        let cy = hy.cos();
        let sy = hy.sin();
        let cp = hp.cos();
        let sp = hp.sin();
        let cr = hr.cos();
        let sr = hr.sin();
        let qy = Self::new(cy, 0.0, sy, 0.0);
        let qp = Self::new(cp, sp, 0.0, 0.0);
        let qr = Self::new(cr, 0.0, 0.0, sr);
        qy.multiply(&qp).multiply(&qr).normalized()
    }

    pub fn to_euler_ypr_deg(&self) -> Result<EulerDeg, HeadTrackerError> {
        let q = self.normalized()?;
        let sin_p = 2.0 * (q.w * q.x - q.y * q.z);
        let pitch_rad = clamp_unit(sin_p).asin();
        let yaw_rad = (2.0 * (q.w * q.y + q.x * q.z)).atan2(1.0 - 2.0 * (q.x * q.x + q.y * q.y));
        let roll_rad = (2.0 * (q.w * q.z + q.x * q.y)).atan2(1.0 - 2.0 * (q.x * q.x + q.z * q.z));
        EulerDeg::new(
            yaw_rad.to_degrees(),
            pitch_rad.to_degrees(),
            roll_rad.to_degrees(),
        )
        .normalized()
    }

    pub fn to_matrix_row_major(&self) -> Result<[f64; 9], HeadTrackerError> {
        let q = self.normalized()?;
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
            1.0 - 2.0 * (yy + zz),
            2.0 * (xy - wz),
            2.0 * (xz + wy),
            2.0 * (xy + wz),
            1.0 - 2.0 * (xx + zz),
            2.0 * (yz - wx),
            2.0 * (xz - wy),
            2.0 * (yz + wx),
            1.0 - 2.0 * (xx + yy),
        ])
    }

    pub fn rotate_vec3(&self, v: Vec3) -> Result<Vec3, HeadTrackerError> {
        let q = self.normalized()?;
        v.validate("待旋转向量")?;
        let p = Self::new(0.0, v.x, v.y, v.z);
        let r = q.multiply(&p).multiply(&q.conjugate());
        Ok(Vec3::new(r.x, r.y, r.z))
    }

    pub fn from_gyro_step_deg(gyro_dps: Vec3, dt_sec: f64) -> Result<Self, HeadTrackerError> {
        gyro_dps.validate("陀螺仪角速度")?;
        ensure_finite(dt_sec, "时间步长")?;
        if dt_sec < 0.0 {
            return Err(HeadTrackerError::InvalidValue("时间步长为负"));
        }
        let step_euler = EulerDeg::new(
            gyro_dps.y * dt_sec,
            gyro_dps.x * dt_sec,
            gyro_dps.z * dt_sec,
        );
        Self::from_euler_ypr_deg(&step_euler)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackerProtocol {
    OscUdp,
    ImuSerial,
    ImuBle,
    CombinedOscImu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackerSourceHealth {
    Active,
    Stale,
    Fault,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisConvention {
    pub yaw_sign: f64,
    pub pitch_sign: f64,
    pub roll_sign: f64,
    pub yaw_offset_deg: f64,
    pub pitch_offset_deg: f64,
    pub roll_offset_deg: f64,
}

impl AxisConvention {
    pub fn default_right_handed() -> Self {
        Self {
            yaw_sign: 1.0,
            pitch_sign: 1.0,
            roll_sign: 1.0,
            yaw_offset_deg: 0.0,
            pitch_offset_deg: 0.0,
            roll_offset_deg: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), HeadTrackerError> {
        for (sign, label) in [
            (self.yaw_sign, "偏航轴符号"),
            (self.pitch_sign, "俯仰轴符号"),
            (self.roll_sign, "滚转轴符号"),
        ] {
            if sign != 1.0 && sign != -1.0 {
                return Err(HeadTrackerError::InvalidValue(label));
            }
        }
        ensure_finite(self.yaw_offset_deg, "偏航偏移角")?;
        ensure_finite(self.pitch_offset_deg, "俯仰偏移角")?;
        ensure_finite(self.roll_offset_deg, "滚转偏移角")?;
        Ok(())
    }

    pub fn apply(&self, raw: &EulerDeg) -> Result<EulerDeg, HeadTrackerError> {
        self.validate()?;
        raw.validate()?;
        EulerDeg::new(
            raw.yaw_deg * self.yaw_sign + self.yaw_offset_deg,
            raw.pitch_deg * self.pitch_sign + self.pitch_offset_deg,
            raw.roll_deg * self.roll_sign + self.roll_offset_deg,
        )
        .normalized()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscMappingConfig {
    pub address_ypr: String,
    pub address_quat: String,
    pub udp_port: u16,
    pub order_indices: [usize; 3],
    pub axis: AxisConvention,
}

impl OscMappingConfig {
    pub fn default_spec() -> Self {
        Self {
            address_ypr: "/ypr".to_string(),
            address_quat: "/quaternion".to_string(),
            udp_port: 9000,
            order_indices: [0, 1, 2],
            axis: AxisConvention::default_right_handed(),
        }
    }

    fn validate_address(addr: &str) -> Result<(), HeadTrackerError> {
        if addr.is_empty() || !addr.starts_with('/') || addr.chars().any(char::is_whitespace) {
            return Err(HeadTrackerError::InvalidAddress(addr.to_string()));
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), HeadTrackerError> {
        Self::validate_address(&self.address_ypr)?;
        Self::validate_address(&self.address_quat)?;
        if self.udp_port == 0 {
            return Err(HeadTrackerError::InvalidValue("监听端口不可为零"));
        }
        let mut seen = BTreeSet::new();
        for idx in self.order_indices {
            if idx > 2 || !seen.insert(idx) {
                return Err(HeadTrackerError::InvalidValue("轴映射索引必须是0到2的排列"));
            }
        }
        self.axis.validate()?;
        Ok(())
    }

    pub fn map_osc_ypr(&self, values: &[f64]) -> Result<EulerDeg, HeadTrackerError> {
        self.validate()?;
        if values.len() < 3 {
            return Err(HeadTrackerError::MissingField("欧拉角三元组"));
        }
        let raw = EulerDeg::new(
            values[self.order_indices[0]],
            values[self.order_indices[1]],
            values[self.order_indices[2]],
        );
        self.axis.apply(&raw)
    }

    pub fn map_osc_quat(&self, values: &[f64]) -> Result<Quat, HeadTrackerError> {
        self.validate()?;
        if values.len() < 4 {
            return Err(HeadTrackerError::MissingField("四元数四元组"));
        }
        let q = Quat::new(values[0], values[1], values[2], values[3]).normalized()?;
        let euler = q.to_euler_ypr_deg()?;
        let mapped = self.axis.apply(&euler)?;
        Quat::from_euler_ypr_deg(&mapped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImuSample {
    pub timestamp_ms: u64,
    pub gyro_dps: Vec3,
    pub accel_g: Vec3,
    pub mag_ut: Option<Vec3>,
}

impl ImuSample {
    pub fn validate(&self) -> Result<(), HeadTrackerError> {
        self.gyro_dps.validate("陀螺仪角速度")?;
        self.accel_g.validate("加速度计向量")?;
        if let Some(mag) = self.mag_ut {
            mag.validate("磁力计向量")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FusionConfig {
    pub complementary_alpha: f64,
    pub osc_blend_weight: f64,
    pub max_dt_ms: u64,
    pub stale_timeout_ms: u64,
    pub drift_deadzone_dps: f64,
    pub drift_correction_rate: f64,
    pub pitch_clamp_deg: f64,
    pub roll_clamp_deg: f64,
    pub slerp_smoothing: f64,
}

impl FusionConfig {
    pub fn default_spec() -> Self {
        Self {
            complementary_alpha: 0.96,
            osc_blend_weight: 0.35,
            max_dt_ms: 200,
            stale_timeout_ms: 1000,
            drift_deadzone_dps: 0.35,
            drift_correction_rate: 0.02,
            pitch_clamp_deg: 85.0,
            roll_clamp_deg: 90.0,
            slerp_smoothing: 0.5,
        }
    }

    pub fn validate(&self) -> Result<(), HeadTrackerError> {
        ensure_finite(self.complementary_alpha, "互补滤波权重")?;
        if !(0.0..=1.0).contains(&self.complementary_alpha) {
            return Err(HeadTrackerError::InvalidValue("互补滤波权重超出范围"));
        }
        ensure_finite(self.osc_blend_weight, "外部姿态融合权重")?;
        if !(0.0..=1.0).contains(&self.osc_blend_weight) {
            return Err(HeadTrackerError::InvalidValue("外部姿态融合权重超出范围"));
        }
        if self.max_dt_ms == 0 {
            return Err(HeadTrackerError::InvalidValue("最大采样间隔不可为零"));
        }
        if self.stale_timeout_ms < self.max_dt_ms {
            return Err(HeadTrackerError::InvalidValue(
                "超时阈值不得小于最大采样间隔",
            ));
        }
        ensure_finite(self.drift_deadzone_dps, "漂移死区角速度")?;
        if self.drift_deadzone_dps < 0.0 {
            return Err(HeadTrackerError::InvalidValue("漂移死区角速度不可为负"));
        }
        ensure_finite(self.drift_correction_rate, "漂移收敛速率")?;
        if !(0.0..=1.0).contains(&self.drift_correction_rate) {
            return Err(HeadTrackerError::InvalidValue("漂移收敛速率超出范围"));
        }
        ensure_finite(self.pitch_clamp_deg, "俯仰限幅角")?;
        if !(1.0..=89.5).contains(&self.pitch_clamp_deg) {
            return Err(HeadTrackerError::InvalidValue("俯仰限幅角超出范围"));
        }
        ensure_finite(self.roll_clamp_deg, "滚转限幅角")?;
        if !(1.0..=180.0).contains(&self.roll_clamp_deg) {
            return Err(HeadTrackerError::InvalidValue("滚转限幅角超出范围"));
        }
        ensure_finite(self.slerp_smoothing, "球面插值平滑系数")?;
        if !(0.0..=1.0).contains(&self.slerp_smoothing) {
            return Err(HeadTrackerError::InvalidValue("球面插值平滑系数超出范围"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftZeroState {
    pub reference_quat: Quat,
    pub yaw_drift_accum_deg: f64,
    pub bias_dps: Vec3,
    pub recenter_count: u64,
    pub last_recenter_ms: u64,
}

impl DriftZeroState {
    pub fn initial() -> Self {
        Self {
            reference_quat: Quat::identity(),
            yaw_drift_accum_deg: 0.0,
            bias_dps: Vec3::zero(),
            recenter_count: 0,
            last_recenter_ms: 0,
        }
    }

    pub fn calibrate_bias(&mut self, samples: &[ImuSample]) -> Result<Vec3, HeadTrackerError> {
        if samples.is_empty() {
            return Err(HeadTrackerError::CalibrationEmpty);
        }
        let mut sum = Vec3::zero();
        for sample in samples {
            sample.validate()?;
            sum = sum.add(&sample.gyro_dps);
        }
        let count = samples.len() as f64;
        self.bias_dps = sum.scale(1.0 / count);
        Ok(self.bias_dps)
    }

    pub fn recenter(
        &mut self,
        current_raw: Quat,
        timestamp_ms: u64,
    ) -> Result<(), HeadTrackerError> {
        self.reference_quat = current_raw.normalized()?;
        self.yaw_drift_accum_deg = 0.0;
        self.recenter_count += 1;
        self.last_recenter_ms = timestamp_ms;
        Ok(())
    }

    pub fn apply_relative(&self, current_raw: Quat) -> Result<Quat, HeadTrackerError> {
        let raw = current_raw.normalized()?;
        let base_inv = self.reference_quat.conjugate();
        base_inv.multiply(&raw).normalized()
    }

    pub fn update_slow_drift(
        &mut self,
        dt_sec: f64,
        corrected_gyro_dps: Vec3,
        config: &FusionConfig,
    ) -> f64 {
        if corrected_gyro_dps.norm() <= config.drift_deadzone_dps {
            let delta = corrected_gyro_dps.y * dt_sec * config.drift_correction_rate;
            self.yaw_drift_accum_deg = wrap_deg_180(self.yaw_drift_accum_deg + delta);
        }
        self.yaw_drift_accum_deg
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralRotationFrame {
    pub timestamp_ms: u64,
    pub head_quat: Quat,
    pub relative_euler_deg: EulerDeg,
    pub matrix_row_major: [f64; 9],
    pub yaw_drift_applied_deg: f64,
    pub source_protocol: TrackerProtocol,
}

impl BinauralRotationFrame {
    pub fn transform_source_dir(&self, source_world: Vec3) -> Result<Vec3, HeadTrackerError> {
        self.head_quat.conjugate().rotate_vec3(source_world)
    }
}

#[derive(Debug, Clone)]
pub struct HeadTrackerFusionEngine {
    config: FusionConfig,
    osc_mapping: OscMappingConfig,
    drift: DriftZeroState,
    raw_quat: Quat,
    output_quat: Quat,
    last_timestamp_ms: Option<u64>,
    last_frame: Option<BinauralRotationFrame>,
    source_health: BTreeMap<String, TrackerSourceHealth>,
    source_last_seen_ms: BTreeMap<String, u64>,
    muted_sources: BTreeSet<String>,
    total_frames: u64,
}

impl HeadTrackerFusionEngine {
    pub fn new(
        config: FusionConfig,
        osc_mapping: OscMappingConfig,
    ) -> Result<Self, HeadTrackerError> {
        config.validate()?;
        osc_mapping.validate()?;
        Ok(Self {
            config,
            osc_mapping,
            drift: DriftZeroState::initial(),
            raw_quat: Quat::identity(),
            output_quat: Quat::identity(),
            last_timestamp_ms: None,
            last_frame: None,
            source_health: BTreeMap::new(),
            source_last_seen_ms: BTreeMap::new(),
            muted_sources: BTreeSet::new(),
            total_frames: 0,
        })
    }

    pub fn register_source(&mut self, source_id: &str) -> Result<(), HeadTrackerError> {
        if source_id.trim().is_empty() {
            return Err(HeadTrackerError::MissingField("追踪源标识"));
        }
        if !self.source_health.contains_key(source_id) && self.source_health.len() >= MAX_SOURCES {
            return Err(HeadTrackerError::CapacityExceeded { limit: MAX_SOURCES });
        }
        self.source_health
            .insert(source_id.to_string(), TrackerSourceHealth::Active);
        Ok(())
    }

    pub fn set_source_muted(
        &mut self,
        source_id: &str,
        muted: bool,
    ) -> Result<(), HeadTrackerError> {
        if !self.source_health.contains_key(source_id) {
            return Err(HeadTrackerError::UnknownSource(source_id.to_string()));
        }
        if muted {
            self.muted_sources.insert(source_id.to_string());
        } else {
            self.muted_sources.remove(source_id);
        }
        Ok(())
    }

    pub fn source_health(&self, source_id: &str) -> Option<TrackerSourceHealth> {
        self.source_health.get(source_id).copied()
    }

    pub fn active_source_count(&self) -> usize {
        self.source_health
            .iter()
            .filter(|(id, state)| {
                **state == TrackerSourceHealth::Active && !self.muted_sources.contains(*id)
            })
            .count()
    }

    pub fn calibrate_gyro_bias(&mut self, samples: &[ImuSample]) -> Result<Vec3, HeadTrackerError> {
        self.drift.calibrate_bias(samples)
    }

    pub fn recenter_now(&mut self, timestamp_ms: u64) -> Result<(), HeadTrackerError> {
        self.drift.recenter(self.raw_quat, timestamp_ms)?;
        self.output_quat = Quat::identity();
        Ok(())
    }

    pub fn current_frame(&self) -> Option<&BinauralRotationFrame> {
        self.last_frame.as_ref()
    }

    pub fn recenter_count(&self) -> u64 {
        self.drift.recenter_count
    }

    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    pub fn bias_dps(&self) -> Vec3 {
        self.drift.bias_dps
    }

    fn verify_source_ready(&self, source_id: &str) -> Result<(), HeadTrackerError> {
        if !self.source_health.contains_key(source_id) {
            return Err(HeadTrackerError::UnknownSource(source_id.to_string()));
        }
        if self.muted_sources.contains(source_id) {
            return Err(HeadTrackerError::SourceMuted(source_id.to_string()));
        }
        Ok(())
    }

    fn advance_timestamp(&mut self, timestamp_ms: u64) -> Result<f64, HeadTrackerError> {
        if let Some(prev) = self.last_timestamp_ms {
            if timestamp_ms < prev {
                return Err(HeadTrackerError::SampleOrder {
                    previous_ms: prev,
                    current_ms: timestamp_ms,
                });
            }
            let elapsed = timestamp_ms - prev;
            if elapsed > self.config.stale_timeout_ms {
                return Err(HeadTrackerError::Timeout {
                    elapsed_ms: elapsed,
                    limit_ms: self.config.stale_timeout_ms,
                });
            }
            let dt_ms = elapsed.min(self.config.max_dt_ms);
            self.last_timestamp_ms = Some(timestamp_ms);
            Ok(dt_ms as f64 / 1000.0)
        } else {
            self.last_timestamp_ms = Some(timestamp_ms);
            Ok(0.0)
        }
    }

    fn estimate_accel_pitch_roll(accel_g: Vec3) -> Result<(f64, f64), HeadTrackerError> {
        let a = accel_g.normalized()?;
        let pitch_rad = clamp_unit(a.z).asin();
        let roll_rad = (-a.x).atan2(a.y);
        Ok((pitch_rad.to_degrees(), roll_rad.to_degrees()))
    }

    fn finalize_frame(
        &mut self,
        source_id: &str,
        timestamp_ms: u64,
        protocol: TrackerProtocol,
    ) -> Result<BinauralRotationFrame, HeadTrackerError> {
        let relative = self.drift.apply_relative(self.raw_quat)?;
        let rel_euler = relative.to_euler_ypr_deg()?;
        let yaw_corrected = wrap_deg_180(rel_euler.yaw_deg - self.drift.yaw_drift_accum_deg);
        let clamped = EulerDeg::new(yaw_corrected, rel_euler.pitch_deg, rel_euler.roll_deg)
            .clamped(self.config.pitch_clamp_deg, self.config.roll_clamp_deg);
        let target_quat = Quat::from_euler_ypr_deg(&clamped)?;
        self.output_quat = if self.total_frames == 0 {
            target_quat
        } else {
            self.output_quat
                .slerp(&target_quat, self.config.slerp_smoothing)?
        };
        let inv_matrix = self.output_quat.conjugate().to_matrix_row_major()?;
        let out_euler = self.output_quat.to_euler_ypr_deg()?;
        let frame = BinauralRotationFrame {
            timestamp_ms,
            head_quat: self.output_quat,
            relative_euler_deg: out_euler,
            matrix_row_major: inv_matrix,
            yaw_drift_applied_deg: self.drift.yaw_drift_accum_deg,
            source_protocol: protocol,
        };
        self.source_health
            .insert(source_id.to_string(), TrackerSourceHealth::Active);
        self.source_last_seen_ms
            .insert(source_id.to_string(), timestamp_ms);
        self.last_frame = Some(frame.clone());
        self.total_frames += 1;
        Ok(frame)
    }

    pub fn ingest_imu(
        &mut self,
        source_id: &str,
        sample: ImuSample,
    ) -> Result<BinauralRotationFrame, HeadTrackerError> {
        self.verify_source_ready(source_id)?;
        sample.validate()?;
        let dt_sec = self.advance_timestamp(sample.timestamp_ms)?;
        let corrected_gyro = sample.gyro_dps.sub(&self.drift.bias_dps);
        let step_q = Quat::from_gyro_step_deg(corrected_gyro, dt_sec)?;
        let predicted = self.raw_quat.multiply(&step_q).normalized()?;
        let fused = if sample.accel_g.norm() > EPSILON {
            let (accel_pitch, accel_roll) = Self::estimate_accel_pitch_roll(sample.accel_g)?;
            let pred_euler = predicted.to_euler_ypr_deg()?;
            let mut yaw_ref = pred_euler.yaw_deg;
            if let Some(mag) = sample.mag_ut
                && mag.norm() > EPSILON
            {
                let m = mag.normalized()?;
                yaw_ref = (-m.x).atan2(m.z).to_degrees();
            }
            let accel_mag_euler = EulerDeg::new(yaw_ref, accel_pitch, accel_roll);
            let accel_mag_q = Quat::from_euler_ypr_deg(&accel_mag_euler)?;
            let corr_weight = 1.0 - self.config.complementary_alpha;
            predicted.slerp(&accel_mag_q, corr_weight)?
        } else {
            predicted
        };
        self.drift
            .update_slow_drift(dt_sec, corrected_gyro, &self.config);
        self.raw_quat = fused;
        let protocol = if self.source_health.len() > 1 {
            TrackerProtocol::CombinedOscImu
        } else {
            TrackerProtocol::ImuSerial
        };
        self.finalize_frame(source_id, sample.timestamp_ms, protocol)
    }

    pub fn ingest_osc_ypr(
        &mut self,
        source_id: &str,
        timestamp_ms: u64,
        values: &[f64],
        confidence: f64,
    ) -> Result<BinauralRotationFrame, HeadTrackerError> {
        self.verify_source_ready(source_id)?;
        ensure_finite(confidence, "置信度")?;
        if !(0.0..=1.0).contains(&confidence) {
            return Err(HeadTrackerError::InvalidValue("置信度超出范围"));
        }
        let _dt_sec = self.advance_timestamp(timestamp_ms)?;
        let mapped = self.osc_mapping.map_osc_ypr(values)?;
        let osc_q = Quat::from_euler_ypr_deg(&mapped)?;
        let w = self.config.osc_blend_weight * confidence;
        self.raw_quat = if self.total_frames == 0 {
            osc_q
        } else {
            self.raw_quat.slerp(&osc_q, w)?
        };
        self.finalize_frame(source_id, timestamp_ms, TrackerProtocol::OscUdp)
    }

    pub fn ingest_osc_quat(
        &mut self,
        source_id: &str,
        timestamp_ms: u64,
        values: &[f64],
        confidence: f64,
    ) -> Result<BinauralRotationFrame, HeadTrackerError> {
        self.verify_source_ready(source_id)?;
        ensure_finite(confidence, "置信度")?;
        if !(0.0..=1.0).contains(&confidence) {
            return Err(HeadTrackerError::InvalidValue("置信度超出范围"));
        }
        let _dt_sec = self.advance_timestamp(timestamp_ms)?;
        let osc_q = self.osc_mapping.map_osc_quat(values)?;
        let w = self.config.osc_blend_weight * confidence;
        self.raw_quat = if self.total_frames == 0 {
            osc_q
        } else {
            self.raw_quat.slerp(&osc_q, w)?
        };
        self.finalize_frame(source_id, timestamp_ms, TrackerProtocol::OscUdp)
    }

    pub fn check_timeout(&mut self, now_ms: u64) -> Result<Vec<String>, HeadTrackerError> {
        let mut stale_ids = Vec::new();
        for (id, last_ms) in &self.source_last_seen_ms {
            if now_ms < *last_ms {
                return Err(HeadTrackerError::SampleOrder {
                    previous_ms: *last_ms,
                    current_ms: now_ms,
                });
            }
            if now_ms - *last_ms > self.config.stale_timeout_ms {
                stale_ids.push(id.clone());
            }
        }
        for id in &stale_ids {
            self.source_health
                .insert(id.clone(), TrackerSourceHealth::Stale);
        }
        Ok(stale_ids)
    }

    pub fn rotate_scene_sources(
        &self,
        sources_world: &BTreeMap<String, Vec3>,
    ) -> Result<BTreeMap<String, Vec3>, HeadTrackerError> {
        let frame = self
            .last_frame
            .as_ref()
            .ok_or(HeadTrackerError::MissingField("当前双耳旋转帧"))?;
        let mut out = BTreeMap::new();
        for (name, dir) in sources_world {
            out.insert(name.clone(), frame.transform_source_dir(*dir)?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
