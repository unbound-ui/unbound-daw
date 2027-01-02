use core::f64::consts::PI;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SPEC_CODE: &str = "SPATIAL-W92";
const MIN_HOA_ORDER: usize = 1;
const MAX_HOA_ORDER: usize = 5;
const NORM_EPSILON: f64 = 1.0e-12;
const GIMBAL_LOCK_SIN_LIMIT: f64 = 1.0 - 1.0e-9;
const DEFAULT_AUDIT_TOLERANCE: f64 = 1.0e-10;
const RECOMMENDED_MAX_STEP_RAD: f64 = 0.03490658503988659;

pub fn spec_id() -> &'static str {
    SPEC_CODE
}

pub fn min_hoa_order() -> usize {
    MIN_HOA_ORDER
}

pub fn max_hoa_order() -> usize {
    MAX_HOA_ORDER
}

pub fn default_audit_tolerance() -> f64 {
    DEFAULT_AUDIT_TOLERANCE
}

pub fn recommended_max_step_rad() -> f64 {
    RECOMMENDED_MAX_STEP_RAD
}

#[derive(Debug, Clone, PartialEq)]
pub enum HoaRotationError {
    UnsupportedOrder(usize),
    InvalidChannelCount {
        order: usize,
        required: usize,
        actual: usize,
    },
    InvalidAcnCoordinate {
        degree: usize,
        index_m: isize,
    },
    InvalidAcnChannel {
        acn: usize,
        max_channels: usize,
    },
    NonFiniteAngle(&'static str, f64),
    InvalidVector(&'static str),
    NonFiniteCoefficient(usize),
    InvalidTolerance(f64),
    InvalidInterpolationConfig(&'static str),
    DegreeOutOfRange {
        degree: usize,
        order: usize,
    },
    MatrixIncompatible(&'static str),
}

impl fmt::Display for HoaRotationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedOrder(order) => {
                write!(
                    f,
                    "不支持的 Ambisonics 阶数 {}：规范仅允许 1 至 5 阶",
                    order
                )
            }
            Self::InvalidChannelCount {
                order,
                required,
                actual,
            } => {
                write!(
                    f,
                    "通道数不匹配：{} 阶需要 {} 个 ACN 通道，实际为 {} 个",
                    order, required, actual
                )
            }
            Self::InvalidAcnCoordinate { degree, index_m } => {
                write!(
                    f,
                    "非法球谐索引：阶数 l={} 时 m={} 超出 [-{}, {}]",
                    degree, index_m, degree, degree
                )
            }
            Self::InvalidAcnChannel { acn, max_channels } => {
                write!(
                    f,
                    "非法 ACN 通道号 {}：有效范围为 0 至 {}",
                    acn,
                    max_channels.saturating_sub(1)
                )
            }
            Self::NonFiniteAngle(name, v) => write!(f, "旋转角度参数「{}」非有限数值：{}", name, v),
            Self::InvalidVector(r) => write!(f, "非法向量或四元数：{}", r),
            Self::NonFiniteCoefficient(ch) => write!(f, "球谐系数第 {} 号 ACN 通道非有限数值", ch),
            Self::InvalidTolerance(v) => write!(f, "审计容差非法：必须为正有限数值，当前为 {}", v),
            Self::InvalidInterpolationConfig(r) => write!(f, "块间插值配置非法：{}", r),
            Self::DegreeOutOfRange { degree, order } => {
                write!(f, "子块阶数 {} 超出矩阵最高阶数 {}", degree, order)
            }
            Self::MatrixIncompatible(r) => write!(f, "旋转矩阵不兼容：{}", r),
        }
    }
}

impl std::error::Error for HoaRotationError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalizationScheme {
    Sn3d,
    N3d,
}

impl NormalizationScheme {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sn3d => "SN3D（施密特半归一化）",
            Self::N3d => "N3D（全正交归一化）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterpolationCurve {
    LinearSlerp,
    SmoothstepSlerp,
    CosineSlerp,
}

impl InterpolationCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LinearSlerp => "线性球面插值（SLERP）",
            Self::SmoothstepSlerp => "三次平滑阶跃球面插值（Smoothstep SLERP）",
            Self::CosineSlerp => "余弦缓动球面插值（Cosine SLERP）",
        }
    }

    pub fn shape_progress(self, raw_t: f64) -> f64 {
        let t = raw_t.clamp(0.0, 1.0);
        match self {
            Self::LinearSlerp => t,
            Self::SmoothstepSlerp => t * t * (3.0 - 2.0 * t),
            Self::CosineSlerp => 0.5 * (1.0 - (PI * t).cos()),
        }
    }
}

pub fn validate_order(order: usize) -> Result<(), HoaRotationError> {
    if (MIN_HOA_ORDER..=MAX_HOA_ORDER).contains(&order) {
        Ok(())
    } else {
        Err(HoaRotationError::UnsupportedOrder(order))
    }
}

pub fn channel_count_for_order(order: usize) -> Result<usize, HoaRotationError> {
    validate_order(order)?;
    Ok((order + 1) * (order + 1))
}

pub fn acn_index(degree: usize, index_m: isize) -> Result<usize, HoaRotationError> {
    if degree > MAX_HOA_ORDER {
        return Err(HoaRotationError::UnsupportedOrder(degree));
    }
    let degree_i = degree as isize;
    if index_m < -degree_i || index_m > degree_i {
        return Err(HoaRotationError::InvalidAcnCoordinate { degree, index_m });
    }
    Ok(((degree * degree + degree) as isize + index_m) as usize)
}

pub fn acn_to_degree_m(acn: usize, order: usize) -> Result<(usize, isize), HoaRotationError> {
    let max_channels = channel_count_for_order(order)?;
    if acn >= max_channels {
        return Err(HoaRotationError::InvalidAcnChannel { acn, max_channels });
    }
    let mut degree = 0usize;
    while (degree + 1) * (degree + 1) <= acn {
        degree += 1;
    }
    Ok((
        degree,
        (acn as isize) - ((degree * degree + degree) as isize),
    ))
}

pub fn sn3d_to_n3d_gain(degree: usize) -> f64 {
    ((2 * degree + 1) as f64).sqrt()
}

pub fn convert_normalization(
    coeffs: &[f64],
    order: usize,
    from: NormalizationScheme,
    to: NormalizationScheme,
) -> Result<Vec<f64>, HoaRotationError> {
    let required = channel_count_for_order(order)?;
    if coeffs.len() != required {
        return Err(HoaRotationError::InvalidChannelCount {
            order,
            required,
            actual: coeffs.len(),
        });
    }
    validate_coefficients(coeffs)?;
    if from == to {
        return Ok(coeffs.to_vec());
    }
    let mut out = vec![0.0; required];
    for degree in 0..=order {
        let gain = match (from, to) {
            (NormalizationScheme::Sn3d, NormalizationScheme::N3d) => sn3d_to_n3d_gain(degree),
            (NormalizationScheme::N3d, NormalizationScheme::Sn3d) => 1.0 / sn3d_to_n3d_gain(degree),
            _ => 1.0,
        };
        let start = degree * degree;
        for offset in 0..(2 * degree + 1) {
            out[start + offset] = coeffs[start + offset] * gain;
        }
    }
    Ok(out)
}

fn validate_coefficients(coeffs: &[f64]) -> Result<(), HoaRotationError> {
    if let Some((idx, _)) = coeffs.iter().enumerate().find(|(_, v)| !v.is_finite()) {
        return Err(HoaRotationError::NonFiniteCoefficient(idx));
    }
    Ok(())
}

fn validate_tolerance(tolerance: f64) -> Result<(), HoaRotationError> {
    if tolerance.is_finite() && tolerance > 0.0 {
        Ok(())
    } else {
        Err(HoaRotationError::InvalidTolerance(tolerance))
    }
}

pub fn wrap_angle_pi(angle_rad: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let mut wrapped = (angle_rad + PI).rem_euclid(two_pi) - PI;
    if wrapped <= -PI {
        wrapped += two_pi;
    }
    wrapped
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAngles {
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
}

impl EulerAngles {
    pub fn zero() -> Self {
        Self {
            yaw_rad: 0.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
        }
    }

    pub fn from_radians(
        yaw_rad: f64,
        pitch_rad: f64,
        roll_rad: f64,
    ) -> Result<Self, HoaRotationError> {
        let angles = Self {
            yaw_rad,
            pitch_rad,
            roll_rad,
        };
        angles.validate()?;
        Ok(angles)
    }

    pub fn from_degrees(
        yaw_deg: f64,
        pitch_deg: f64,
        roll_deg: f64,
    ) -> Result<Self, HoaRotationError> {
        Self::from_radians(
            yaw_deg.to_radians(),
            pitch_deg.to_radians(),
            roll_deg.to_radians(),
        )
    }

    pub fn validate(&self) -> Result<(), HoaRotationError> {
        for (name, val) in [
            ("偏航角（Yaw）", self.yaw_rad),
            ("俯仰角（Pitch）", self.pitch_rad),
            ("横滚角（Roll）", self.roll_rad),
        ] {
            if !val.is_finite() {
                return Err(HoaRotationError::NonFiniteAngle(name, val));
            }
        }
        Ok(())
    }

    pub fn to_degrees(&self) -> (f64, f64, f64) {
        (
            self.yaw_rad.to_degrees(),
            self.pitch_rad.to_degrees(),
            self.roll_rad.to_degrees(),
        )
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

    pub fn from_raw(w: f64, x: f64, y: f64, z: f64) -> Result<Self, HoaRotationError> {
        if !w.is_finite() || !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err(HoaRotationError::InvalidVector("四元数分量包含非有限数值"));
        }
        let norm_sq = w * w + x * x + y * y + z * z;
        if !norm_sq.is_finite() || norm_sq <= NORM_EPSILON * NORM_EPSILON {
            return Err(HoaRotationError::InvalidVector("四元数模长过小或为零"));
        }
        let inv = 1.0 / norm_sq.sqrt();
        Ok(Self {
            w: w * inv,
            x: x * inv,
            y: y * inv,
            z: z * inv,
        })
    }

    pub fn from_euler(euler: EulerAngles) -> Result<Self, HoaRotationError> {
        euler.validate()?;
        let (sy, cy) = (0.5 * euler.yaw_rad).sin_cos();
        let (sp, cp) = (0.5 * euler.pitch_rad).sin_cos();
        let (sr, cr) = (0.5 * euler.roll_rad).sin_cos();
        Self::from_raw(
            cy * cp * cr + sy * sp * sr,
            cy * cp * sr - sy * sp * cr,
            cy * sp * cr + sy * cp * sr,
            sy * cp * cr - cy * sp * sr,
        )
    }

    pub fn from_axis_angle(axis: [f64; 3], angle_rad: f64) -> Result<Self, HoaRotationError> {
        if !angle_rad.is_finite() {
            return Err(HoaRotationError::NonFiniteAngle("轴角旋转角", angle_rad));
        }
        if !axis[0].is_finite() || !axis[1].is_finite() || !axis[2].is_finite() {
            return Err(HoaRotationError::InvalidVector("旋转轴包含非有限数值"));
        }
        let norm_sq = axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2];
        if !norm_sq.is_finite() || norm_sq <= NORM_EPSILON * NORM_EPSILON {
            return Err(HoaRotationError::InvalidVector("旋转轴模长过小或为零"));
        }
        let inv = 1.0 / norm_sq.sqrt();
        let (s, c) = (0.5 * angle_rad).sin_cos();
        Self::from_raw(c, axis[0] * inv * s, axis[1] * inv * s, axis[2] * inv * s)
    }

    pub fn to_euler(&self) -> EulerAngles {
        let sin_pitch = (2.0 * (self.w * self.y - self.z * self.x)).clamp(-1.0, 1.0);
        if sin_pitch.abs() >= GIMBAL_LOCK_SIN_LIMIT {
            let mat = self.to_cartesian_matrix();
            EulerAngles {
                yaw_rad: wrap_angle_pi((-mat.m[0][1]).atan2(mat.m[1][1])),
                pitch_rad: if sin_pitch >= 0.0 {
                    0.5 * PI
                } else {
                    -0.5 * PI
                },
                roll_rad: 0.0,
            }
        } else {
            EulerAngles {
                yaw_rad: wrap_angle_pi(
                    (2.0 * (self.w * self.z + self.x * self.y))
                        .atan2(1.0 - 2.0 * (self.y * self.y + self.z * self.z)),
                ),
                pitch_rad: sin_pitch.asin(),
                roll_rad: wrap_angle_pi(
                    (2.0 * (self.w * self.x + self.y * self.z))
                        .atan2(1.0 - 2.0 * (self.x * self.x + self.y * self.y)),
                ),
            }
        }
    }

    pub fn to_cartesian_matrix(&self) -> CartesianMatrix3 {
        let (ww, xx, yy, zz) = (
            self.w * self.w,
            self.x * self.x,
            self.y * self.y,
            self.z * self.z,
        );
        let (wx, wy, wz) = (self.w * self.x, self.w * self.y, self.w * self.z);
        let (xy, xz, yz) = (self.x * self.y, self.x * self.z, self.y * self.z);
        CartesianMatrix3 {
            m: [
                [ww + xx - yy - zz, 2.0 * (xy - wz), 2.0 * (xz + wy)],
                [2.0 * (xy + wz), ww - xx + yy - zz, 2.0 * (yz - wx)],
                [2.0 * (xz - wy), 2.0 * (yz + wx), ww - xx - yy + zz],
            ],
        }
    }

    pub fn conjugate(&self) -> Self {
        Self {
            w: self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }

    pub fn multiply(&self, rhs: Self) -> Self {
        match Self::from_raw(
            self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z,
            self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y,
            self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x,
            self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w,
        ) {
            Ok(q) => q,
            Err(_) => Self::identity(),
        }
    }

    pub fn dot(&self, rhs: Self) -> f64 {
        self.w * rhs.w + self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    pub fn angular_distance_rad(&self, rhs: Self) -> f64 {
        2.0 * self.dot(rhs).abs().clamp(0.0, 1.0).acos()
    }

    pub fn slerp(&self, target: Self, raw_t: f64) -> Self {
        let t = raw_t.clamp(0.0, 1.0);
        let mut dot = self.dot(target);
        let mut rhs = target;
        if dot < 0.0 {
            dot = -dot;
            rhs = Self {
                w: -target.w,
                x: -target.x,
                y: -target.y,
                z: -target.z,
            };
        }
        let clamped_dot = dot.clamp(0.0, 1.0);
        let (s0, s1) = if clamped_dot > 0.9999995 {
            (1.0 - t, t)
        } else {
            let theta = clamped_dot.acos();
            let sin_t = theta.sin();
            (((1.0 - t) * theta).sin() / sin_t, (t * theta).sin() / sin_t)
        };
        match Self::from_raw(
            s0 * self.w + s1 * rhs.w,
            s0 * self.x + s1 * rhs.x,
            s0 * self.y + s1 * rhs.y,
            s0 * self.z + s1 * rhs.z,
        ) {
            Ok(q) => q,
            Err(_) => *self,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CartesianMatrix3 {
    pub m: [[f64; 3]; 3],
}

impl CartesianMatrix3 {
    pub fn from_euler(euler: EulerAngles) -> Result<Self, HoaRotationError> {
        euler.validate()?;
        let (sy, cy) = euler.yaw_rad.sin_cos();
        let (sp, cp) = euler.pitch_rad.sin_cos();
        let (sr, cr) = euler.roll_rad.sin_cos();
        Ok(Self {
            m: [
                [cy * cp, cy * sp * sr - sy * cr, cy * sp * cr + sy * sr],
                [sy * cp, sy * sp * sr + cy * cr, sy * sp * cr - cy * sr],
                [-sp, cp * sr, cp * cr],
            ],
        })
    }

    pub fn transform_vec3(&self, v: [f64; 3]) -> [f64; 3] {
        [
            self.m[0][0] * v[0] + self.m[0][1] * v[1] + self.m[0][2] * v[2],
            self.m[1][0] * v[0] + self.m[1][1] * v[1] + self.m[1][2] * v[2],
            self.m[2][0] * v[0] + self.m[2][1] * v[1] + self.m[2][2] * v[2],
        ]
    }

    pub fn determinant(&self) -> f64 {
        self.m[0][0] * (self.m[1][1] * self.m[2][2] - self.m[1][2] * self.m[2][1])
            - self.m[0][1] * (self.m[1][0] * self.m[2][2] - self.m[1][2] * self.m[2][0])
            + self.m[0][2] * (self.m[1][0] * self.m[2][1] - self.m[1][1] * self.m[2][0])
    }

    pub fn max_orthogonality_error(&self) -> f64 {
        let mut max_err = 0.0f64;
        for r in 0..3 {
            for c in 0..3 {
                let dot = self.m[0][r] * self.m[0][c]
                    + self.m[1][r] * self.m[1][c]
                    + self.m[2][r] * self.m[2][c];
                max_err = max_err.max((dot - if r == c { 1.0 } else { 0.0 }).abs());
            }
        }
        max_err
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DegreeRotationBlock {
    degree: usize,
    size: usize,
    elements: Vec<f64>,
}

type Block = DegreeRotationBlock;

impl DegreeRotationBlock {
    pub fn degree(&self) -> usize {
        self.degree
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn get(&self, row_m: isize, col_n: isize) -> Result<f64, HoaRotationError> {
        let l = self.degree as isize;
        if row_m < -l || row_m > l {
            return Err(HoaRotationError::InvalidAcnCoordinate {
                degree: self.degree,
                index_m: row_m,
            });
        }
        if col_n < -l || col_n > l {
            return Err(HoaRotationError::InvalidAcnCoordinate {
                degree: self.degree,
                index_m: col_n,
            });
        }
        Ok(self.at(row_m, col_n))
    }

    fn at(&self, row_m: isize, col_n: isize) -> f64 {
        let l = self.degree as isize;
        self.elements[((row_m + l) as usize) * self.size + ((col_n + l) as usize)]
    }

    pub fn apply_slice(&self, input: &[f64]) -> Result<Vec<f64>, HoaRotationError> {
        if input.len() != self.size {
            return Err(HoaRotationError::InvalidChannelCount {
                order: self.degree,
                required: self.size,
                actual: input.len(),
            });
        }
        let mut out = vec![0.0; self.size];
        for r in 0..self.size {
            let mut sum = 0.0;
            for c in 0..self.size {
                sum += self.elements[r * self.size + c] * input[c];
            }
            out[r] = sum;
        }
        Ok(out)
    }

    pub fn transpose(&self) -> Self {
        let mut elements = vec![0.0; self.size * self.size];
        for r in 0..self.size {
            for c in 0..self.size {
                elements[c * self.size + r] = self.elements[r * self.size + c];
            }
        }
        Self {
            degree: self.degree,
            size: self.size,
            elements,
        }
    }

    pub fn multiply(&self, rhs: &Self) -> Result<Self, HoaRotationError> {
        if self.degree != rhs.degree {
            return Err(HoaRotationError::MatrixIncompatible(
                "子块阶数不一致，无法相乘",
            ));
        }
        let mut elements = vec![0.0; self.size * self.size];
        for r in 0..self.size {
            for c in 0..self.size {
                let mut sum = 0.0;
                for k in 0..self.size {
                    sum += self.elements[r * self.size + k] * rhs.elements[k * self.size + c];
                }
                elements[r * self.size + c] = sum;
            }
        }
        Ok(Self {
            degree: self.degree,
            size: self.size,
            elements,
        })
    }

    pub fn orthogonality_metrics(&self) -> (f64, f64) {
        let (mut max_err, mut frob_sq) = (0.0f64, 0.0f64);
        for r in 0..self.size {
            for c in 0..self.size {
                let mut dot = 0.0;
                for k in 0..self.size {
                    dot += self.elements[k * self.size + r] * self.elements[k * self.size + c];
                }
                let diff = (dot - if r == c { 1.0 } else { 0.0 }).abs();
                max_err = max_err.max(diff);
                frob_sq += diff * diff;
            }
        }
        (max_err, frob_sq.sqrt())
    }
}

fn delta(a: isize, b: isize) -> f64 {
    if a == b { 1.0 } else { 0.0 }
}

fn ivanic_p(i: isize, l: isize, a: isize, b: isize, r1: &Block, prev: &Block) -> f64 {
    if b == l {
        r1.at(i, 1) * prev.at(a, l - 1) - r1.at(i, -1) * prev.at(a, -(l - 1))
    } else if b == -l {
        r1.at(i, 1) * prev.at(a, -(l - 1)) + r1.at(i, -1) * prev.at(a, l - 1)
    } else {
        r1.at(i, 0) * prev.at(a, b)
    }
}

fn ivanic_v(l: isize, m: isize, n: isize, r1: &Block, prev: &Block) -> f64 {
    if m == 0 {
        ivanic_p(1, l, 1, n, r1, prev) + ivanic_p(-1, l, -1, n, r1, prev)
    } else if m > 0 {
        let d1 = delta(m, 1);
        ivanic_p(1, l, m - 1, n, r1, prev) * (1.0 + d1).sqrt()
            - ivanic_p(-1, l, -(m - 1), n, r1, prev) * (1.0 - d1)
    } else {
        let dm1 = delta(m, -1);
        ivanic_p(1, l, m + 1, n, r1, prev) * (1.0 - dm1)
            + ivanic_p(-1, l, -(m + 1), n, r1, prev) * (1.0 + dm1).sqrt()
    }
}

fn ivanic_w(l: isize, m: isize, n: isize, r1: &Block, prev: &Block) -> f64 {
    if m > 0 {
        ivanic_p(1, l, m + 1, n, r1, prev) + ivanic_p(-1, l, -(m + 1), n, r1, prev)
    } else {
        ivanic_p(1, l, m - 1, n, r1, prev) - ivanic_p(-1, l, -(m - 1), n, r1, prev)
    }
}

fn build_ivanic_ruedenberg_block(degree: usize, r1: &Block, prev: &Block) -> Block {
    let l = degree as isize;
    let size = 2 * degree + 1;
    let mut elements = vec![0.0; size * size];
    for row_idx in 0..size {
        let m = (row_idx as isize) - l;
        let abs_m = m.abs();
        let d0 = delta(m, 0);
        for col_idx in 0..size {
            let n = (col_idx as isize) - l;
            let denom = if n.abs() == l {
                (2 * l * (2 * l - 1)) as f64
            } else {
                ((l + n) * (l - n)) as f64
            };
            let u_num = ((l + m) * (l - m)) as f64;
            let v_num = (1.0 + d0) * ((l + abs_m - 1) * (l + abs_m)) as f64;
            let w_num = ((l - abs_m - 1) * (l - abs_m)) as f64;
            let mut val = 0.0;
            if u_num > 0.0 {
                val += (u_num / denom).sqrt() * ivanic_p(0, l, m, n, r1, prev);
            }
            if v_num > 0.0 {
                val +=
                    0.5 * (v_num / denom).sqrt() * (1.0 - 2.0 * d0) * ivanic_v(l, m, n, r1, prev);
            }
            if m != 0 && w_num > 0.0 {
                val += -0.5 * (w_num / denom).sqrt() * (1.0 - d0) * ivanic_w(l, m, n, r1, prev);
            }
            elements[row_idx * size + col_idx] = val;
        }
    }
    DegreeRotationBlock {
        degree,
        size,
        elements,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoaRotationMatrix {
    order: usize,
    normalization: NormalizationScheme,
    quaternion: UnitQuaternion,
    blocks: Vec<DegreeRotationBlock>,
}

impl HoaRotationMatrix {
    pub fn from_euler(
        order: usize,
        normalization: NormalizationScheme,
        euler: EulerAngles,
    ) -> Result<Self, HoaRotationError> {
        Self::from_quaternion(order, normalization, UnitQuaternion::from_euler(euler)?)
    }

    pub fn from_quaternion(
        order: usize,
        normalization: NormalizationScheme,
        quaternion: UnitQuaternion,
    ) -> Result<Self, HoaRotationError> {
        validate_order(order)?;
        let q = UnitQuaternion::from_raw(quaternion.w, quaternion.x, quaternion.y, quaternion.z)?;
        let m = q.to_cartesian_matrix().m;
        let mut blocks = Vec::with_capacity(order + 1);
        blocks.push(DegreeRotationBlock {
            degree: 0,
            size: 1,
            elements: vec![1.0],
        });
        blocks.push(DegreeRotationBlock {
            degree: 1,
            size: 3,
            elements: vec![
                m[1][1], m[1][2], m[1][0], m[2][1], m[2][2], m[2][0], m[0][1], m[0][2], m[0][0],
            ],
        });
        for degree in 2..=order {
            let next_block = build_ivanic_ruedenberg_block(degree, &blocks[1], &blocks[degree - 1]);
            blocks.push(next_block);
        }
        Ok(Self {
            order,
            normalization,
            quaternion: q,
            blocks,
        })
    }

    pub fn order(&self) -> usize {
        self.order
    }

    pub fn normalization(&self) -> NormalizationScheme {
        self.normalization
    }

    pub fn quaternion(&self) -> UnitQuaternion {
        self.quaternion
    }

    pub fn euler(&self) -> EulerAngles {
        self.quaternion.to_euler()
    }

    pub fn channel_count(&self) -> usize {
        (self.order + 1) * (self.order + 1)
    }

    pub fn block(&self, degree: usize) -> Result<&DegreeRotationBlock, HoaRotationError> {
        if degree > self.order {
            return Err(HoaRotationError::DegreeOutOfRange {
                degree,
                order: self.order,
            });
        }
        Ok(&self.blocks[degree])
    }

    pub fn to_dense_matrix(&self) -> Vec<Vec<f64>> {
        let total = self.channel_count();
        let mut dense = vec![vec![0.0; total]; total];
        for block in &self.blocks {
            let start = block.degree * block.degree;
            for r in 0..block.size {
                for c in 0..block.size {
                    dense[start + r][start + c] = block.elements[r * block.size + c];
                }
            }
        }
        dense
    }

    pub fn rotate_coefficients(&self, input_acn: &[f64]) -> Result<Vec<f64>, HoaRotationError> {
        let required = self.channel_count();
        if input_acn.len() != required {
            return Err(HoaRotationError::InvalidChannelCount {
                order: self.order,
                required,
                actual: input_acn.len(),
            });
        }
        validate_coefficients(input_acn)?;
        let mut output = vec![0.0; required];
        for block in &self.blocks {
            let start = block.degree * block.degree;
            let rotated = block.apply_slice(&input_acn[start..(start + block.size)])?;
            output[start..(start + block.size)].copy_from_slice(&rotated);
        }
        Ok(output)
    }

    pub fn rotate_and_convert(
        &self,
        input_acn: &[f64],
        input_norm: NormalizationScheme,
        output_norm: NormalizationScheme,
    ) -> Result<Vec<f64>, HoaRotationError> {
        let aligned = convert_normalization(input_acn, self.order, input_norm, self.normalization)?;
        let rotated = self.rotate_coefficients(&aligned)?;
        convert_normalization(&rotated, self.order, self.normalization, output_norm)
    }

    pub fn compose(&self, rhs: &Self) -> Result<Self, HoaRotationError> {
        if self.order != rhs.order {
            return Err(HoaRotationError::MatrixIncompatible(
                "两侧旋转矩阵的 Ambisonics 阶数不一致",
            ));
        }
        if self.normalization != rhs.normalization {
            return Err(HoaRotationError::MatrixIncompatible(
                "两侧旋转矩阵的归一化方案不一致",
            ));
        }
        let mut blocks = Vec::with_capacity(self.order + 1);
        for degree in 0..=self.order {
            blocks.push(self.blocks[degree].multiply(&rhs.blocks[degree])?);
        }
        Ok(Self {
            order: self.order,
            normalization: self.normalization,
            quaternion: self.quaternion.multiply(rhs.quaternion),
            blocks,
        })
    }

    pub fn inverse(&self) -> Self {
        Self {
            order: self.order,
            normalization: self.normalization,
            quaternion: self.quaternion.conjugate(),
            blocks: self
                .blocks
                .iter()
                .map(DegreeRotationBlock::transpose)
                .collect(),
        }
    }
}

fn associated_legendre_no_cs(l: usize, m: usize, x: f64) -> f64 {
    let mut p_mm = 1.0;
    if m > 0 {
        let somx2 = (1.0 - x * x).max(0.0).sqrt();
        for k in 0..m {
            p_mm *= (2 * k + 1) as f64 * somx2;
        }
    }
    if l == m {
        return p_mm;
    }
    let mut p_mmp1 = x * ((2 * m + 1) as f64) * p_mm;
    if l == m + 1 {
        return p_mmp1;
    }
    let mut p_ll = 0.0;
    for ll in (m + 2)..=l {
        let (ll_f, m_f) = (ll as f64, m as f64);
        p_ll = ((2.0 * ll_f - 1.0) * x * p_mmp1 - (ll_f + m_f - 1.0) * p_mm) / (ll_f - m_f);
        p_mm = p_mmp1;
        p_mmp1 = p_ll;
    }
    p_ll
}

pub fn encode_plane_wave(
    order: usize,
    normalization: NormalizationScheme,
    direction: [f64; 3],
) -> Result<Vec<f64>, HoaRotationError> {
    let required = channel_count_for_order(order)?;
    if !direction[0].is_finite() || !direction[1].is_finite() || !direction[2].is_finite() {
        return Err(HoaRotationError::InvalidVector(
            "声源方向向量包含非有限数值",
        ));
    }
    let norm_sq =
        direction[0] * direction[0] + direction[1] * direction[1] + direction[2] * direction[2];
    if !norm_sq.is_finite() || norm_sq <= NORM_EPSILON * NORM_EPSILON {
        return Err(HoaRotationError::InvalidVector("声源方向向量模长为零"));
    }
    let inv = 1.0 / norm_sq.sqrt();
    let (dx, dy, dz) = (
        direction[0] * inv,
        direction[1] * inv,
        (direction[2] * inv).clamp(-1.0, 1.0),
    );
    let azimuth = dy.atan2(dx);
    let mut coeffs = vec![0.0; required];
    for degree in 0..=order {
        let norm_scale = match normalization {
            NormalizationScheme::Sn3d => 1.0,
            NormalizationScheme::N3d => sn3d_to_n3d_gain(degree),
        };
        for m in -(degree as isize)..=(degree as isize) {
            let abs_m = m.unsigned_abs();
            let schmidt = if abs_m == 0 {
                1.0
            } else {
                let mut denom = 1.0;
                for k in (degree - abs_m + 1)..=(degree + abs_m) {
                    denom *= k as f64;
                }
                (2.0 / denom).sqrt()
            };
            let trig = if m > 0 {
                ((abs_m as f64) * azimuth).cos()
            } else if m < 0 {
                ((abs_m as f64) * azimuth).sin()
            } else {
                1.0
            };
            coeffs[acn_index(degree, m)?] =
                norm_scale * schmidt * associated_legendre_no_cs(degree, abs_m, dz) * trig;
        }
    }
    Ok(coeffs)
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrthogonalityAuditReport {
    pub order: usize,
    pub tolerance: f64,
    pub passed: bool,
    pub max_abs_error: f64,
    pub total_frobenius_error: f64,
    pub cartesian_determinant: f64,
    pub per_degree_max_error: BTreeMap<usize, f64>,
    pub failed_degrees: BTreeSet<usize>,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnergyAuditReport {
    pub order: usize,
    pub normalization: NormalizationScheme,
    pub tolerance: f64,
    pub passed: bool,
    pub input_l2_norm: f64,
    pub output_l2_norm: f64,
    pub rel_norm_error: f64,
    pub per_degree_energy_before: BTreeMap<usize, f64>,
    pub per_degree_energy_after: BTreeMap<usize, f64>,
    pub max_per_degree_energy_error: f64,
    pub failed_degrees: BTreeSet<usize>,
    pub diagnostic_zh: String,
}

pub fn audit_orthogonality(
    matrix: &HoaRotationMatrix,
    tolerance: f64,
) -> Result<OrthogonalityAuditReport, HoaRotationError> {
    validate_tolerance(tolerance)?;
    let mut per_degree_max_error = BTreeMap::new();
    let mut failed_degrees = BTreeSet::new();
    let (mut max_abs_error, mut frob_sum_sq) = (0.0f64, 0.0f64);

    for degree in 0..=matrix.order {
        let (deg_max, deg_frob) = matrix.block(degree)?.orthogonality_metrics();
        per_degree_max_error.insert(degree, deg_max);
        max_abs_error = max_abs_error.max(deg_max);
        frob_sum_sq += deg_frob * deg_frob;
        if deg_max > tolerance {
            failed_degrees.insert(degree);
        }
    }

    let cartesian_determinant = matrix.quaternion.to_cartesian_matrix().determinant();
    let total_frobenius_error = frob_sum_sq.sqrt();
    let passed = failed_degrees.is_empty() && (cartesian_determinant - 1.0).abs() <= tolerance;
    let diagnostic_zh = if passed {
        format!(
            "正交性校验通过：{} 阶矩阵满足 R^T R = I 且行列式 {:.6}（最大误差 {:.3e}，Frobenius {:.3e}）。",
            matrix.order, cartesian_determinant, max_abs_error, total_frobenius_error
        )
    } else {
        format!(
            "正交性校验未通过：{} 阶矩阵子块 {:?} 超出容差 {:.3e}（最大误差 {:.3e}）。",
            matrix.order, failed_degrees, tolerance, max_abs_error
        )
    };
    Ok(OrthogonalityAuditReport {
        order: matrix.order,
        tolerance,
        passed,
        max_abs_error,
        total_frobenius_error,
        cartesian_determinant,
        per_degree_max_error,
        failed_degrees,
        diagnostic_zh,
    })
}

pub fn audit_energy_conservation(
    matrix: &HoaRotationMatrix,
    input_acn: &[f64],
    tolerance: f64,
) -> Result<EnergyAuditReport, HoaRotationError> {
    validate_tolerance(tolerance)?;
    let output_acn = matrix.rotate_coefficients(input_acn)?;
    let mut per_degree_energy_before = BTreeMap::new();
    let mut per_degree_energy_after = BTreeMap::new();
    let mut failed_degrees = BTreeSet::new();
    let (mut total_before, mut total_after, mut max_deg_err) = (0.0, 0.0, 0.0f64);

    for degree in 0..=matrix.order {
        let start = degree * degree;
        let (mut eb, mut ea) = (0.0, 0.0);
        for offset in 0..(2 * degree + 1) {
            eb += input_acn[start + offset] * input_acn[start + offset];
            ea += output_acn[start + offset] * output_acn[start + offset];
        }
        total_before += eb;
        total_after += ea;
        per_degree_energy_before.insert(degree, eb);
        per_degree_energy_after.insert(degree, ea);
        let deg_err = (ea - eb).abs() / eb.max(1.0);
        max_deg_err = max_deg_err.max(deg_err);
        if deg_err > tolerance {
            failed_degrees.insert(degree);
        }
    }

    let (input_l2_norm, output_l2_norm) = (total_before.sqrt(), total_after.sqrt());
    let abs_err = (output_l2_norm - input_l2_norm).abs();
    let rel_norm_error = if input_l2_norm > 0.0 {
        abs_err / input_l2_norm
    } else {
        abs_err
    };
    let passed = rel_norm_error <= tolerance && failed_degrees.is_empty();
    let diagnostic_zh = if passed {
        format!(
            "能量守恒校验通过：{} 阶（{}）L2 范数 {:.6} -> {:.6}（相对误差 {:.3e}）。",
            matrix.order,
            matrix.normalization.label_zh(),
            input_l2_norm,
            output_l2_norm,
            rel_norm_error
        )
    } else {
        format!(
            "能量守恒校验未通过：{} 阶（{}）L2 相对误差 {:.3e}，异常子块 {:?}。",
            matrix.order,
            matrix.normalization.label_zh(),
            rel_norm_error,
            failed_degrees
        )
    };
    Ok(EnergyAuditReport {
        order: matrix.order,
        normalization: matrix.normalization,
        tolerance,
        passed,
        input_l2_norm,
        output_l2_norm,
        rel_norm_error,
        per_degree_energy_before,
        per_degree_energy_after,
        max_per_degree_energy_error: max_deg_err,
        failed_degrees,
        diagnostic_zh,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockInterpolationConfig {
    pub order: usize,
    pub normalization: NormalizationScheme,
    pub block_samples: usize,
    pub steps: usize,
    pub curve: InterpolationCurve,
    pub max_step_angle_rad: f64,
}

impl BlockInterpolationConfig {
    pub fn validate(&self) -> Result<(), HoaRotationError> {
        validate_order(self.order)?;
        if self.block_samples == 0 {
            return Err(HoaRotationError::InvalidInterpolationConfig(
                "音频块采样长度必须大于 0",
            ));
        }
        if self.steps == 0 {
            return Err(HoaRotationError::InvalidInterpolationConfig(
                "插值步数必须至少为 1",
            ));
        }
        validate_tolerance(self.max_step_angle_rad)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockRotationKeyframe {
    pub step_index: usize,
    pub sample_offset: usize,
    pub shaped_progress: f64,
    pub quaternion: UnitQuaternion,
    pub euler: EulerAngles,
    pub step_delta_rad: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockInterpolationPlan {
    pub config: BlockInterpolationConfig,
    pub total_angular_delta_rad: f64,
    pub peak_step_angle_rad: f64,
    pub zipper_noise_risk: bool,
    pub recommended_min_steps: usize,
    pub keyframes: Vec<BlockRotationKeyframe>,
    pub diagnostic_zh: String,
}

impl BlockInterpolationPlan {
    pub fn apply_to_frames(
        &self,
        frames_acn: &[Vec<f64>],
    ) -> Result<Vec<Vec<f64>>, HoaRotationError> {
        if frames_acn.len() != self.keyframes.len() {
            return Err(HoaRotationError::InvalidInterpolationConfig(
                "输入音频帧数与规划步数不一致",
            ));
        }
        let mut out = Vec::with_capacity(frames_acn.len());
        for (kf, frame) in self.keyframes.iter().zip(frames_acn.iter()) {
            let mat = HoaRotationMatrix::from_quaternion(
                self.config.order,
                self.config.normalization,
                kf.quaternion,
            )?;
            out.push(mat.rotate_coefficients(frame)?);
        }
        Ok(out)
    }
}

pub fn plan_block_rotation_interpolation(
    start_euler: EulerAngles,
    end_euler: EulerAngles,
    config: BlockInterpolationConfig,
) -> Result<BlockInterpolationPlan, HoaRotationError> {
    config.validate()?;
    let start_q = UnitQuaternion::from_euler(start_euler)?;
    let end_q = UnitQuaternion::from_euler(end_euler)?;
    let total_angular_delta_rad = start_q.angular_distance_rad(end_q);
    let mut keyframes = Vec::with_capacity(config.steps);
    let mut prev_q = start_q;
    let mut peak_step_angle_rad = 0.0f64;

    for step in 0..config.steps {
        let raw_t = if config.steps == 1 {
            1.0
        } else {
            (step as f64) / ((config.steps - 1) as f64)
        };
        let shaped_progress = config.curve.shape_progress(raw_t);
        let q = start_q.slerp(end_q, shaped_progress);
        let step_delta_rad = if step == 0 {
            0.0
        } else {
            prev_q.angular_distance_rad(q)
        };
        peak_step_angle_rad = peak_step_angle_rad.max(step_delta_rad);
        let sample_offset = if config.steps == 1 {
            0
        } else {
            (step * (config.block_samples - 1)) / (config.steps - 1)
        };
        keyframes.push(BlockRotationKeyframe {
            step_index: step,
            sample_offset,
            shaped_progress,
            quaternion: q,
            euler: q.to_euler(),
            step_delta_rad,
        });
        prev_q = q;
    }

    let slope = match config.curve {
        InterpolationCurve::LinearSlerp => 1.0,
        InterpolationCurve::SmoothstepSlerp => 1.5,
        InterpolationCurve::CosineSlerp => 0.5 * PI,
    };
    let recommended_min_steps =
        (((total_angular_delta_rad * slope) / config.max_step_angle_rad).ceil() as usize + 1)
            .max(1);
    let zipper_noise_risk = peak_step_angle_rad > config.max_step_angle_rad
        || (config.steps == 1 && total_angular_delta_rad > config.max_step_angle_rad);

    let diagnostic_zh = if zipper_noise_risk {
        format!(
            "块间旋转插值预警：{} 总旋转角 {:.2} 度，{} 步最大单步角增量 {:.2} 度超阈值 {:.2} 度；建议至少 {} 步。",
            config.curve.label_zh(),
            total_angular_delta_rad.to_degrees(),
            config.steps,
            peak_step_angle_rad.to_degrees(),
            config.max_step_angle_rad.to_degrees(),
            recommended_min_steps
        )
    } else {
        format!(
            "块间旋转插值规划正常：{} 共 {} 步覆盖 {} 采样点，最大单步角增量 {:.2} 度位于阈值以内。",
            config.curve.label_zh(),
            config.steps,
            config.block_samples,
            peak_step_angle_rad.to_degrees()
        )
    };

    Ok(BlockInterpolationPlan {
        config,
        total_angular_delta_rad,
        peak_step_angle_rad,
        zipper_noise_risk,
        recommended_min_steps,
        keyframes,
        diagnostic_zh,
    })
}

#[cfg(test)]
mod tests;
