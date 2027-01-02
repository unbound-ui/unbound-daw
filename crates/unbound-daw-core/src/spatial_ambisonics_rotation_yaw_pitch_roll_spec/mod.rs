use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const PI: f64 = core::f64::consts::PI;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const TAU: f64 = core::f64::consts::TAU;
const DEFAULT_ORTHO_TOL: f64 = 1.0e-6;
const DEFAULT_DET_TOL: f64 = 1.0e-6;
const DEFAULT_WARNING_DEG: f64 = 80.0;
const DEFAULT_LOCK_DEG: f64 = 88.5;
const DEFAULT_CLAMP_MARGIN_DEG: f64 = 2.0;
const MAX_AMBISONICS_ORDER: u8 = 7;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AmbisonicsRotationError {
    NonFiniteValue {
        field: String,
    },
    InvalidTolerance {
        field: String,
        value_bits: u64,
    },
    InvalidAmbisonicsOrder {
        order: u8,
    },
    InvalidGimbalPolicy {
        reason: String,
    },
    DegenerateQuaternion,
    ZeroLengthAxis,
    DegenerateMatrix {
        reason: String,
    },
    NonOrthogonalMatrix {
        max_error_bits: u64,
        tolerance_bits: u64,
    },
    ImproperRotation {
        determinant_bits: u64,
    },
    GimbalLockRejected {
        angle_deg_bits: u64,
        threshold_deg_bits: u64,
    },
    InvalidPresetId,
    DuplicatePresetId {
        id: String,
    },
    PresetNotFound {
        id: String,
    },
    PresetLocked {
        id: String,
    },
    InvalidInterpolation {
        t_bits: u64,
    },
}

impl fmt::Display for AmbisonicsRotationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {field} 包含非有限浮点数值")
            }
            Self::InvalidTolerance { field, value_bits } => {
                let value = f64::from_bits(*value_bits);
                write!(f, "容差字段 {field} 数值非法：{value}")
            }
            Self::InvalidAmbisonicsOrder { order } => {
                write!(
                    f,
                    "不支持的 Ambisonics 阶数：{order}，允许范围为 0..={MAX_AMBISONICS_ORDER}"
                )
            }
            Self::InvalidGimbalPolicy { reason } => {
                write!(f, "万向锁规避策略参数非法：{reason}")
            }
            Self::DegenerateQuaternion => {
                write!(f, "四元数范数为零或过小，无法归一化")
            }
            Self::ZeroLengthAxis => {
                write!(f, "旋转轴向量长度为零，无法构造单位四元数")
            }
            Self::DegenerateMatrix { reason } => {
                write!(f, "旋转矩阵退化：{reason}")
            }
            Self::NonOrthogonalMatrix {
                max_error_bits,
                tolerance_bits,
            } => {
                let err = f64::from_bits(*max_error_bits);
                let tol = f64::from_bits(*tolerance_bits);
                write!(
                    f,
                    "旋转矩阵正交性校验失败：最大误差 {err:.3e} 超过容差 {tol:.3e}"
                )
            }
            Self::ImproperRotation { determinant_bits } => {
                let det = f64::from_bits(*determinant_bits);
                write!(f, "旋转矩阵行列式异常（疑似镜像反射）：det={det:.6}")
            }
            Self::GimbalLockRejected {
                angle_deg_bits,
                threshold_deg_bits,
            } => {
                let angle = f64::from_bits(*angle_deg_bits);
                let threshold = f64::from_bits(*threshold_deg_bits);
                write!(
                    f,
                    "检测到欧拉角万向锁风险：关键角 {angle:.3} 度达到阈值 {threshold:.3} 度，已按策略拒绝"
                )
            }
            Self::InvalidPresetId => {
                write!(f, "旋转预设标识符不能为空或仅包含空白字符")
            }
            Self::DuplicatePresetId { id } => {
                write!(f, "旋转预设标识符重复：{id}")
            }
            Self::PresetNotFound { id } => {
                write!(f, "未找到指定的旋转预设：{id}")
            }
            Self::PresetLocked { id } => {
                write!(f, "旋转预设已锁定，禁止修改或删除：{id}")
            }
            Self::InvalidInterpolation { t_bits } => {
                let t = f64::from_bits(*t_bits);
                write!(f, "球面线性插值系数非法：{t}，要求位于 [0.0, 1.0]")
            }
        }
    }
}

impl Error for AmbisonicsRotationError {}

fn ensure_finite(value: f64, field: &str) -> Result<f64, AmbisonicsRotationError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(AmbisonicsRotationError::NonFiniteValue {
            field: field.to_owned(),
        })
    }
}

fn ensure_positive_tolerance(value: f64, field: &str) -> Result<f64, AmbisonicsRotationError> {
    if value.is_finite() && value > 0.0 && value < 1.0 {
        Ok(value)
    } else {
        Err(AmbisonicsRotationError::InvalidTolerance {
            field: field.to_owned(),
            value_bits: value.to_bits(),
        })
    }
}

fn wrap_pi(mut rad: f64) -> f64 {
    rad = rad.rem_euclid(TAU);
    if rad > PI {
        rad -= TAU;
    }
    rad
}

fn clamp_f64(value: f64, low: f64, high: f64) -> f64 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

fn fnv1a_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_bytes(hash, &normalized.to_le_bytes());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RotationOrder {
    YawPitchRoll,
    PitchYawRoll,
    YawRollPitch,
    RollPitchYaw,
}

impl RotationOrder {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::YawPitchRoll => "ZYX",
            Self::PitchYawRoll => "YZX",
            Self::YawRollPitch => "ZXY",
            Self::RollPitchYaw => "XYZ",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AvoidanceStrategy {
    Reject,
    ClampPitch,
    QuaternionFallback,
    SignedOffsetEscape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GimbalLockStatus {
    Clear,
    Warning,
    Locked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AmbisonicsChannelNorm {
    Sn3d,
    N3d,
    Fuma,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AmbisonicsChannelOrder {
    Acn,
    Fuma,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAngles {
    yaw_rad: f64,
    pitch_rad: f64,
    roll_rad: f64,
}

impl EulerAngles {
    pub fn from_radians(
        yaw_rad: f64,
        pitch_rad: f64,
        roll_rad: f64,
    ) -> Result<Self, AmbisonicsRotationError> {
        Ok(Self {
            yaw_rad: ensure_finite(yaw_rad, "yaw_rad")?,
            pitch_rad: ensure_finite(pitch_rad, "pitch_rad")?,
            roll_rad: ensure_finite(roll_rad, "roll_rad")?,
        })
    }

    pub fn from_degrees(
        yaw_deg: f64,
        pitch_deg: f64,
        roll_deg: f64,
    ) -> Result<Self, AmbisonicsRotationError> {
        let yaw = ensure_finite(yaw_deg, "yaw_deg")?.to_radians();
        let pitch = ensure_finite(pitch_deg, "pitch_deg")?.to_radians();
        let roll = ensure_finite(roll_deg, "roll_deg")?.to_radians();
        Self::from_radians(yaw, pitch, roll)
    }

    pub fn yaw_rad(&self) -> f64 {
        self.yaw_rad
    }

    pub fn pitch_rad(&self) -> f64 {
        self.pitch_rad
    }

    pub fn roll_rad(&self) -> f64 {
        self.roll_rad
    }

    pub fn to_degrees(&self) -> (f64, f64, f64) {
        (
            self.yaw_rad.to_degrees(),
            self.pitch_rad.to_degrees(),
            self.roll_rad.to_degrees(),
        )
    }

    pub fn normalize_wrapped(&self) -> Self {
        Self {
            yaw_rad: wrap_pi(self.yaw_rad),
            pitch_rad: clamp_f64(wrap_pi(self.pitch_rad), -HALF_PI, HALF_PI),
            roll_rad: wrap_pi(self.roll_rad),
        }
    }

    pub fn singularity_axis_rad(&self, order: RotationOrder) -> f64 {
        match order {
            RotationOrder::YawPitchRoll | RotationOrder::RollPitchYaw => self.pitch_rad,
            RotationOrder::PitchYawRoll => self.yaw_rad,
            RotationOrder::YawRollPitch => self.roll_rad,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrthogonalityPolicy {
    max_orthogonality_error: f64,
    max_determinant_error: f64,
}

impl Default for OrthogonalityPolicy {
    fn default() -> Self {
        Self {
            max_orthogonality_error: DEFAULT_ORTHO_TOL,
            max_determinant_error: DEFAULT_DET_TOL,
        }
    }
}

impl OrthogonalityPolicy {
    pub fn new(
        max_orthogonality_error: f64,
        max_determinant_error: f64,
    ) -> Result<Self, AmbisonicsRotationError> {
        Ok(Self {
            max_orthogonality_error: ensure_positive_tolerance(
                max_orthogonality_error,
                "max_orthogonality_error",
            )?,
            max_determinant_error: ensure_positive_tolerance(
                max_determinant_error,
                "max_determinant_error",
            )?,
        })
    }

    pub fn max_orthogonality_error(&self) -> f64 {
        self.max_orthogonality_error
    }

    pub fn max_determinant_error(&self) -> f64 {
        self.max_determinant_error
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrthogonalityReport {
    pub max_dot_error: f64,
    pub max_norm_error: f64,
    pub frobenius_error: f64,
    pub determinant: f64,
    pub determinant_error: f64,
    pub is_orthogonal: bool,
    pub is_proper_rotation: bool,
    pub is_reflection: bool,
}

impl OrthogonalityReport {
    pub fn max_error(&self) -> f64 {
        if self.max_dot_error > self.max_norm_error {
            self.max_dot_error
        } else {
            self.max_norm_error
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotationMatrix3 {
    rows: [[f64; 3]; 3],
}

impl RotationMatrix3 {
    pub fn identity() -> Self {
        Self {
            rows: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        }
    }

    pub fn from_rows(rows: [[f64; 3]; 3]) -> Result<Self, AmbisonicsRotationError> {
        for r in rows {
            for v in r {
                ensure_finite(v, "matrix_entry")?;
            }
        }
        Ok(Self { rows })
    }

    pub fn rows(&self) -> [[f64; 3]; 3] {
        self.rows
    }

    pub fn col(&self, idx: usize) -> [f64; 3] {
        [self.rows[0][idx], self.rows[1][idx], self.rows[2][idx]]
    }

    pub fn rot_x(rad: f64) -> Result<Self, AmbisonicsRotationError> {
        let a = ensure_finite(rad, "roll_rad")?;
        let (s, c) = a.sin_cos();
        Ok(Self {
            rows: [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]],
        })
    }

    pub fn rot_y(rad: f64) -> Result<Self, AmbisonicsRotationError> {
        let a = ensure_finite(rad, "pitch_rad")?;
        let (s, c) = a.sin_cos();
        Ok(Self {
            rows: [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]],
        })
    }

    pub fn rot_z(rad: f64) -> Result<Self, AmbisonicsRotationError> {
        let a = ensure_finite(rad, "yaw_rad")?;
        let (s, c) = a.sin_cos();
        Ok(Self {
            rows: [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]],
        })
    }

    pub fn from_euler(
        angles: EulerAngles,
        order: RotationOrder,
    ) -> Result<Self, AmbisonicsRotationError> {
        let rz = Self::rot_z(angles.yaw_rad)?;
        let ry = Self::rot_y(angles.pitch_rad)?;
        let rx = Self::rot_x(angles.roll_rad)?;
        let mat = match order {
            RotationOrder::YawPitchRoll => rz.mul(&ry).mul(&rx),
            RotationOrder::PitchYawRoll => ry.mul(&rz).mul(&rx),
            RotationOrder::YawRollPitch => rz.mul(&rx).mul(&ry),
            RotationOrder::RollPitchYaw => rx.mul(&ry).mul(&rz),
        };
        Ok(mat)
    }

    pub fn transpose(&self) -> Self {
        let m = self.rows;
        Self {
            rows: [
                [m[0][0], m[1][0], m[2][0]],
                [m[0][1], m[1][1], m[2][1]],
                [m[0][2], m[1][2], m[2][2]],
            ],
        }
    }

    pub fn mul(&self, other: &Self) -> Self {
        let mut out = [[0.0; 3]; 3];
        for (i, row) in out.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = self.rows[i][0] * other.rows[0][j]
                    + self.rows[i][1] * other.rows[1][j]
                    + self.rows[i][2] * other.rows[2][j];
            }
        }
        Self { rows: out }
    }

    pub fn transform_vec(&self, v: [f64; 3]) -> [f64; 3] {
        [
            self.rows[0][0] * v[0] + self.rows[0][1] * v[1] + self.rows[0][2] * v[2],
            self.rows[1][0] * v[0] + self.rows[1][1] * v[1] + self.rows[1][2] * v[2],
            self.rows[2][0] * v[0] + self.rows[2][1] * v[1] + self.rows[2][2] * v[2],
        ]
    }

    pub fn determinant(&self) -> f64 {
        let m = self.rows;
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    }

    pub fn trace(&self) -> f64 {
        self.rows[0][0] + self.rows[1][1] + self.rows[2][2]
    }

    pub fn rotation_angle_rad(&self) -> f64 {
        let cos_theta = clamp_f64((self.trace() - 1.0) * 0.5, -1.0, 1.0);
        cos_theta.acos()
    }

    pub fn check_orthogonality(&self, policy: OrthogonalityPolicy) -> OrthogonalityReport {
        let gram = self.transpose().mul(self);
        let mut max_dot_error = 0.0_f64;
        let mut max_norm_error = 0.0_f64;
        let mut frob_sq = 0.0_f64;
        for (i, row) in gram.rows.iter().enumerate() {
            for (j, val) in row.iter().enumerate() {
                let target = if i == j { 1.0 } else { 0.0 };
                let err = (*val - target).abs();
                frob_sq += err * err;
                if i == j {
                    if err > max_norm_error {
                        max_norm_error = err;
                    }
                } else if err > max_dot_error {
                    max_dot_error = err;
                }
            }
        }
        let determinant = self.determinant();
        let determinant_error = (determinant - 1.0).abs();
        let is_orthogonal = max_dot_error <= policy.max_orthogonality_error
            && max_norm_error <= policy.max_orthogonality_error;
        let is_proper_rotation = is_orthogonal && determinant_error <= policy.max_determinant_error;
        let is_reflection = determinant < 0.0;
        OrthogonalityReport {
            max_dot_error,
            max_norm_error,
            frobenius_error: frob_sq.sqrt(),
            determinant,
            determinant_error,
            is_orthogonal,
            is_proper_rotation,
            is_reflection,
        }
    }

    pub fn validate_proper_rotation(
        &self,
        policy: OrthogonalityPolicy,
    ) -> Result<OrthogonalityReport, AmbisonicsRotationError> {
        let report = self.check_orthogonality(policy);
        if report.is_reflection {
            return Err(AmbisonicsRotationError::ImproperRotation {
                determinant_bits: report.determinant.to_bits(),
            });
        }
        if !report.is_orthogonal {
            return Err(AmbisonicsRotationError::NonOrthogonalMatrix {
                max_error_bits: report.max_error().to_bits(),
                tolerance_bits: policy.max_orthogonality_error.to_bits(),
            });
        }
        if !report.is_proper_rotation {
            return Err(AmbisonicsRotationError::ImproperRotation {
                determinant_bits: report.determinant.to_bits(),
            });
        }
        Ok(report)
    }

    pub fn reorthogonalize_gram_schmidt(&self) -> Result<Self, AmbisonicsRotationError> {
        let c0 = self.col(0);
        let n0 = vec_norm(c0);
        if !n0.is_finite() || n0 <= 1.0e-12 {
            return Err(AmbisonicsRotationError::DegenerateMatrix {
                reason: "第一列向量退化为零向量".to_owned(),
            });
        }
        let u0 = vec_scale(c0, 1.0 / n0);

        let c1 = self.col(1);
        let proj = vec_dot(c1, u0);
        let o1 = vec_sub(c1, vec_scale(u0, proj));
        let n1 = vec_norm(o1);
        if !n1.is_finite() || n1 <= 1.0e-12 {
            return Err(AmbisonicsRotationError::DegenerateMatrix {
                reason: "第二列与第一列共线".to_owned(),
            });
        }
        let u1 = vec_scale(o1, 1.0 / n1);
        let u2 = vec_cross(u0, u1);
        let out = Self {
            rows: [
                [u0[0], u1[0], u2[0]],
                [u0[1], u1[1], u2[1]],
                [u0[2], u1[2], u2[2]],
            ],
        };
        if self.determinant() < 0.0 {
            return Err(AmbisonicsRotationError::ImproperRotation {
                determinant_bits: self.determinant().to_bits(),
            });
        }
        Ok(out)
    }

    pub fn to_euler_yaw_pitch_roll(&self) -> EulerAngles {
        let sin_pitch = clamp_f64(-self.rows[2][0], -1.0, 1.0);
        let pitch_rad = sin_pitch.asin();
        let cos_pitch = pitch_rad.cos();
        if cos_pitch.abs() > 1.0e-6 {
            let yaw_rad = self.rows[1][0].atan2(self.rows[0][0]);
            let roll_rad = self.rows[2][1].atan2(self.rows[2][2]);
            EulerAngles {
                yaw_rad,
                pitch_rad,
                roll_rad,
            }
        } else {
            let yaw_rad = (-self.rows[0][1]).atan2(self.rows[1][1]);
            EulerAngles {
                yaw_rad,
                pitch_rad,
                roll_rad: 0.0,
            }
        }
    }
}

fn vec_dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn vec_sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn vec_scale(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn vec_cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn vec_norm(a: [f64; 3]) -> f64 {
    vec_dot(a, a).sqrt()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitQuaternion {
    w: f64,
    x: f64,
    y: f64,
    z: f64,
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

    pub fn from_components(
        w: f64,
        x: f64,
        y: f64,
        z: f64,
    ) -> Result<Self, AmbisonicsRotationError> {
        let w = ensure_finite(w, "quat_w")?;
        let x = ensure_finite(x, "quat_x")?;
        let y = ensure_finite(y, "quat_y")?;
        let z = ensure_finite(z, "quat_z")?;
        let norm = (w * w + x * x + y * y + z * z).sqrt();
        if !norm.is_finite() || norm <= 1.0e-12 {
            return Err(AmbisonicsRotationError::DegenerateQuaternion);
        }
        let inv = 1.0 / norm;
        Ok(Self {
            w: w * inv,
            x: x * inv,
            y: y * inv,
            z: z * inv,
        })
    }

    pub fn from_axis_angle(
        axis: [f64; 3],
        angle_rad: f64,
    ) -> Result<Self, AmbisonicsRotationError> {
        let angle = ensure_finite(angle_rad, "angle_rad")?;
        let ax = ensure_finite(axis[0], "axis_x")?;
        let ay = ensure_finite(axis[1], "axis_y")?;
        let az = ensure_finite(axis[2], "axis_z")?;
        let norm = vec_norm([ax, ay, az]);
        if !norm.is_finite() || norm <= 1.0e-12 {
            return Err(AmbisonicsRotationError::ZeroLengthAxis);
        }
        let (s, c) = (angle * 0.5).sin_cos();
        let scale = s / norm;
        Self::from_components(c, ax * scale, ay * scale, az * scale)
    }

    pub fn from_euler(
        angles: EulerAngles,
        order: RotationOrder,
    ) -> Result<Self, AmbisonicsRotationError> {
        let qz = Self::from_axis_angle([0.0, 0.0, 1.0], angles.yaw_rad)?;
        let qy = Self::from_axis_angle([0.0, 1.0, 0.0], angles.pitch_rad)?;
        let qx = Self::from_axis_angle([1.0, 0.0, 0.0], angles.roll_rad)?;
        let q = match order {
            RotationOrder::YawPitchRoll => qz.mul(&qy).mul(&qx),
            RotationOrder::PitchYawRoll => qy.mul(&qz).mul(&qx),
            RotationOrder::YawRollPitch => qz.mul(&qx).mul(&qy),
            RotationOrder::RollPitchYaw => qx.mul(&qy).mul(&qz),
        };
        Ok(q)
    }

    pub fn w(&self) -> f64 {
        self.w
    }

    pub fn x(&self) -> f64 {
        self.x
    }

    pub fn y(&self) -> f64 {
        self.y
    }

    pub fn z(&self) -> f64 {
        self.z
    }

    pub fn conjugate(&self) -> Self {
        Self {
            w: self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }

    pub fn dot(&self, other: &Self) -> f64 {
        self.w * other.w + self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn norm_error(&self) -> f64 {
        (self.dot(self).sqrt() - 1.0).abs()
    }

    pub fn mul(&self, other: &Self) -> Self {
        Self {
            w: self.w * other.w - self.x * other.x - self.y * other.y - self.z * other.z,
            x: self.w * other.x + self.x * other.w + self.y * other.z - self.z * other.y,
            y: self.w * other.y - self.x * other.z + self.y * other.w + self.z * other.x,
            z: self.w * other.z + self.x * other.y - self.y * other.x + self.z * other.w,
        }
    }

    pub fn to_matrix(&self) -> RotationMatrix3 {
        let (w, x, y, z) = (self.w, self.x, self.y, self.z);
        let xx = x * x;
        let yy = y * y;
        let zz = z * z;
        let xy = x * y;
        let xz = x * z;
        let yz = y * z;
        let wx = w * x;
        let wy = w * y;
        let wz = w * z;
        RotationMatrix3 {
            rows: [
                [1.0 - 2.0 * (yy + zz), 2.0 * (xy - wz), 2.0 * (xz + wy)],
                [2.0 * (xy + wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz - wx)],
                [2.0 * (xz - wy), 2.0 * (yz + wx), 1.0 - 2.0 * (xx + yy)],
            ],
        }
    }

    pub fn slerp(&self, other: &Self, t: f64) -> Result<Self, AmbisonicsRotationError> {
        if !t.is_finite() || !(0.0..=1.0).contains(&t) {
            return Err(AmbisonicsRotationError::InvalidInterpolation {
                t_bits: t.to_bits(),
            });
        }
        let mut dot = self.dot(other);
        let mut target = *other;
        if dot < 0.0 {
            dot = -dot;
            target = Self {
                w: -target.w,
                x: -target.x,
                y: -target.y,
                z: -target.z,
            };
        }
        if dot > 0.9995 {
            return Self::from_components(
                self.w + t * (target.w - self.w),
                self.x + t * (target.x - self.x),
                self.y + t * (target.y - self.y),
                self.z + t * (target.z - self.z),
            );
        }
        let theta_0 = clamp_f64(dot, -1.0, 1.0).acos();
        let sin_theta_0 = theta_0.sin();
        let theta = theta_0 * t;
        let sin_theta = theta.sin();
        let s0 = (theta_0 - theta).sin() / sin_theta_0;
        let s1 = sin_theta / sin_theta_0;
        Self::from_components(
            s0 * self.w + s1 * target.w,
            s0 * self.x + s1 * target.x,
            s0 * self.y + s1 * target.y,
            s0 * self.z + s1 * target.z,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GimbalLockPolicy {
    warning_threshold_deg: f64,
    lock_threshold_deg: f64,
    clamp_margin_deg: f64,
    strategy: AvoidanceStrategy,
}

impl Default for GimbalLockPolicy {
    fn default() -> Self {
        Self {
            warning_threshold_deg: DEFAULT_WARNING_DEG,
            lock_threshold_deg: DEFAULT_LOCK_DEG,
            clamp_margin_deg: DEFAULT_CLAMP_MARGIN_DEG,
            strategy: AvoidanceStrategy::QuaternionFallback,
        }
    }
}

impl GimbalLockPolicy {
    pub fn new(
        warning_threshold_deg: f64,
        lock_threshold_deg: f64,
        clamp_margin_deg: f64,
        strategy: AvoidanceStrategy,
    ) -> Result<Self, AmbisonicsRotationError> {
        let warn = ensure_finite(warning_threshold_deg, "warning_threshold_deg")?;
        let lock = ensure_finite(lock_threshold_deg, "lock_threshold_deg")?;
        let margin = ensure_finite(clamp_margin_deg, "clamp_margin_deg")?;
        if !(0.0..90.0).contains(&warn) {
            return Err(AmbisonicsRotationError::InvalidGimbalPolicy {
                reason: "预警阈值必须位于 [0.0, 90.0) 度".to_owned(),
            });
        }
        if !(warn..90.0).contains(&lock) {
            return Err(AmbisonicsRotationError::InvalidGimbalPolicy {
                reason: "锁定阈值必须大于等于预警阈值且小于 90.0 度".to_owned(),
            });
        }
        if margin <= 0.0 || margin >= 45.0 {
            return Err(AmbisonicsRotationError::InvalidGimbalPolicy {
                reason: "钳位安全余量必须位于 (0.0, 45.0) 度".to_owned(),
            });
        }
        Ok(Self {
            warning_threshold_deg: warn,
            lock_threshold_deg: lock,
            clamp_margin_deg: margin,
            strategy,
        })
    }

    pub fn warning_threshold_deg(&self) -> f64 {
        self.warning_threshold_deg
    }

    pub fn lock_threshold_deg(&self) -> f64 {
        self.lock_threshold_deg
    }

    pub fn clamp_margin_deg(&self) -> f64 {
        self.clamp_margin_deg
    }

    pub fn strategy(&self) -> AvoidanceStrategy {
        self.strategy
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GimbalLockReport {
    pub order: RotationOrder,
    pub critical_angle_deg: f64,
    pub margin_to_singularity_deg: f64,
    pub cos_critical: f64,
    pub status: GimbalLockStatus,
    pub recommended_strategy: AvoidanceStrategy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedRotation {
    pub effective_angles: EulerAngles,
    pub matrix: RotationMatrix3,
    pub quaternion: UnitQuaternion,
    pub used_quaternion_fallback: bool,
    pub applied_clamping: bool,
    pub gimbal_report: GimbalLockReport,
    pub orthogonality_report: OrthogonalityReport,
}

pub fn detect_gimbal_lock(
    angles: EulerAngles,
    order: RotationOrder,
    policy: GimbalLockPolicy,
) -> GimbalLockReport {
    let wrapped = angles.normalize_wrapped();
    let crit_rad = wrapped.singularity_axis_rad(order);
    let crit_deg = crit_rad.abs().to_degrees();
    let margin = (90.0 - crit_deg).max(0.0);
    let status = if crit_deg >= policy.lock_threshold_deg {
        GimbalLockStatus::Locked
    } else if crit_deg >= policy.warning_threshold_deg {
        GimbalLockStatus::Warning
    } else {
        GimbalLockStatus::Clear
    };
    GimbalLockReport {
        order,
        critical_angle_deg: crit_deg,
        margin_to_singularity_deg: margin,
        cos_critical: crit_rad.cos().abs(),
        status,
        recommended_strategy: policy.strategy,
    }
}

pub fn resolve_rotation(
    angles: EulerAngles,
    order: RotationOrder,
    gimbal_policy: GimbalLockPolicy,
    ortho_policy: OrthogonalityPolicy,
) -> Result<ResolvedRotation, AmbisonicsRotationError> {
    let report = detect_gimbal_lock(angles, order, gimbal_policy);
    let mut effective_angles = angles;
    let mut used_quaternion_fallback = false;
    let mut applied_clamping = false;

    let quaternion = if report.status == GimbalLockStatus::Locked {
        match gimbal_policy.strategy {
            AvoidanceStrategy::Reject => {
                return Err(AmbisonicsRotationError::GimbalLockRejected {
                    angle_deg_bits: report.critical_angle_deg.to_bits(),
                    threshold_deg_bits: gimbal_policy.lock_threshold_deg.to_bits(),
                });
            }
            AvoidanceStrategy::ClampPitch => {
                let limit_rad = (90.0 - gimbal_policy.clamp_margin_deg).to_radians();
                effective_angles = clamp_critical_axis(angles, order, limit_rad);
                applied_clamping = true;
                UnitQuaternion::from_euler(effective_angles, order)?
            }
            AvoidanceStrategy::QuaternionFallback => {
                used_quaternion_fallback = true;
                UnitQuaternion::from_euler(angles, order)?
            }
            AvoidanceStrategy::SignedOffsetEscape => {
                let margin_rad = gimbal_policy.clamp_margin_deg.to_radians();
                effective_angles = escape_critical_axis(angles, order, margin_rad);
                applied_clamping = true;
                UnitQuaternion::from_euler(effective_angles, order)?
            }
        }
    } else {
        UnitQuaternion::from_euler(angles, order)?
    };

    let raw_matrix = if used_quaternion_fallback {
        quaternion.to_matrix()
    } else {
        RotationMatrix3::from_euler(effective_angles, order)?
    };
    let orthogonality_report = raw_matrix.validate_proper_rotation(ortho_policy)?;

    Ok(ResolvedRotation {
        effective_angles,
        matrix: raw_matrix,
        quaternion,
        used_quaternion_fallback,
        applied_clamping,
        gimbal_report: report,
        orthogonality_report,
    })
}

fn clamp_critical_axis(angles: EulerAngles, order: RotationOrder, limit_rad: f64) -> EulerAngles {
    match order {
        RotationOrder::YawPitchRoll | RotationOrder::RollPitchYaw => EulerAngles {
            yaw_rad: angles.yaw_rad,
            pitch_rad: clamp_f64(angles.pitch_rad, -limit_rad, limit_rad),
            roll_rad: angles.roll_rad,
        },
        RotationOrder::PitchYawRoll => EulerAngles {
            yaw_rad: clamp_f64(angles.yaw_rad, -limit_rad, limit_rad),
            pitch_rad: angles.pitch_rad,
            roll_rad: angles.roll_rad,
        },
        RotationOrder::YawRollPitch => EulerAngles {
            yaw_rad: angles.yaw_rad,
            pitch_rad: angles.pitch_rad,
            roll_rad: clamp_f64(angles.roll_rad, -limit_rad, limit_rad),
        },
    }
}

fn escape_critical_axis(angles: EulerAngles, order: RotationOrder, margin_rad: f64) -> EulerAngles {
    let shift = |v: f64| {
        if v >= 0.0 {
            HALF_PI - margin_rad
        } else {
            -(HALF_PI - margin_rad)
        }
    };
    match order {
        RotationOrder::YawPitchRoll | RotationOrder::RollPitchYaw => EulerAngles {
            yaw_rad: angles.yaw_rad,
            pitch_rad: shift(angles.pitch_rad),
            roll_rad: angles.roll_rad,
        },
        RotationOrder::PitchYawRoll => EulerAngles {
            yaw_rad: shift(angles.yaw_rad),
            pitch_rad: angles.pitch_rad,
            roll_rad: angles.roll_rad,
        },
        RotationOrder::YawRollPitch => EulerAngles {
            yaw_rad: angles.yaw_rad,
            pitch_rad: angles.pitch_rad,
            roll_rad: shift(angles.roll_rad),
        },
    }
}

pub fn validate_ambisonics_order(order: u8) -> Result<usize, AmbisonicsRotationError> {
    if order > MAX_AMBISONICS_ORDER {
        return Err(AmbisonicsRotationError::InvalidAmbisonicsOrder { order });
    }
    let n = usize::from(order) + 1;
    Ok(n * n)
}

pub fn rotate_foa_acn_sn3d(matrix: &RotationMatrix3, foa: [f64; 4]) -> [f64; 4] {
    let xyz = [foa[3], foa[1], foa[2]];
    let rotated = matrix.transform_vec(xyz);
    [foa[0], rotated[1], rotated[2], rotated[0]]
}

pub fn foa_energy(foa: [f64; 4]) -> f64 {
    foa[0] * foa[0] + foa[1] * foa[1] + foa[2] * foa[2] + foa[3] * foa[3]
}

pub fn energy_conservation_error(input: [f64; 4], output: [f64; 4]) -> f64 {
    (foa_energy(output) - foa_energy(input)).abs()
}

#[derive(Debug, Clone, PartialEq)]
pub struct RotationPreset {
    pub id: String,
    pub order: u8,
    pub channel_order: AmbisonicsChannelOrder,
    pub channel_norm: AmbisonicsChannelNorm,
    pub rotation_order: RotationOrder,
    pub angles: EulerAngles,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchValidationSummary {
    pub total_presets: usize,
    pub clear_count: usize,
    pub warning_count: usize,
    pub locked_count: usize,
    pub fallback_count: usize,
    pub clamped_count: usize,
    pub max_orthogonality_error: f64,
    pub fingerprint: u64,
}

#[derive(Debug, Clone)]
pub struct AmbisonicsRotationRegistry {
    presets: BTreeMap<String, RotationPreset>,
    locked_ids: BTreeSet<String>,
    gimbal_policy: GimbalLockPolicy,
    ortho_policy: OrthogonalityPolicy,
}

impl Default for AmbisonicsRotationRegistry {
    fn default() -> Self {
        Self::new(GimbalLockPolicy::default(), OrthogonalityPolicy::default())
    }
}

impl AmbisonicsRotationRegistry {
    pub fn new(gimbal_policy: GimbalLockPolicy, ortho_policy: OrthogonalityPolicy) -> Self {
        Self {
            presets: BTreeMap::new(),
            locked_ids: BTreeSet::new(),
            gimbal_policy,
            ortho_policy,
        }
    }

    pub fn register(&mut self, preset: RotationPreset) -> Result<(), AmbisonicsRotationError> {
        if preset.id.trim().is_empty() {
            return Err(AmbisonicsRotationError::InvalidPresetId);
        }
        validate_ambisonics_order(preset.order)?;
        if self.presets.contains_key(&preset.id) {
            return Err(AmbisonicsRotationError::DuplicatePresetId { id: preset.id });
        }
        resolve_rotation(
            preset.angles,
            preset.rotation_order,
            self.gimbal_policy,
            self.ortho_policy,
        )?;
        self.presets.insert(preset.id.clone(), preset);
        Ok(())
    }

    pub fn update_angles(
        &mut self,
        id: &str,
        angles: EulerAngles,
    ) -> Result<ResolvedRotation, AmbisonicsRotationError> {
        if self.locked_ids.contains(id) {
            return Err(AmbisonicsRotationError::PresetLocked { id: id.to_owned() });
        }
        let preset = self
            .presets
            .get_mut(id)
            .ok_or_else(|| AmbisonicsRotationError::PresetNotFound { id: id.to_owned() })?;
        let resolved = resolve_rotation(
            angles,
            preset.rotation_order,
            self.gimbal_policy,
            self.ortho_policy,
        )?;
        preset.angles = angles;
        Ok(resolved)
    }

    pub fn lock_preset(&mut self, id: &str) -> Result<(), AmbisonicsRotationError> {
        if !self.presets.contains_key(id) {
            return Err(AmbisonicsRotationError::PresetNotFound { id: id.to_owned() });
        }
        self.locked_ids.insert(id.to_owned());
        Ok(())
    }

    pub fn unlock_preset(&mut self, id: &str) -> Result<(), AmbisonicsRotationError> {
        if !self.presets.contains_key(id) {
            return Err(AmbisonicsRotationError::PresetNotFound { id: id.to_owned() });
        }
        self.locked_ids.remove(id);
        Ok(())
    }

    pub fn remove_preset(&mut self, id: &str) -> Result<RotationPreset, AmbisonicsRotationError> {
        if self.locked_ids.contains(id) {
            return Err(AmbisonicsRotationError::PresetLocked { id: id.to_owned() });
        }
        self.presets
            .remove(id)
            .ok_or_else(|| AmbisonicsRotationError::PresetNotFound { id: id.to_owned() })
    }

    pub fn get(&self, id: &str) -> Option<&RotationPreset> {
        self.presets.get(id)
    }

    pub fn len(&self) -> usize {
        self.presets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.presets.is_empty()
    }

    pub fn validate_all(&self) -> Result<BatchValidationSummary, AmbisonicsRotationError> {
        let mut clear_count = 0usize;
        let mut warning_count = 0usize;
        let mut locked_count = 0usize;
        let mut fallback_count = 0usize;
        let mut clamped_count = 0usize;
        let mut max_orthogonality_error = 0.0_f64;

        for preset in self.presets.values() {
            let resolved = resolve_rotation(
                preset.angles,
                preset.rotation_order,
                self.gimbal_policy,
                self.ortho_policy,
            )?;
            match resolved.gimbal_report.status {
                GimbalLockStatus::Clear => clear_count += 1,
                GimbalLockStatus::Warning => warning_count += 1,
                GimbalLockStatus::Locked => locked_count += 1,
            }
            if resolved.used_quaternion_fallback {
                fallback_count += 1;
            }
            if resolved.applied_clamping {
                clamped_count += 1;
            }
            let err = resolved.orthogonality_report.max_error();
            if err > max_orthogonality_error {
                max_orthogonality_error = err;
            }
        }

        Ok(BatchValidationSummary {
            total_presets: self.presets.len(),
            clear_count,
            warning_count,
            locked_count,
            fallback_count,
            clamped_count,
            max_orthogonality_error,
            fingerprint: self.snapshot_fingerprint(),
        })
    }

    pub fn snapshot_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for (id, preset) in &self.presets {
            fnv1a_bytes(&mut hash, id.as_bytes());
            fnv1a_bytes(&mut hash, &[preset.order]);
            fnv1a_bytes(&mut hash, preset.rotation_order.as_str().as_bytes());
            fnv1a_f64(&mut hash, preset.angles.yaw_rad);
            fnv1a_f64(&mut hash, preset.angles.pitch_rad);
            fnv1a_f64(&mut hash, preset.angles.roll_rad);
            fnv1a_bytes(&mut hash, &[u8::from(self.locked_ids.contains(id))]);
            for tag in &preset.tags {
                fnv1a_bytes(&mut hash, tag.as_bytes());
            }
        }
        hash
    }
}

#[cfg(test)]
mod tests;
