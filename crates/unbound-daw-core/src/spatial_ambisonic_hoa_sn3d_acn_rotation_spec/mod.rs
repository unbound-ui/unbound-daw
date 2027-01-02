use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum HoaRotationError {
    OrderOutOfRange {
        order: usize,
        max_order: usize,
    },
    InvalidAcnIndex {
        acn: usize,
        max_channels: usize,
    },
    InvalidDegreeOrder {
        degree: usize,
        order_m: isize,
    },
    NonFiniteValue {
        field: &'static str,
        value: f64,
    },
    ZeroQuaternionNorm,
    InvalidMatrixOrthogonality {
        max_error: f64,
        tolerance: f64,
    },
    InvalidMatrixDeterminant {
        determinant: f64,
    },
    ChannelCountMismatch {
        side: &'static str,
        expected: usize,
        actual: usize,
    },
    UnsupportedFumaOrder {
        order: usize,
    },
    InvalidDirectionVector {
        norm: f64,
    },
    InvalidFrameLayout {
        frames: usize,
        channels: usize,
        buffer_len: usize,
    },
    InvalidSmootherParam {
        field: &'static str,
        value: f64,
    },
    InvalidDeltaTime {
        dt_seconds: f64,
    },
    InvalidBlockSize {
        block_size: usize,
    },
    EmptyName {
        field: &'static str,
    },
}

impl HoaRotationError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::OrderOutOfRange { order, max_order } => {
                format!("高阶声场阶数 {} 超出允许范围（0..={}）", order, max_order)
            }
            Self::InvalidAcnIndex { acn, max_channels } => {
                format!(
                    "ACN 通道索引 {} 超出当前阶数上限（有效范围 0..{}）",
                    acn, max_channels
                )
            }
            Self::InvalidDegreeOrder { degree, order_m } => {
                format!(
                    "球谐阶次参数非法：阶数 l={} 时，次序 m={} 必须在 -{}..={} 范围内",
                    degree, order_m, degree, degree
                )
            }
            Self::NonFiniteValue { field, value } => {
                format!("参数 {} 必须为有限实数，当前值为 {}", field, value)
            }
            Self::ZeroQuaternionNorm => "四元数范数过小或为零，无法归一化为有效旋转".to_string(),
            Self::InvalidMatrixOrthogonality {
                max_error,
                tolerance,
            } => {
                format!(
                    "旋转矩阵不满足正交性约束：最大误差 {:.3e} 超过容差 {:.3e}",
                    max_error, tolerance
                )
            }
            Self::InvalidMatrixDeterminant { determinant } => {
                format!(
                    "旋转矩阵行列式必须接近 +1（右手正交旋转），当前值为 {:.6}",
                    determinant
                )
            }
            Self::ChannelCountMismatch {
                side,
                expected,
                actual,
            } => {
                format!(
                    "{}缓冲区通道数不匹配：期望 {} 通道，实际 {} 通道",
                    side, expected, actual
                )
            }
            Self::UnsupportedFumaOrder { order } => {
                format!("FuMa 归一化互转仅支持 1 阶（4 通道），当前阶数为 {}", order)
            }
            Self::InvalidDirectionVector { norm } => {
                format!(
                    "方向向量长度非法：当前范数为 {:.6}，无法归一化到单位球面",
                    norm
                )
            }
            Self::InvalidFrameLayout {
                frames,
                channels,
                buffer_len,
            } => {
                format!(
                    "平面音频缓冲长度不足：需要 {} 帧 × {} 通道 = {} 个样本，实际长度 {}",
                    frames,
                    channels,
                    frames.saturating_mul(*channels),
                    buffer_len
                )
            }
            Self::InvalidSmootherParam { field, value } => {
                format!("头部追踪平滑参数 {} 非法：当前值为 {}", field, value)
            }
            Self::InvalidDeltaTime { dt_seconds } => {
                format!("时间步长必须大于零且为有限实数，当前值为 {}", dt_seconds)
            }
            Self::InvalidBlockSize { block_size } => {
                format!("音频块大小必须大于零，当前值为 {}", block_size)
            }
            Self::EmptyName { field } => {
                format!("配置字段 {} 不能为空", field)
            }
        }
    }
}

impl fmt::Display for HoaRotationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for HoaRotationError {}

pub fn max_supported_hoa_order() -> usize {
    7
}

pub fn default_ortho_tolerance() -> f64 {
    1.0e-6
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AmbisonicOrder(usize);

impl AmbisonicOrder {
    pub fn new(order: usize) -> Result<Self, HoaRotationError> {
        let max_order = max_supported_hoa_order();
        if order > max_order {
            return Err(HoaRotationError::OrderOutOfRange { order, max_order });
        }
        Ok(Self(order))
    }

    pub fn get(self) -> usize {
        self.0
    }

    pub fn channel_count(self) -> usize {
        let side = self.0 + 1;
        side * side
    }

    pub fn degree_width(degree: usize) -> usize {
        2 * degree + 1
    }

    pub fn degree_offset(degree: usize) -> usize {
        degree * degree
    }

    pub fn acn_index(degree: usize, order_m: isize) -> Result<usize, HoaRotationError> {
        let limit = degree as isize;
        if order_m < -limit || order_m > limit {
            return Err(HoaRotationError::InvalidDegreeOrder { degree, order_m });
        }
        let base = (degree * (degree + 1)) as isize + order_m;
        Ok(base as usize)
    }

    pub fn acn_to_lm(self, acn: usize) -> Result<(usize, isize), HoaRotationError> {
        let max_channels = self.channel_count();
        if acn >= max_channels {
            return Err(HoaRotationError::InvalidAcnIndex { acn, max_channels });
        }
        let degree = (acn as f64).sqrt().floor() as usize;
        let clamped_degree = if (degree + 1) * (degree + 1) <= acn {
            degree + 1
        } else {
            degree
        };
        let center = (clamped_degree * (clamped_degree + 1)) as isize;
        let order_m = acn as isize - center;
        Ok((clamped_degree, order_m))
    }

    pub fn channel_label(self, acn: usize) -> Result<String, HoaRotationError> {
        let (degree, order_m) = self.acn_to_lm(acn)?;
        if degree == 0 {
            return Ok("ACN0_W(0,0)".to_string());
        }
        if degree == 1 {
            let axis = match order_m {
                -1 => "Y",
                0 => "Z",
                _ => "X",
            };
            return Ok(format!("ACN{}_{}({},{})", acn, axis, degree, order_m));
        }
        Ok(format!("ACN{}_L{}_M{}", acn, degree, order_m))
    }

    pub fn channel_label_map(self) -> BTreeMap<usize, String> {
        let mut map = BTreeMap::new();
        let total = self.channel_count();
        for acn in 0..total {
            if let Ok(label) = self.channel_label(acn) {
                map.insert(acn, label);
            }
        }
        map
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NormalizationScheme {
    Sn3d,
    N3d,
    Fuma,
}

impl NormalizationScheme {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Sn3d => "SN3D（AmbiX 半归一化）",
            Self::N3d => "N3D（全归一化）",
            Self::Fuma => "FuMa（传统一阶）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CoordinateConvention {
    AmbiXRightHandedZUp,
    UnityLeftHandedYUp,
    OpenGlRightHandedYUp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RotationOrder {
    ZyxYawPitchRoll,
    YxzPitchYawRoll,
    XyzRollPitchYaw,
    ZxzProperEuler,
    ZyzProperEuler,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, HoaRotationError> {
        ensure_finite("x", x)?;
        ensure_finite("y", y)?;
        ensure_finite("z", z)?;
        Ok(Self { x, y, z })
    }

    pub fn norm(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn normalized(self) -> Result<Self, HoaRotationError> {
        let len = self.norm();
        if !len.is_finite() || len < 1.0e-12 {
            return Err(HoaRotationError::InvalidDirectionVector { norm: len });
        }
        Ok(Self {
            x: self.x / len,
            y: self.y / len,
            z: self.z / len,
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

    pub fn convert_to_ambix(self, source: CoordinateConvention) -> Self {
        match source {
            CoordinateConvention::AmbiXRightHandedZUp => self,
            CoordinateConvention::UnityLeftHandedYUp => Self {
                x: self.z,
                y: -self.x,
                z: self.y,
            },
            CoordinateConvention::OpenGlRightHandedYUp => Self {
                x: -self.z,
                y: -self.x,
                z: self.y,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalDirection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SphericalDirection {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, HoaRotationError> {
        ensure_finite("azimuth_deg", azimuth_deg)?;
        ensure_finite("elevation_deg", elevation_deg)?;
        let clamped_el = elevation_deg.clamp(-90.0, 90.0);
        let wrapped_az = wrap_angle_deg(azimuth_deg);
        Ok(Self {
            azimuth_deg: wrapped_az,
            elevation_deg: clamped_el,
        })
    }

    pub fn to_unit_vec3(self) -> Vec3 {
        let az = self.azimuth_deg * PI / 180.0;
        let el = self.elevation_deg * PI / 180.0;
        let cos_el = el.cos();
        Vec3 {
            x: cos_el * az.cos(),
            y: cos_el * az.sin(),
            z: el.sin(),
        }
    }

    pub fn from_unit_vec3(v: Vec3) -> Result<Self, HoaRotationError> {
        let unit = v.normalized()?;
        let el_rad = unit.z.clamp(-1.0, 1.0).asin();
        let az_rad = unit.y.atan2(unit.x);
        Self::new(az_rad * 180.0 / PI, el_rad * 180.0 / PI)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesDeg {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
    pub order: RotationOrder,
}

impl EulerAnglesDeg {
    pub fn new(
        yaw_deg: f64,
        pitch_deg: f64,
        roll_deg: f64,
        order: RotationOrder,
    ) -> Result<Self, HoaRotationError> {
        ensure_finite("yaw_deg", yaw_deg)?;
        ensure_finite("pitch_deg", pitch_deg)?;
        ensure_finite("roll_deg", roll_deg)?;
        Ok(Self {
            yaw_deg,
            pitch_deg,
            roll_deg,
            order,
        })
    }

    pub fn zyx(yaw_deg: f64, pitch_deg: f64, roll_deg: f64) -> Result<Self, HoaRotationError> {
        Self::new(yaw_deg, pitch_deg, roll_deg, RotationOrder::ZyxYawPitchRoll)
    }

    pub fn to_quaternion(self) -> Result<Quaternion, HoaRotationError> {
        let yaw = self.yaw_deg * PI / 180.0;
        let pitch = self.pitch_deg * PI / 180.0;
        let roll = self.roll_deg * PI / 180.0;

        let qz_yaw = Quaternion::from_axis_angle_unchecked(
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
            yaw,
        );
        let qy_pitch = Quaternion::from_axis_angle_unchecked(
            Vec3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
            pitch,
        );
        let qx_roll = Quaternion::from_axis_angle_unchecked(
            Vec3 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            },
            roll,
        );

        let q = match self.order {
            RotationOrder::ZyxYawPitchRoll => qz_yaw.mul(qy_pitch).mul(qx_roll),
            RotationOrder::YxzPitchYawRoll => qy_pitch.mul(qx_roll).mul(qz_yaw),
            RotationOrder::XyzRollPitchYaw => qx_roll.mul(qy_pitch).mul(qz_yaw),
            RotationOrder::ZxzProperEuler => {
                let qx = Quaternion::from_axis_angle_unchecked(
                    Vec3 {
                        x: 1.0,
                        y: 0.0,
                        z: 0.0,
                    },
                    pitch,
                );
                let qz2 = Quaternion::from_axis_angle_unchecked(
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 1.0,
                    },
                    roll,
                );
                qz_yaw.mul(qx).mul(qz2)
            }
            RotationOrder::ZyzProperEuler => {
                let qy = Quaternion::from_axis_angle_unchecked(
                    Vec3 {
                        x: 0.0,
                        y: 1.0,
                        z: 0.0,
                    },
                    pitch,
                );
                let qz2 = Quaternion::from_axis_angle_unchecked(
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 1.0,
                    },
                    roll,
                );
                qz_yaw.mul(qy).mul(qz2)
            }
        };
        q.normalized()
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

    pub fn new(w: f64, x: f64, y: f64, z: f64) -> Result<Self, HoaRotationError> {
        ensure_finite("quat.w", w)?;
        ensure_finite("quat.x", x)?;
        ensure_finite("quat.y", y)?;
        ensure_finite("quat.z", z)?;
        Self { w, x, y, z }.normalized()
    }

    fn from_axis_angle_unchecked(axis: Vec3, angle_rad: f64) -> Self {
        let half = 0.5 * angle_rad;
        let s = half.sin();
        Self {
            w: half.cos(),
            x: axis.x * s,
            y: axis.y * s,
            z: axis.z * s,
        }
    }

    pub fn from_axis_angle(axis: Vec3, angle_deg: f64) -> Result<Self, HoaRotationError> {
        ensure_finite("angle_deg", angle_deg)?;
        let unit = axis.normalized()?;
        let rad = angle_deg * PI / 180.0;
        Self::from_axis_angle_unchecked(unit, rad).normalized()
    }

    pub fn norm(self) -> f64 {
        (self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn normalized(self) -> Result<Self, HoaRotationError> {
        let len = self.norm();
        if !len.is_finite() || len < 1.0e-12 {
            return Err(HoaRotationError::ZeroQuaternionNorm);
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

    pub fn inverse(self) -> Result<Self, HoaRotationError> {
        self.conjugate().normalized()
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

    pub fn angular_distance_deg(self, other: Self) -> f64 {
        let d = self.dot(other).abs().clamp(0.0, 1.0);
        2.0 * d.acos() * 180.0 / PI
    }

    pub fn slerp(self, target: Self, t: f64) -> Result<Self, HoaRotationError> {
        ensure_finite("slerp.t", t)?;
        let q0 = self.normalized()?;
        let mut q1 = target.normalized()?;
        let alpha = t.clamp(0.0, 1.0);
        let mut dot = q0.dot(q1);
        if dot < 0.0 {
            dot = -dot;
            q1 = Self {
                w: -q1.w,
                x: -q1.x,
                y: -q1.y,
                z: -q1.z,
            };
        }
        if dot > 0.99995 {
            return Self {
                w: q0.w + alpha * (q1.w - q0.w),
                x: q0.x + alpha * (q1.x - q0.x),
                y: q0.y + alpha * (q1.y - q0.y),
                z: q0.z + alpha * (q1.z - q0.z),
            }
            .normalized();
        }
        let theta_0 = dot.clamp(-1.0, 1.0).acos();
        let theta = theta_0 * alpha;
        let sin_theta = theta.sin();
        let sin_theta_0 = theta_0.sin();
        let s0 = theta.cos() - dot * sin_theta / sin_theta_0;
        let s1 = sin_theta / sin_theta_0;
        Self {
            w: s0 * q0.w + s1 * q1.w,
            x: s0 * q0.x + s1 * q1.x,
            y: s0 * q0.y + s1 * q1.y,
            z: s0 * q0.z + s1 * q1.z,
        }
        .normalized()
    }

    pub fn to_rotation_matrix3(self) -> Result<RotationMatrix3, HoaRotationError> {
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
        Ok(RotationMatrix3 {
            elements: [
                [1.0 - 2.0 * (yy + zz), 2.0 * (xy - wz), 2.0 * (xz + wy)],
                [2.0 * (xy + wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz - wx)],
                [2.0 * (xz - wy), 2.0 * (yz + wx), 1.0 - 2.0 * (xx + yy)],
            ],
        })
    }

    pub fn to_zyx_euler_deg(self) -> Result<EulerAnglesDeg, HoaRotationError> {
        let q = self.normalized()?;
        let sin_r_cos_p = 2.0 * (q.w * q.x + q.y * q.z);
        let cos_r_cos_p = 1.0 - 2.0 * (q.x * q.x + q.y * q.y);
        let roll_rad = sin_r_cos_p.atan2(cos_r_cos_p);

        let sin_p = (2.0 * (q.w * q.y - q.z * q.x)).clamp(-1.0, 1.0);
        let pitch_rad = sin_p.asin();

        let sin_y_cos_p = 2.0 * (q.w * q.z + q.x * q.y);
        let cos_y_cos_p = 1.0 - 2.0 * (q.y * q.y + q.z * q.z);
        let yaw_rad = sin_y_cos_p.atan2(cos_y_cos_p);

        EulerAnglesDeg::zyx(
            yaw_rad * 180.0 / PI,
            pitch_rad * 180.0 / PI,
            roll_rad * 180.0 / PI,
        )
    }

    pub fn rotate_vec3(self, v: Vec3) -> Result<Vec3, HoaRotationError> {
        let m = self.to_rotation_matrix3()?;
        Ok(m.apply(v))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotationMatrix3 {
    pub elements: [[f64; 3]; 3],
}

impl RotationMatrix3 {
    pub fn identity() -> Self {
        Self {
            elements: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        }
    }

    pub fn from_elements(
        elements: [[f64; 3]; 3],
        tolerance: f64,
    ) -> Result<Self, HoaRotationError> {
        ensure_finite("tolerance", tolerance)?;
        for row in 0..3 {
            for col in 0..3 {
                ensure_finite("matrix_element", elements[row][col])?;
            }
        }
        let mat = Self { elements };
        mat.validate(tolerance)?;
        Ok(mat)
    }

    pub fn validate(&self, tolerance: f64) -> Result<(), HoaRotationError> {
        let max_err = self.orthogonality_error();
        if max_err > tolerance {
            return Err(HoaRotationError::InvalidMatrixOrthogonality {
                max_error: max_err,
                tolerance,
            });
        }
        let det = self.determinant();
        if (det - 1.0).abs() > tolerance {
            return Err(HoaRotationError::InvalidMatrixDeterminant { determinant: det });
        }
        Ok(())
    }

    pub fn orthogonality_error(&self) -> f64 {
        let mut max_err = 0.0_f64;
        for i in 0..3 {
            for j in 0..3 {
                let mut sum = 0.0;
                for k in 0..3 {
                    sum += self.elements[k][i] * self.elements[k][j];
                }
                let expected = if i == j { 1.0 } else { 0.0 };
                let err = (sum - expected).abs();
                if err > max_err {
                    max_err = err;
                }
            }
        }
        max_err
    }

    pub fn determinant(&self) -> f64 {
        let m = &self.elements;
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    }

    pub fn transpose(&self) -> Self {
        let m = &self.elements;
        Self {
            elements: [
                [m[0][0], m[1][0], m[2][0]],
                [m[0][1], m[1][1], m[2][1]],
                [m[0][2], m[1][2], m[2][2]],
            ],
        }
    }

    pub fn mul(&self, rhs: &Self) -> Self {
        let mut out = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                let mut acc = 0.0;
                for k in 0..3 {
                    acc += self.elements[i][k] * rhs.elements[k][j];
                }
                out[i][j] = acc;
            }
        }
        Self { elements: out }
    }

    pub fn apply(&self, v: Vec3) -> Vec3 {
        let m = &self.elements;
        Vec3 {
            x: m[0][0] * v.x + m[0][1] * v.y + m[0][2] * v.z,
            y: m[1][0] * v.x + m[1][1] * v.y + m[1][2] * v.z,
            z: m[2][0] * v.x + m[2][1] * v.y + m[2][2] * v.z,
        }
    }

    pub fn reorthonormalize(&self) -> Result<Self, HoaRotationError> {
        let c0 = Vec3 {
            x: self.elements[0][0],
            y: self.elements[1][0],
            z: self.elements[2][0],
        }
        .normalized()?;
        let c1_raw = Vec3 {
            x: self.elements[0][1],
            y: self.elements[1][1],
            z: self.elements[2][1],
        };
        let proj = c0.dot(c1_raw);
        let c1 = Vec3 {
            x: c1_raw.x - proj * c0.x,
            y: c1_raw.y - proj * c0.y,
            z: c1_raw.z - proj * c0.z,
        }
        .normalized()?;
        let c2 = c0.cross(c1).normalized()?;
        Ok(Self {
            elements: [[c0.x, c1.x, c2.x], [c0.y, c1.y, c2.y], [c0.z, c1.z, c2.z]],
        })
    }

    fn sh_order1_entry(&self, row_m: isize, col_n: isize) -> f64 {
        let row_idx = match row_m {
            -1 => 1,
            0 => 2,
            _ => 0,
        };
        let col_idx = match col_n {
            -1 => 1,
            0 => 2,
            _ => 0,
        };
        self.elements[row_idx][col_idx]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DegreeBlock {
    pub degree: usize,
    pub size: usize,
    pub row_major: Vec<f64>,
}

impl DegreeBlock {
    pub fn identity(degree: usize) -> Self {
        let size = AmbisonicOrder::degree_width(degree);
        let mut row_major = vec![0.0; size * size];
        for i in 0..size {
            row_major[i * size + i] = 1.0;
        }
        Self {
            degree,
            size,
            row_major,
        }
    }

    pub fn get(&self, row_m: isize, col_n: isize) -> f64 {
        let l = self.degree as isize;
        let r = (row_m + l) as usize;
        let c = (col_n + l) as usize;
        self.row_major[r * self.size + c]
    }

    pub fn set(&mut self, row_m: isize, col_n: isize, val: f64) {
        let l = self.degree as isize;
        let r = (row_m + l) as usize;
        let c = (col_n + l) as usize;
        self.row_major[r * self.size + c] = val;
    }

    pub fn orthogonality_error(&self) -> f64 {
        let n = self.size;
        let mut max_err = 0.0_f64;
        for i in 0..n {
            for j in 0..n {
                let mut sum = 0.0;
                for k in 0..n {
                    sum += self.row_major[k * n + i] * self.row_major[k * n + j];
                }
                let expected = if i == j { 1.0 } else { 0.0 };
                let err = (sum - expected).abs();
                if err > max_err {
                    max_err = err;
                }
            }
        }
        max_err
    }

    pub fn determinant(&self) -> f64 {
        let n = self.size;
        if n == 1 {
            return self.row_major[0];
        }
        let mut a = self.row_major.clone();
        let mut sign = 1.0_f64;
        for col in 0..n {
            let mut pivot_row = col;
            let mut pivot_val = a[col * n + col].abs();
            for row in (col + 1)..n {
                let candidate = a[row * n + col].abs();
                if candidate > pivot_val {
                    pivot_val = candidate;
                    pivot_row = row;
                }
            }
            if pivot_val < 1.0e-15 {
                return 0.0;
            }
            if pivot_row != col {
                for j in col..n {
                    let i1 = col * n + j;
                    let i2 = pivot_row * n + j;
                    a.swap(i1, i2);
                }
                sign = -sign;
            }
            let diag = a[col * n + col];
            for row in (col + 1)..n {
                let factor = a[row * n + col] / diag;
                for j in (col + 1)..n {
                    a[row * n + j] -= factor * a[col * n + j];
                }
            }
        }
        let mut det = sign;
        for i in 0..n {
            det *= a[i * n + i];
        }
        det
    }

    pub fn mul_block(&self, rhs: &Self) -> Self {
        let n = self.size;
        let mut out = vec![0.0; n * n];
        for i in 0..n {
            for j in 0..n {
                let mut acc = 0.0;
                for k in 0..n {
                    acc += self.row_major[i * n + k] * rhs.row_major[k * n + j];
                }
                out[i * n + j] = acc;
            }
        }
        Self {
            degree: self.degree,
            size: n,
            row_major: out,
        }
    }

    pub fn max_abs_diff(&self, other: &Self) -> f64 {
        let mut max_d = 0.0_f64;
        for (a, b) in self.row_major.iter().zip(other.row_major.iter()) {
            let d = (a - b).abs();
            if d > max_d {
                max_d = d;
            }
        }
        max_d
    }

    pub fn transpose(&self) -> Self {
        let n = self.size;
        let mut out = vec![0.0; n * n];
        for i in 0..n {
            for j in 0..n {
                out[j * n + i] = self.row_major[i * n + j];
            }
        }
        Self {
            degree: self.degree,
            size: n,
            row_major: out,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockRotationMatrix {
    order: AmbisonicOrder,
    blocks: Vec<DegreeBlock>,
    cartesian: RotationMatrix3,
}

impl BlockRotationMatrix {
    pub fn identity(order: AmbisonicOrder) -> Self {
        let mut blocks = Vec::with_capacity(order.get() + 1);
        for l in 0..=order.get() {
            blocks.push(DegreeBlock::identity(l));
        }
        Self {
            order,
            blocks,
            cartesian: RotationMatrix3::identity(),
        }
    }

    pub fn from_euler(
        order: AmbisonicOrder,
        euler: EulerAnglesDeg,
    ) -> Result<Self, HoaRotationError> {
        let q = euler.to_quaternion()?;
        Self::from_quaternion(order, q)
    }

    pub fn from_quaternion(
        order: AmbisonicOrder,
        quat: Quaternion,
    ) -> Result<Self, HoaRotationError> {
        let mat = quat.to_rotation_matrix3()?;
        Self::from_rotation_matrix3(order, mat)
    }

    pub fn from_rotation_matrix3(
        order: AmbisonicOrder,
        cartesian: RotationMatrix3,
    ) -> Result<Self, HoaRotationError> {
        cartesian.validate(default_ortho_tolerance())?;
        let max_l = order.get();
        let mut blocks = Vec::with_capacity(max_l + 1);
        blocks.push(DegreeBlock::identity(0));
        if max_l >= 1 {
            let mut b1 = DegreeBlock::identity(1);
            for m in -1_isize..=1_isize {
                for n in -1_isize..=1_isize {
                    b1.set(m, n, cartesian.sh_order1_entry(m, n));
                }
            }
            blocks.push(b1);
        }
        for l in 2..=max_l {
            let prev = &blocks[l - 1];
            let r1 = &blocks[1];
            let next = build_next_real_sh_block(l, r1, prev);
            blocks.push(next);
        }
        Ok(Self {
            order,
            blocks,
            cartesian,
        })
    }

    pub fn order(&self) -> AmbisonicOrder {
        self.order
    }

    pub fn cartesian(&self) -> RotationMatrix3 {
        self.cartesian
    }

    pub fn block(&self, degree: usize) -> Option<&DegreeBlock> {
        self.blocks.get(degree)
    }

    pub fn transpose(&self) -> Self {
        let blocks = self.blocks.iter().map(DegreeBlock::transpose).collect();
        Self {
            order: self.order,
            blocks,
            cartesian: self.cartesian.transpose(),
        }
    }

    pub fn compose(&self, rhs: &Self) -> Result<Self, HoaRotationError> {
        if self.order != rhs.order {
            return Err(HoaRotationError::ChannelCountMismatch {
                side: "旋转矩阵复合",
                expected: self.order.channel_count(),
                actual: rhs.order.channel_count(),
            });
        }
        let blocks = self
            .blocks
            .iter()
            .zip(rhs.blocks.iter())
            .map(|(a, b)| a.mul_block(b))
            .collect();
        Ok(Self {
            order: self.order,
            blocks,
            cartesian: self.cartesian.mul(&rhs.cartesian),
        })
    }

    pub fn rotate_frame(&self, input: &[f64], output: &mut [f64]) -> Result<(), HoaRotationError> {
        let expected = self.order.channel_count();
        if input.len() != expected {
            return Err(HoaRotationError::ChannelCountMismatch {
                side: "输入",
                expected,
                actual: input.len(),
            });
        }
        if output.len() != expected {
            return Err(HoaRotationError::ChannelCountMismatch {
                side: "输出",
                expected,
                actual: output.len(),
            });
        }
        for block in &self.blocks {
            let offset = AmbisonicOrder::degree_offset(block.degree);
            let n = block.size;
            for r in 0..n {
                let row_start = r * n;
                let mut acc = 0.0;
                for c in 0..n {
                    acc += block.row_major[row_start + c] * input[offset + c];
                }
                output[offset + r] = acc;
            }
        }
        Ok(())
    }

    pub fn rotate_frame_f32(
        &self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), HoaRotationError> {
        let expected = self.order.channel_count();
        if input.len() != expected {
            return Err(HoaRotationError::ChannelCountMismatch {
                side: "输入",
                expected,
                actual: input.len(),
            });
        }
        if output.len() != expected {
            return Err(HoaRotationError::ChannelCountMismatch {
                side: "输出",
                expected,
                actual: output.len(),
            });
        }
        for block in &self.blocks {
            let offset = AmbisonicOrder::degree_offset(block.degree);
            let n = block.size;
            for r in 0..n {
                let row_start = r * n;
                let mut acc = 0.0_f64;
                for c in 0..n {
                    acc += block.row_major[row_start + c] * (input[offset + c] as f64);
                }
                output[offset + r] = acc as f32;
            }
        }
        Ok(())
    }

    pub fn rotate_block_planar(
        &self,
        input_planar: &[f64],
        output_planar: &mut [f64],
        frames: usize,
    ) -> Result<(), HoaRotationError> {
        let channels = self.order.channel_count();
        let required = frames.saturating_mul(channels);
        if input_planar.len() < required {
            return Err(HoaRotationError::InvalidFrameLayout {
                frames,
                channels,
                buffer_len: input_planar.len(),
            });
        }
        if output_planar.len() < required {
            return Err(HoaRotationError::InvalidFrameLayout {
                frames,
                channels,
                buffer_len: output_planar.len(),
            });
        }
        for block in &self.blocks {
            let offset = AmbisonicOrder::degree_offset(block.degree);
            let n = block.size;
            for r in 0..n {
                let out_ch_start = (offset + r) * frames;
                let row_start = r * n;
                for s in 0..frames {
                    let mut acc = 0.0;
                    for c in 0..n {
                        acc += block.row_major[row_start + c]
                            * input_planar[(offset + c) * frames + s];
                    }
                    output_planar[out_ch_start + s] = acc;
                }
            }
        }
        Ok(())
    }

    pub fn audit(&self, tolerance: f64) -> RotationAuditReport {
        let mut max_ortho_error = 0.0_f64;
        let mut max_det_deviation = 0.0_f64;
        let mut per_degree_ortho_error = BTreeMap::new();
        let mut failed_degrees = BTreeSet::new();

        for block in &self.blocks {
            let ortho_err = block.orthogonality_error();
            let det_dev = (block.determinant() - 1.0).abs();
            per_degree_ortho_error.insert(block.degree, ortho_err);
            if ortho_err > max_ortho_error {
                max_ortho_error = ortho_err;
            }
            if det_dev > max_det_deviation {
                max_det_deviation = det_dev;
            }
            if ortho_err > tolerance || det_dev > tolerance {
                failed_degrees.insert(block.degree);
            }
        }

        RotationAuditReport {
            order: self.order.get(),
            channel_count: self.order.channel_count(),
            max_ortho_error,
            max_det_deviation,
            cross_degree_leakage: 0.0,
            per_degree_ortho_error,
            failed_degrees,
            tolerance,
            is_valid: max_ortho_error <= tolerance && max_det_deviation <= tolerance,
        }
    }
}

fn delta(a: isize, b: isize) -> f64 {
    if a == b { 1.0 } else { 0.0 }
}

fn eval_p(i: isize, l: usize, a: isize, b: isize, r1: &DegreeBlock, prev: &DegreeBlock) -> f64 {
    let l_i = l as isize;
    let prev_edge = (l - 1) as isize;
    if b == l_i {
        r1.get(i, 1) * prev.get(a, prev_edge) - r1.get(i, -1) * prev.get(a, -prev_edge)
    } else if b == -l_i {
        r1.get(i, 1) * prev.get(a, -prev_edge) + r1.get(i, -1) * prev.get(a, prev_edge)
    } else {
        r1.get(i, 0) * prev.get(a, b)
    }
}

fn eval_u(l: usize, m: isize, n: isize, r1: &DegreeBlock, prev: &DegreeBlock) -> f64 {
    eval_p(0, l, m, n, r1, prev)
}

fn eval_v(l: usize, m: isize, n: isize, r1: &DegreeBlock, prev: &DegreeBlock) -> f64 {
    if m == 0 {
        eval_p(1, l, 1, n, r1, prev) + eval_p(-1, l, -1, n, r1, prev)
    } else if m > 0 {
        let d = delta(m, 1);
        eval_p(1, l, m - 1, n, r1, prev) * (1.0 + d).sqrt()
            - eval_p(-1, l, -m + 1, n, r1, prev) * (1.0 - d)
    } else {
        let d = delta(m, -1);
        eval_p(1, l, m + 1, n, r1, prev) * (1.0 - d)
            + eval_p(-1, l, -m - 1, n, r1, prev) * (1.0 + d).sqrt()
    }
}

fn eval_w(l: usize, m: isize, n: isize, r1: &DegreeBlock, prev: &DegreeBlock) -> f64 {
    if m == 0 {
        0.0
    } else if m > 0 {
        eval_p(1, l, m + 1, n, r1, prev) + eval_p(-1, l, -m - 1, n, r1, prev)
    } else {
        eval_p(1, l, m - 1, n, r1, prev) - eval_p(-1, l, -m + 1, n, r1, prev)
    }
}

fn build_next_real_sh_block(l: usize, r1: &DegreeBlock, prev: &DegreeBlock) -> DegreeBlock {
    let mut block = DegreeBlock::identity(l);
    let l_i = l as isize;
    let l_f = l as f64;
    for m in -l_i..=l_i {
        let abs_m = m.abs() as f64;
        let d_m0 = delta(m, 0);
        for n in -l_i..=l_i {
            let denom = if n.abs() == l_i {
                (2.0 * l_f) * (2.0 * l_f - 1.0)
            } else {
                (l_f + n as f64) * (l_f - n as f64)
            };

            let u_num = (l_f + m as f64) * (l_f - m as f64);
            let u = if u_num > 0.0 {
                (u_num / denom).sqrt()
            } else {
                0.0
            };

            let v_num = (1.0 + d_m0) * (l_f + abs_m - 1.0) * (l_f + abs_m);
            let v = if v_num > 0.0 {
                0.5 * (v_num / denom).sqrt() * (1.0 - 2.0 * d_m0)
            } else {
                0.0
            };

            let w_num = (l_f - abs_m - 1.0) * (l_f - abs_m);
            let w = if w_num > 0.0 {
                -0.5 * (w_num / denom).sqrt() * (1.0 - d_m0)
            } else {
                0.0
            };

            let mut sum = 0.0;
            if u != 0.0 {
                sum += u * eval_u(l, m, n, r1, prev);
            }
            if v != 0.0 {
                sum += v * eval_v(l, m, n, r1, prev);
            }
            if w != 0.0 {
                sum += w * eval_w(l, m, n, r1, prev);
            }
            block.set(m, n, sum);
        }
    }
    block
}

#[derive(Debug, Clone, PartialEq)]
pub struct RotationAuditReport {
    pub order: usize,
    pub channel_count: usize,
    pub max_ortho_error: f64,
    pub max_det_deviation: f64,
    pub cross_degree_leakage: f64,
    pub per_degree_ortho_error: BTreeMap<usize, f64>,
    pub failed_degrees: BTreeSet<usize>,
    pub tolerance: f64,
    pub is_valid: bool,
}

pub fn encode_sn3d_direction(order: AmbisonicOrder, direction: SphericalDirection) -> Vec<f64> {
    let unit = direction.to_unit_vec3();
    encode_sn3d_unit_vec3(order, unit)
}

pub fn encode_sn3d_unit_vec3(order: AmbisonicOrder, unit: Vec3) -> Vec<f64> {
    let max_l = order.get();
    let total = order.channel_count();
    let mut coeffs = vec![0.0; total];
    let z = unit.z.clamp(-1.0, 1.0);
    let xy_sq = (1.0 - z * z).max(0.0);
    let sin_theta = xy_sq.sqrt();
    let phi = unit.y.atan2(unit.x);

    let mut cos_m = vec![1.0; max_l + 1];
    let mut sin_m = vec![0.0; max_l + 1];
    for m in 1..=max_l {
        let mf = m as f64;
        cos_m[m] = (mf * phi).cos();
        sin_m[m] = (mf * phi).sin();
    }

    let mut p_diag = vec![1.0_f64; max_l + 1];
    for m in 1..=max_l {
        p_diag[m] = p_diag[m - 1] * ((2 * m - 1) as f64) * sin_theta;
    }
    for l in 0..=max_l {
        for m in 0..=l {
            let p_lm = if m == l {
                p_diag[m]
            } else {
                let mut p_prev_prev = p_diag[m];
                let mut p_prev = z * ((2 * m + 1) as f64) * p_prev_prev;
                if l == m + 1 {
                    p_prev
                } else {
                    for deg in (m + 2)..=l {
                        let df = deg as f64;
                        let mf = m as f64;
                        let next = ((2.0 * df - 1.0) * z * p_prev - (df + mf - 1.0) * p_prev_prev)
                            / (df - mf);
                        p_prev_prev = p_prev;
                        p_prev = next;
                    }
                    p_prev
                }
            };
            let norm = sn3d_norm_factor(l, m);
            if m == 0 {
                let acn = l * (l + 1);
                coeffs[acn] = norm * p_lm;
            } else {
                let acn_pos = l * (l + 1) + m;
                let acn_neg = l * (l + 1) - m;
                coeffs[acn_pos] = norm * p_lm * cos_m[m];
                coeffs[acn_neg] = norm * p_lm * sin_m[m];
            }
        }
    }
    coeffs
}

fn sn3d_norm_factor(l: usize, m: usize) -> f64 {
    if m == 0 {
        return 1.0;
    }
    let mut ratio = 1.0_f64;
    let start = l - m + 1;
    let end = l + m;
    for k in start..=end {
        ratio /= k as f64;
    }
    (2.0 * ratio).sqrt()
}

pub fn convert_normalization(
    order: AmbisonicOrder,
    from: NormalizationScheme,
    to: NormalizationScheme,
    input: &[f64],
    output: &mut [f64],
) -> Result<(), HoaRotationError> {
    let expected = order.channel_count();
    if input.len() != expected {
        return Err(HoaRotationError::ChannelCountMismatch {
            side: "输入",
            expected,
            actual: input.len(),
        });
    }
    if output.len() != expected {
        return Err(HoaRotationError::ChannelCountMismatch {
            side: "输出",
            expected,
            actual: output.len(),
        });
    }
    if from == to {
        output.copy_from_slice(input);
        return Ok(());
    }
    if (from == NormalizationScheme::Fuma || to == NormalizationScheme::Fuma) && order.get() != 1 {
        return Err(HoaRotationError::UnsupportedFumaOrder { order: order.get() });
    }
    let mut temp = vec![0.0; expected];
    match from {
        NormalizationScheme::Sn3d => temp.copy_from_slice(input),
        NormalizationScheme::N3d => {
            for l in 0..=order.get() {
                let scale = 1.0 / ((2 * l + 1) as f64).sqrt();
                let start = AmbisonicOrder::degree_offset(l);
                let width = AmbisonicOrder::degree_width(l);
                for i in 0..width {
                    temp[start + i] = input[start + i] * scale;
                }
            }
        }
        NormalizationScheme::Fuma => {
            temp[0] = input[0] * 2.0_f64.sqrt();
            temp[1] = input[2];
            temp[2] = input[3];
            temp[3] = input[1];
        }
    }
    match to {
        NormalizationScheme::Sn3d => output.copy_from_slice(&temp),
        NormalizationScheme::N3d => {
            for l in 0..=order.get() {
                let scale = ((2 * l + 1) as f64).sqrt();
                let start = AmbisonicOrder::degree_offset(l);
                let width = AmbisonicOrder::degree_width(l);
                for i in 0..width {
                    output[start + i] = temp[start + i] * scale;
                }
            }
        }
        NormalizationScheme::Fuma => {
            output[0] = temp[0] / 2.0_f64.sqrt();
            output[1] = temp[3];
            output[2] = temp[1];
            output[3] = temp[2];
        }
    }
    Ok(())
}

pub fn frame_energy(frame: &[f64]) -> f64 {
    frame.iter().map(|v| v * v).sum()
}

pub fn degree_energy_profile(
    order: AmbisonicOrder,
    frame: &[f64],
) -> Result<BTreeMap<usize, f64>, HoaRotationError> {
    let expected = order.channel_count();
    if frame.len() != expected {
        return Err(HoaRotationError::ChannelCountMismatch {
            side: "声场帧",
            expected,
            actual: frame.len(),
        });
    }
    let mut profile = BTreeMap::new();
    for l in 0..=order.get() {
        let start = AmbisonicOrder::degree_offset(l);
        let width = AmbisonicOrder::degree_width(l);
        let energy: f64 = frame[start..start + width].iter().map(|v| v * v).sum();
        profile.insert(l, energy);
    }
    Ok(profile)
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadTrackerConfig {
    pub name: String,
    pub order: AmbisonicOrder,
    pub smoothing_tau_ms: f64,
    pub deadzone_deg: f64,
    pub max_angular_speed_deg_per_sec: f64,
    pub source_convention: CoordinateConvention,
}

impl HeadTrackerConfig {
    pub fn validate(&self) -> Result<(), HoaRotationError> {
        if self.name.trim().is_empty() {
            return Err(HoaRotationError::EmptyName {
                field: "tracker_name",
            });
        }
        ensure_finite("smoothing_tau_ms", self.smoothing_tau_ms)?;
        ensure_finite("deadzone_deg", self.deadzone_deg)?;
        ensure_finite(
            "max_angular_speed_deg_per_sec",
            self.max_angular_speed_deg_per_sec,
        )?;
        if self.smoothing_tau_ms < 0.0 {
            return Err(HoaRotationError::InvalidSmootherParam {
                field: "smoothing_tau_ms",
                value: self.smoothing_tau_ms,
            });
        }
        if self.deadzone_deg < 0.0 || self.deadzone_deg > 15.0 {
            return Err(HoaRotationError::InvalidSmootherParam {
                field: "deadzone_deg",
                value: self.deadzone_deg,
            });
        }
        if self.max_angular_speed_deg_per_sec <= 0.0 {
            return Err(HoaRotationError::InvalidSmootherParam {
                field: "max_angular_speed_deg_per_sec",
                value: self.max_angular_speed_deg_per_sec,
            });
        }
        Ok(())
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut h = 0xcbf29ce484222325_u64;
        for b in self.name.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100000001b3_u64);
        }
        for val in [
            self.order.get() as u64,
            self.smoothing_tau_ms.to_bits(),
            self.deadzone_deg.to_bits(),
            self.max_angular_speed_deg_per_sec.to_bits(),
            convention_code(self.source_convention),
        ] {
            for b in val.to_le_bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x100000001b3_u64);
            }
        }
        h
    }
}

fn convention_code(conv: CoordinateConvention) -> u64 {
    match conv {
        CoordinateConvention::AmbiXRightHandedZUp => 1,
        CoordinateConvention::UnityLeftHandedYUp => 2,
        CoordinateConvention::OpenGlRightHandedYUp => 3,
    }
}

pub fn head_tracking_foa_default() -> Result<HeadTrackerConfig, HoaRotationError> {
    Ok(HeadTrackerConfig {
        name: "一阶头部追踪默认".to_string(),
        order: AmbisonicOrder::new(1)?,
        smoothing_tau_ms: 18.0,
        deadzone_deg: 0.25,
        max_angular_speed_deg_per_sec: 720.0,
        source_convention: CoordinateConvention::AmbiXRightHandedZUp,
    })
}

pub fn spatial_mix_3oa_default() -> Result<HeadTrackerConfig, HoaRotationError> {
    Ok(HeadTrackerConfig {
        name: "三阶空间混音默认".to_string(),
        order: AmbisonicOrder::new(3)?,
        smoothing_tau_ms: 12.0,
        deadzone_deg: 0.1,
        max_angular_speed_deg_per_sec: 1080.0,
        source_convention: CoordinateConvention::AmbiXRightHandedZUp,
    })
}

pub fn broadcast_5oa_precision() -> Result<HeadTrackerConfig, HoaRotationError> {
    Ok(HeadTrackerConfig {
        name: "五阶广电高精度".to_string(),
        order: AmbisonicOrder::new(5)?,
        smoothing_tau_ms: 8.0,
        deadzone_deg: 0.05,
        max_angular_speed_deg_per_sec: 1440.0,
        source_convention: CoordinateConvention::AmbiXRightHandedZUp,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadTrackerSmoother {
    config: HeadTrackerConfig,
    tare_inverse: Quaternion,
    current_quat: Quaternion,
    sample_count: u64,
}

impl HeadTrackerSmoother {
    pub fn new(config: HeadTrackerConfig) -> Result<Self, HoaRotationError> {
        config.validate()?;
        Ok(Self {
            config,
            tare_inverse: Quaternion::identity(),
            current_quat: Quaternion::identity(),
            sample_count: 0,
        })
    }

    pub fn config(&self) -> &HeadTrackerConfig {
        &self.config
    }

    pub fn current_quaternion(&self) -> Quaternion {
        self.current_quat
    }

    pub fn sample_count(&self) -> u64 {
        self.sample_count
    }

    pub fn tare(&mut self, current_raw_quat: Quaternion) -> Result<(), HoaRotationError> {
        self.tare_inverse = current_raw_quat.inverse()?;
        self.current_quat = Quaternion::identity();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.tare_inverse = Quaternion::identity();
        self.current_quat = Quaternion::identity();
        self.sample_count = 0;
    }

    pub fn update(
        &mut self,
        raw_quat: Quaternion,
        dt_seconds: f64,
    ) -> Result<Quaternion, HoaRotationError> {
        ensure_finite("dt_seconds", dt_seconds)?;
        if dt_seconds <= 0.0 {
            return Err(HoaRotationError::InvalidDeltaTime { dt_seconds });
        }
        let relative = self.tare_inverse.mul(raw_quat.normalized()?).normalized()?;
        let dist_deg = self.current_quat.angular_distance_deg(relative);
        if dist_deg < self.config.deadzone_deg {
            self.sample_count += 1;
            return Ok(self.current_quat);
        }
        let tau_sec = self.config.smoothing_tau_ms * 0.001;
        let alpha = if tau_sec <= 1.0e-9 {
            1.0
        } else {
            1.0 - (-dt_seconds / tau_sec).exp()
        };
        let max_step_deg = self.config.max_angular_speed_deg_per_sec * dt_seconds;
        let capped_alpha = if dist_deg * alpha > max_step_deg && dist_deg > 1.0e-9 {
            (max_step_deg / dist_deg).clamp(0.0, 1.0)
        } else {
            alpha
        };
        self.current_quat = self.current_quat.slerp(relative, capped_alpha)?;
        self.sample_count += 1;
        Ok(self.current_quat)
    }

    pub fn current_rotation_matrix(&self) -> Result<BlockRotationMatrix, HoaRotationError> {
        BlockRotationMatrix::from_quaternion(self.config.order, self.current_quat)
    }
}

pub fn rotate_block_with_slerp_planar(
    order: AmbisonicOrder,
    start_quat: Quaternion,
    end_quat: Quaternion,
    input_planar: &[f64],
    output_planar: &mut [f64],
    frames: usize,
    sub_block_frames: usize,
) -> Result<(), HoaRotationError> {
    if frames == 0 {
        return Err(HoaRotationError::InvalidBlockSize { block_size: frames });
    }
    if sub_block_frames == 0 {
        return Err(HoaRotationError::InvalidBlockSize {
            block_size: sub_block_frames,
        });
    }
    let channels = order.channel_count();
    let required = frames.saturating_mul(channels);
    if input_planar.len() < required {
        return Err(HoaRotationError::InvalidFrameLayout {
            frames,
            channels,
            buffer_len: input_planar.len(),
        });
    }
    if output_planar.len() < required {
        return Err(HoaRotationError::InvalidFrameLayout {
            frames,
            channels,
            buffer_len: output_planar.len(),
        });
    }
    let mut in_frame = vec![0.0; channels];
    let mut out_frame = vec![0.0; channels];
    let mut start_s = 0usize;
    while start_s < frames {
        let end_s = (start_s + sub_block_frames).min(frames);
        let mid = 0.5 * ((start_s + end_s - 1) as f64);
        let t = if frames > 1 {
            mid / ((frames - 1) as f64)
        } else {
            1.0
        };
        let q = start_quat.slerp(end_quat, t)?;
        let rot = BlockRotationMatrix::from_quaternion(order, q)?;
        for s in start_s..end_s {
            for ch in 0..channels {
                in_frame[ch] = input_planar[ch * frames + s];
            }
            rot.rotate_frame(&in_frame, &mut out_frame)?;
            for ch in 0..channels {
                output_planar[ch * frames + s] = out_frame[ch];
            }
        }
        start_s = end_s;
    }
    Ok(())
}

fn ensure_finite(field: &'static str, value: f64) -> Result<(), HoaRotationError> {
    if !value.is_finite() {
        return Err(HoaRotationError::NonFiniteValue { field, value });
    }
    Ok(())
}

fn wrap_angle_deg(angle_deg: f64) -> f64 {
    let mut a = (angle_deg + 180.0) % 360.0;
    if a < 0.0 {
        a += 360.0;
    }
    a - 180.0
}

#[cfg(test)]
mod tests;
