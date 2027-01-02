use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_SUPPORTED_ORDER: u8 = 7;
const MAX_FUMA_ORDER: u8 = 3;
const DEFAULT_ORTHOGONALITY_TOL: f64 = 1.0e-9;
const DEFAULT_ENERGY_CEILING_DB: f64 = 6.0;
const GIMBAL_WARNING_THRESHOLD_DEG: f64 = 5.0;
const MIN_QUATERNION_NORM: f64 = 1.0e-12;
const DEG_TO_RAD: f64 = PI / 180.0;
const RAD_TO_DEG: f64 = 180.0 / PI;

#[derive(Debug, Clone, PartialEq)]
pub enum AmbisonicsSpecError {
    OrderOutOfRange(u8, u8),
    TruncationOrderExceedsInput(u8, u8),
    NonFiniteAngle(&'static str),
    NonFiniteScalar(&'static str),
    UnsupportedConventionForOrder(&'static str, u8, u8),
    ChannelCountMismatch(usize, usize),
    InconsistentBlockFrameLength(usize, usize, usize),
    EmptyAudioBlock,
    ZeroQuaternionNorm,
    NonOrthogonalRotationMatrix(f64, f64),
    InvalidDeterminant(f64),
    InvalidParameter(&'static str, f64),
    InvalidDirectionVector,
    OrderGainCountMismatch(usize, usize),
}

impl fmt::Display for AmbisonicsSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OrderOutOfRange(order, max_order) => {
                write!(
                    f,
                    "球谐阶次超出允许范围：当前为 {} 阶，最高支持 {} 阶",
                    order, max_order
                )
            }
            Self::TruncationOrderExceedsInput(in_ord, out_ord) => {
                write!(
                    f,
                    "裁剪目标阶次 {} 不能高于输入声场阶次 {}",
                    out_ord, in_ord
                )
            }
            Self::NonFiniteAngle(axis) => {
                write!(f, "旋转角度轴「{}」包含非法非有限数值", axis)
            }
            Self::NonFiniteScalar(field) => {
                write!(f, "参数字段「{}」包含非法非有限数值", field)
            }
            Self::UnsupportedConventionForOrder(kind, order, max_order) => {
                write!(
                    f,
                    "规范「{}」最高支持 {} 阶，无法用于 {} 阶声场",
                    kind, max_order, order
                )
            }
            Self::ChannelCountMismatch(req, act) => {
                write!(
                    f,
                    "球谐通道数不匹配：规范要求 {} 通道，实际传入 {} 通道",
                    req, act
                )
            }
            Self::InconsistentBlockFrameLength(ch, first, act) => {
                write!(
                    f,
                    "音频块第 {} 通道帧长不一致：首通道 {} 帧，当前 {} 帧",
                    ch, first, act
                )
            }
            Self::EmptyAudioBlock => write!(f, "音频块不能为空，至少需要包含一帧采样"),
            Self::ZeroQuaternionNorm => write!(f, "四元数模长接近零，无法执行单位归一化"),
            Self::NonOrthogonalRotationMatrix(res, tol) => {
                write!(
                    f,
                    "旋转矩阵不满足正交约束：最大残差 {:.3e}，阈值 {:.3e}",
                    res, tol
                )
            }
            Self::InvalidDeterminant(det) => {
                write!(f, "旋转矩阵行列式必须接近正一，当前值为 {:.6}", det)
            }
            Self::InvalidParameter(name, val) => {
                write!(f, "规范参数「{}」取值非法，当前值为 {}", name, val)
            }
            Self::InvalidDirectionVector => write!(f, "三维方向向量包含非有限数值或模长为零"),
            Self::OrderGainCountMismatch(req, act) => {
                write!(
                    f,
                    "自定义阶次权重数量不匹配：需要 {} 项，实际传入 {} 项",
                    req, act
                )
            }
        }
    }
}

impl std::error::Error for AmbisonicsSpecError {}

pub fn max_supported_order() -> u8 {
    MAX_SUPPORTED_ORDER
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AmbisonicsOrder(u8);

impl AmbisonicsOrder {
    pub fn new(order: u8) -> Result<Self, AmbisonicsSpecError> {
        if order > MAX_SUPPORTED_ORDER {
            return Err(AmbisonicsSpecError::OrderOutOfRange(
                order,
                MAX_SUPPORTED_ORDER,
            ));
        }
        Ok(Self(order))
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn channel_count(self) -> usize {
        let n = usize::from(self.0) + 1;
        n * n
    }

    pub fn degree_channel_count(degree: u8) -> usize {
        2 * usize::from(degree) + 1
    }

    pub fn degree_start_channel(degree: u8) -> usize {
        let l = usize::from(degree);
        l * l
    }

    pub fn acn_index(degree: u8, signed_m: i16) -> Option<usize> {
        let l = i16::from(degree);
        if signed_m < -l || signed_m > l {
            return None;
        }
        let idx = i32::from(l) * i32::from(l) + i32::from(l) + i32::from(signed_m);
        usize::try_from(idx).ok()
    }

    pub fn acn_to_degree_order(acn: usize) -> (u8, i16) {
        let mut l: usize = 0;
        while (l + 1) * (l + 1) <= acn {
            l += 1;
        }
        let m = (acn as i32) - ((l * l + l) as i32);
        (l as u8, m as i16)
    }

    pub fn block_diagonal_element_count(self) -> usize {
        (0..=self.0)
            .map(|l| {
                let d = Self::degree_channel_count(l);
                d * d
            })
            .sum()
    }

    pub fn dense_matrix_element_count(self) -> usize {
        let ch = self.channel_count();
        ch * ch
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelOrdering {
    Acn,
    FuMa,
    Sid,
}

impl ChannelOrdering {
    pub fn validate_for_order(self, order: AmbisonicsOrder) -> Result<(), AmbisonicsSpecError> {
        if self == Self::FuMa && order.value() > MAX_FUMA_ORDER {
            return Err(AmbisonicsSpecError::UnsupportedConventionForOrder(
                "传统通道排列",
                order.value(),
                MAX_FUMA_ORDER,
            ));
        }
        Ok(())
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Acn => "标准通道序号排列",
            Self::FuMa => "传统三阶兼容排列",
            Self::Sid => "单索引交错排列",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NormalizationScheme {
    Sn3d,
    N3d,
    MaxN,
}

impl NormalizationScheme {
    pub fn validate_for_order(self, order: AmbisonicsOrder) -> Result<(), AmbisonicsSpecError> {
        if self == Self::MaxN && order.value() > MAX_FUMA_ORDER {
            return Err(AmbisonicsSpecError::UnsupportedConventionForOrder(
                "传统峰值归一化",
                order.value(),
                MAX_FUMA_ORDER,
            ));
        }
        Ok(())
    }

    pub fn scale_from_sn3d(self, degree: u8, signed_m: i16) -> Result<f64, AmbisonicsSpecError> {
        match self {
            Self::Sn3d => Ok(1.0),
            Self::N3d => Ok((2.0 * f64::from(degree) + 1.0).sqrt()),
            Self::MaxN => {
                if degree > MAX_FUMA_ORDER {
                    return Err(AmbisonicsSpecError::UnsupportedConventionForOrder(
                        "传统峰值归一化",
                        degree,
                        MAX_FUMA_ORDER,
                    ));
                }
                let factor = match (degree, signed_m.unsigned_abs()) {
                    (0, 0) => 1.0 / 2.0_f64.sqrt(),
                    (2, 1) | (2, 2) => 2.0 / 3.0_f64.sqrt(),
                    (3, 1) => (45.0_f64 / 32.0_f64).sqrt(),
                    (3, 2) => 3.0 / 5.0_f64.sqrt(),
                    (3, 3) => (8.0_f64 / 5.0_f64).sqrt(),
                    _ => 1.0,
                };
                Ok(factor)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EulerSequence {
    ZyxYawPitchRoll,
    ZxyYawRollPitch,
    YxzPitchYawRoll,
    XyzRollPitchYaw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RotationDirection {
    ActiveSceneRotation,
    PassiveHeadTracking,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OrderTruncationPolicy {
    HardCut,
    MaxReTapering,
    InPhaseTapering,
    EnergyPreservingRenorm { max_boost_db: f64 },
    CustomOrderWeights { weights: Vec<f64> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesDeg {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
}

impl EulerAnglesDeg {
    pub fn new(yaw_deg: f64, pitch_deg: f64, roll_deg: f64) -> Result<Self, AmbisonicsSpecError> {
        if !yaw_deg.is_finite() {
            return Err(AmbisonicsSpecError::NonFiniteAngle("偏航"));
        }
        if !pitch_deg.is_finite() {
            return Err(AmbisonicsSpecError::NonFiniteAngle("俯仰"));
        }
        if !roll_deg.is_finite() {
            return Err(AmbisonicsSpecError::NonFiniteAngle("滚转"));
        }
        Ok(Self {
            yaw_deg,
            pitch_deg,
            roll_deg,
        })
    }

    pub fn identity() -> Self {
        Self {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
        }
    }

    pub fn normalized_wrapped(self) -> Self {
        Self {
            yaw_deg: wrap_angle_deg(self.yaw_deg),
            pitch_deg: wrap_angle_deg(self.pitch_deg),
            roll_deg: wrap_angle_deg(self.roll_deg),
        }
    }

    pub fn gimbal_lock_margin_deg(self, sequence: EulerSequence) -> f64 {
        let middle = match sequence {
            EulerSequence::ZyxYawPitchRoll | EulerSequence::XyzRollPitchYaw => self.pitch_deg,
            EulerSequence::ZxyYawRollPitch => self.roll_deg,
            EulerSequence::YxzPitchYawRoll => self.yaw_deg,
        };
        (90.0 - wrap_angle_deg(middle).abs()).abs()
    }

    pub fn is_near_gimbal_lock(self, sequence: EulerSequence) -> bool {
        self.gimbal_lock_margin_deg(sequence) < GIMBAL_WARNING_THRESHOLD_DEG
    }
}

fn wrap_angle_deg(angle_deg: f64) -> f64 {
    let mut wrapped = (angle_deg + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped <= -180.0 {
        wrapped += 360.0;
    }
    wrapped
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

    pub fn from_components_normalized(
        w: f64,
        x: f64,
        y: f64,
        z: f64,
    ) -> Result<Self, AmbisonicsSpecError> {
        if !w.is_finite() || !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err(AmbisonicsSpecError::NonFiniteScalar("四元数分量"));
        }
        let norm = (w * w + x * x + y * y + z * z).sqrt();
        if norm < MIN_QUATERNION_NORM {
            return Err(AmbisonicsSpecError::ZeroQuaternionNorm);
        }
        Ok(Self {
            w: w / norm,
            x: x / norm,
            y: y / norm,
            z: z / norm,
        })
    }

    pub fn from_axis_angle_deg(
        axis: [f64; 3],
        angle_deg: f64,
    ) -> Result<Self, AmbisonicsSpecError> {
        if !angle_deg.is_finite() {
            return Err(AmbisonicsSpecError::NonFiniteAngle("轴角旋转"));
        }
        if !axis[0].is_finite() || !axis[1].is_finite() || !axis[2].is_finite() {
            return Err(AmbisonicsSpecError::InvalidDirectionVector);
        }
        let len = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        if len < MIN_QUATERNION_NORM {
            return Err(AmbisonicsSpecError::InvalidDirectionVector);
        }
        let half = 0.5 * angle_deg * DEG_TO_RAD;
        let s = half.sin() / len;
        Ok(Self {
            w: half.cos(),
            x: axis[0] * s,
            y: axis[1] * s,
            z: axis[2] * s,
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

    pub fn dot(self, rhs: Self) -> f64 {
        self.w * rhs.w + self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    pub fn angular_distance_deg(self, rhs: Self) -> f64 {
        2.0 * self.dot(rhs).abs().clamp(0.0, 1.0).acos() * RAD_TO_DEG
    }

    pub fn slerp(self, rhs: Self, alpha: f64) -> Result<Self, AmbisonicsSpecError> {
        if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
            return Err(AmbisonicsSpecError::InvalidParameter("球面插值系数", alpha));
        }
        let (mut dot, target) = {
            let d = self.dot(rhs);
            if d < 0.0 {
                (
                    -d,
                    Self {
                        w: -rhs.w,
                        x: -rhs.x,
                        y: -rhs.y,
                        z: -rhs.z,
                    },
                )
            } else {
                (d, rhs)
            }
        };
        dot = dot.clamp(-1.0, 1.0);
        if dot > 0.999_995 {
            return Self::from_components_normalized(
                self.w + alpha * (target.w - self.w),
                self.x + alpha * (target.x - self.x),
                self.y + alpha * (target.y - self.y),
                self.z + alpha * (target.z - self.z),
            );
        }
        let theta_0 = dot.acos();
        let theta = theta_0 * alpha;
        let sin_t0 = theta_0.sin();
        let s0 = (theta_0 - theta).sin() / sin_t0;
        let s1 = theta.sin() / sin_t0;
        Self::from_components_normalized(
            s0 * self.w + s1 * target.w,
            s0 * self.x + s1 * target.x,
            s0 * self.y + s1 * target.y,
            s0 * self.z + s1 * target.z,
        )
    }

    pub fn to_rotation_matrix(self) -> RotationMatrix3x3 {
        let (xx, yy, zz) = (self.x * self.x, self.y * self.y, self.z * self.z);
        let (xy, xz, yz) = (self.x * self.y, self.x * self.z, self.y * self.z);
        let (wx, wy, wz) = (self.w * self.x, self.w * self.y, self.w * self.z);
        RotationMatrix3x3 {
            rows: [
                [1.0 - 2.0 * (yy + zz), 2.0 * (xy - wz), 2.0 * (xz + wy)],
                [2.0 * (xy + wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz - wx)],
                [2.0 * (xz - wy), 2.0 * (yz + wx), 1.0 - 2.0 * (xx + yy)],
            ],
        }
    }

    pub fn from_euler(
        angles: EulerAnglesDeg,
        sequence: EulerSequence,
        direction: RotationDirection,
    ) -> Result<Self, AmbisonicsSpecError> {
        let valid = EulerAnglesDeg::new(angles.yaw_deg, angles.pitch_deg, angles.roll_deg)?;
        let q_x = Self::from_axis_angle_deg([1.0, 0.0, 0.0], valid.roll_deg)?;
        let q_y = Self::from_axis_angle_deg([0.0, 1.0, 0.0], valid.pitch_deg)?;
        let q_z = Self::from_axis_angle_deg([0.0, 0.0, 1.0], valid.yaw_deg)?;
        let active = match sequence {
            EulerSequence::ZyxYawPitchRoll => q_z.multiply(q_y).multiply(q_x),
            EulerSequence::ZxyYawRollPitch => q_z.multiply(q_x).multiply(q_y),
            EulerSequence::YxzPitchYawRoll => q_y.multiply(q_x).multiply(q_z),
            EulerSequence::XyzRollPitchYaw => q_x.multiply(q_y).multiply(q_z),
        };
        let norm = Self::from_components_normalized(active.w, active.x, active.y, active.z)?;
        Ok(match direction {
            RotationDirection::ActiveSceneRotation => norm,
            RotationDirection::PassiveHeadTracking => norm.conjugate(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotationMatrix3x3 {
    pub rows: [[f64; 3]; 3],
}

impl RotationMatrix3x3 {
    pub fn identity() -> Self {
        Self {
            rows: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        }
    }

    pub fn from_euler(
        angles: EulerAnglesDeg,
        sequence: EulerSequence,
        direction: RotationDirection,
    ) -> Result<Self, AmbisonicsSpecError> {
        Ok(Quaternion::from_euler(angles, sequence, direction)?.to_rotation_matrix())
    }

    pub fn from_rows_checked(
        rows: [[f64; 3]; 3],
        tolerance: f64,
    ) -> Result<Self, AmbisonicsSpecError> {
        if !tolerance.is_finite() || tolerance <= 0.0 {
            return Err(AmbisonicsSpecError::InvalidParameter(
                "正交校验容差",
                tolerance,
            ));
        }
        for row in &rows {
            for &val in row {
                if !val.is_finite() {
                    return Err(AmbisonicsSpecError::NonFiniteScalar("三维旋转矩阵元素"));
                }
            }
        }
        let mat = Self { rows };
        let residual = mat.orthogonality_residual();
        if residual > tolerance {
            return Err(AmbisonicsSpecError::NonOrthogonalRotationMatrix(
                residual, tolerance,
            ));
        }
        let det = mat.determinant();
        if (det - 1.0).abs() > tolerance {
            return Err(AmbisonicsSpecError::InvalidDeterminant(det));
        }
        Ok(mat)
    }

    pub fn transpose(self) -> Self {
        Self {
            rows: [
                [self.rows[0][0], self.rows[1][0], self.rows[2][0]],
                [self.rows[0][1], self.rows[1][1], self.rows[2][1]],
                [self.rows[0][2], self.rows[1][2], self.rows[2][2]],
            ],
        }
    }

    pub fn multiply(self, rhs: Self) -> Self {
        let mut out = [[0.0; 3]; 3];
        for (i, out_row) in out.iter_mut().enumerate() {
            for (j, cell) in out_row.iter_mut().enumerate() {
                *cell = self.rows[i][0] * rhs.rows[0][j]
                    + self.rows[i][1] * rhs.rows[1][j]
                    + self.rows[i][2] * rhs.rows[2][j];
            }
        }
        Self { rows: out }
    }

    pub fn apply_vec3(self, vec: [f64; 3]) -> [f64; 3] {
        [
            self.rows[0][0] * vec[0] + self.rows[0][1] * vec[1] + self.rows[0][2] * vec[2],
            self.rows[1][0] * vec[0] + self.rows[1][1] * vec[1] + self.rows[1][2] * vec[2],
            self.rows[2][0] * vec[0] + self.rows[2][1] * vec[1] + self.rows[2][2] * vec[2],
        ]
    }

    pub fn determinant(self) -> f64 {
        let r = self.rows;
        r[0][0] * (r[1][1] * r[2][2] - r[1][2] * r[2][1])
            - r[0][1] * (r[1][0] * r[2][2] - r[1][2] * r[2][0])
            + r[0][2] * (r[1][0] * r[2][1] - r[1][1] * r[2][0])
    }

    pub fn orthogonality_residual(self) -> f64 {
        let prod = self.transpose().multiply(self);
        let mut max_err = 0.0_f64;
        for i in 0..3 {
            for j in 0..3 {
                let target = if i == j { 1.0 } else { 0.0 };
                max_err = max_err.max((prod.rows[i][j] - target).abs());
            }
        }
        max_err
    }

    pub fn to_zyx_euler_deg(self) -> EulerAnglesDeg {
        let pitch_rad = (-self.rows[2][0]).clamp(-1.0, 1.0).asin();
        let (yaw_rad, roll_rad) = if pitch_rad.cos().abs() > 1.0e-7 {
            (
                self.rows[1][0].atan2(self.rows[0][0]),
                self.rows[2][1].atan2(self.rows[2][2]),
            )
        } else {
            ((-self.rows[0][1]).atan2(self.rows[1][1]), 0.0)
        };
        EulerAnglesDeg {
            yaw_deg: wrap_angle_deg(yaw_rad * RAD_TO_DEG),
            pitch_deg: wrap_angle_deg(pitch_rad * RAD_TO_DEG),
            roll_deg: wrap_angle_deg(roll_rad * RAD_TO_DEG),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DegreeRotationBlock {
    pub degree: u8,
    pub dim: usize,
    pub entries: Vec<f64>,
}

impl DegreeRotationBlock {
    pub fn get(&self, m_row: i16, m_col: i16) -> f64 {
        let l = i16::from(self.degree);
        self.entries[((m_row + l) as usize) * self.dim + ((m_col + l) as usize)]
    }

    fn set(&mut self, m_row: i16, m_col: i16, val: f64) {
        let l = i16::from(self.degree);
        self.entries[((m_row + l) as usize) * self.dim + ((m_col + l) as usize)] = val;
    }

    pub fn orthogonality_residual(&self) -> f64 {
        let mut max_err = 0.0_f64;
        for i in 0..self.dim {
            for j in 0..self.dim {
                let mut dot = 0.0;
                for k in 0..self.dim {
                    dot += self.entries[k * self.dim + i] * self.entries[k * self.dim + j];
                }
                let target = if i == j { 1.0 } else { 0.0 };
                max_err = max_err.max((dot - target).abs());
            }
        }
        max_err
    }

    pub fn multiply(&self, rhs: &Self) -> Option<Self> {
        if self.degree != rhs.degree || self.dim != rhs.dim {
            return None;
        }
        let dim = self.dim;
        let mut entries = vec![0.0; dim * dim];
        for i in 0..dim {
            for j in 0..dim {
                let mut sum = 0.0;
                for k in 0..dim {
                    sum += self.entries[i * dim + k] * rhs.entries[k * dim + j];
                }
                entries[i * dim + j] = sum;
            }
        }
        Some(Self {
            degree: self.degree,
            dim,
            entries,
        })
    }

    pub fn transpose(&self) -> Self {
        let dim = self.dim;
        let mut entries = vec![0.0; dim * dim];
        for i in 0..dim {
            for j in 0..dim {
                entries[j * dim + i] = self.entries[i * dim + j];
            }
        }
        Self {
            degree: self.degree,
            dim,
            entries,
        }
    }

    pub fn apply_slice(&self, input: &[f64], output: &mut [f64]) {
        let dim = self.dim;
        for (i, out_val) in output.iter_mut().enumerate().take(dim) {
            let row_offset = i * dim;
            let mut sum = 0.0;
            for (j, &in_val) in input.iter().enumerate().take(dim) {
                sum += self.entries[row_offset + j] * in_val;
            }
            *out_val = sum;
        }
    }
}

fn eval_p(
    r1: &DegreeRotationBlock,
    r_prev: &DegreeRotationBlock,
    i: i16,
    a: i16,
    b: i16,
    degree: i16,
) -> f64 {
    let prev_l = degree - 1;
    if b == degree {
        r1.get(i, 1) * r_prev.get(a, prev_l) - r1.get(i, -1) * r_prev.get(a, -prev_l)
    } else if b == -degree {
        r1.get(i, 1) * r_prev.get(a, -prev_l) + r1.get(i, -1) * r_prev.get(a, prev_l)
    } else {
        r1.get(i, 0) * r_prev.get(a, b)
    }
}

fn eval_v(
    r1: &DegreeRotationBlock,
    r_prev: &DegreeRotationBlock,
    m_prime: i16,
    m: i16,
    degree: i16,
) -> f64 {
    if m_prime == 0 {
        eval_p(r1, r_prev, 1, 1, m, degree) + eval_p(r1, r_prev, -1, -1, m, degree)
    } else if m_prime > 0 {
        let d1: f64 = if m_prime == 1 { 1.0 } else { 0.0 };
        let first = eval_p(r1, r_prev, 1, m_prime - 1, m, degree) * (1.0 + d1).sqrt();
        let second = if m_prime == 1 {
            0.0
        } else {
            eval_p(r1, r_prev, -1, -(m_prime - 1), m, degree)
        };
        first - second
    } else {
        let dm1: f64 = if m_prime == -1 { 1.0 } else { 0.0 };
        let first = if m_prime == -1 {
            0.0
        } else {
            eval_p(r1, r_prev, 1, m_prime + 1, m, degree)
        };
        let second = eval_p(r1, r_prev, -1, -(m_prime + 1), m, degree) * (1.0 + dm1).sqrt();
        first + second
    }
}

fn eval_w(
    r1: &DegreeRotationBlock,
    r_prev: &DegreeRotationBlock,
    m_prime: i16,
    m: i16,
    degree: i16,
) -> f64 {
    if m_prime == 0 {
        0.0
    } else if m_prime > 0 {
        eval_p(r1, r_prev, 1, m_prime + 1, m, degree)
            + eval_p(r1, r_prev, -1, -(m_prime + 1), m, degree)
    } else {
        eval_p(r1, r_prev, 1, m_prime - 1, m, degree)
            - eval_p(r1, r_prev, -1, -(m_prime - 1), m, degree)
    }
}

fn build_next_degree_block(
    degree: u8,
    r1: &DegreeRotationBlock,
    r_prev: &DegreeRotationBlock,
) -> DegreeRotationBlock {
    let l = i16::from(degree);
    let dim = AmbisonicsOrder::degree_channel_count(degree);
    let mut block = DegreeRotationBlock {
        degree,
        dim,
        entries: vec![0.0; dim * dim],
    };
    let l_f = f64::from(l);
    for m_prime in -l..=l {
        let abs_mp = f64::from(m_prime.abs());
        let d_mp_0 = if m_prime == 0 { 1.0 } else { 0.0 };
        for m in -l..=l {
            let denom = if m.abs() == l {
                2.0 * l_f * (2.0 * l_f - 1.0)
            } else {
                let m_f = f64::from(m);
                (l_f + m_f) * (l_f - m_f)
            };
            let mp_f = f64::from(m_prime);
            let u_num = (l_f + mp_f) * (l_f - mp_f);
            let u_coeff = if u_num > 0.0 {
                (u_num / denom).sqrt()
            } else {
                0.0
            };
            let v_num = (1.0 + d_mp_0) * (l_f + abs_mp - 1.0) * (l_f + abs_mp);
            let v_coeff = if v_num > 0.0 {
                0.5 * (v_num / denom).sqrt() * (1.0 - 2.0 * d_mp_0)
            } else {
                0.0
            };
            let w_num = (l_f - abs_mp - 1.0) * (l_f - abs_mp);
            let w_coeff = if w_num > 0.0 && m_prime != 0 {
                -0.5 * (w_num / denom).sqrt()
            } else {
                0.0
            };
            let mut val = 0.0;
            if u_coeff != 0.0 {
                val += u_coeff * eval_p(r1, r_prev, 0, m_prime, m, l);
            }
            if v_coeff != 0.0 {
                val += v_coeff * eval_v(r1, r_prev, m_prime, m, l);
            }
            if w_coeff != 0.0 {
                val += w_coeff * eval_w(r1, r_prev, m_prime, m, l);
            }
            block.set(m_prime, m, val);
        }
    }
    block
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockDiagonalRotation {
    pub order: AmbisonicsOrder,
    pub spatial_matrix: RotationMatrix3x3,
    pub blocks: Vec<DegreeRotationBlock>,
}

impl BlockDiagonalRotation {
    pub fn from_rotation_matrix(
        order: AmbisonicsOrder,
        spatial_matrix: RotationMatrix3x3,
    ) -> Result<Self, AmbisonicsSpecError> {
        let checked =
            RotationMatrix3x3::from_rows_checked(spatial_matrix.rows, DEFAULT_ORTHOGONALITY_TOL)?;
        let mut blocks = Vec::with_capacity(usize::from(order.value()) + 1);
        blocks.push(DegreeRotationBlock {
            degree: 0,
            dim: 1,
            entries: vec![1.0],
        });
        if order.value() >= 1 {
            let r = checked.rows;
            blocks.push(DegreeRotationBlock {
                degree: 1,
                dim: 3,
                entries: vec![
                    r[1][1], r[1][2], r[1][0], r[2][1], r[2][2], r[2][0], r[0][1], r[0][2], r[0][0],
                ],
            });
            for degree in 2..=order.value() {
                let next =
                    build_next_degree_block(degree, &blocks[1], &blocks[usize::from(degree - 1)]);
                blocks.push(next);
            }
        }
        Ok(Self {
            order,
            spatial_matrix: checked,
            blocks,
        })
    }

    pub fn from_euler(
        order: AmbisonicsOrder,
        angles: EulerAnglesDeg,
        sequence: EulerSequence,
        direction: RotationDirection,
    ) -> Result<Self, AmbisonicsSpecError> {
        let mat = RotationMatrix3x3::from_euler(angles, sequence, direction)?;
        Self::from_rotation_matrix(order, mat)
    }

    pub fn from_quaternion(
        order: AmbisonicsOrder,
        quaternion: Quaternion,
    ) -> Result<Self, AmbisonicsSpecError> {
        let norm_q = Quaternion::from_components_normalized(
            quaternion.w,
            quaternion.x,
            quaternion.y,
            quaternion.z,
        )?;
        Self::from_rotation_matrix(order, norm_q.to_rotation_matrix())
    }

    pub fn max_orthogonality_residual(&self) -> f64 {
        self.blocks
            .iter()
            .map(DegreeRotationBlock::orthogonality_residual)
            .fold(0.0_f64, f64::max)
    }

    pub fn apply_acn_frame(&self, input: &[f64]) -> Result<Vec<f64>, AmbisonicsSpecError> {
        let ch = self.order.channel_count();
        if input.len() != ch {
            return Err(AmbisonicsSpecError::ChannelCountMismatch(ch, input.len()));
        }
        for &s in input {
            if !s.is_finite() {
                return Err(AmbisonicsSpecError::NonFiniteScalar("输入球谐帧采样"));
            }
        }
        let mut output = vec![0.0; ch];
        for block in &self.blocks {
            let start = AmbisonicsOrder::degree_start_channel(block.degree);
            block.apply_slice(
                &input[start..start + block.dim],
                &mut output[start..start + block.dim],
            );
        }
        Ok(output)
    }

    pub fn compose(&self, rhs: &Self) -> Result<Self, AmbisonicsSpecError> {
        if self.order != rhs.order {
            return Err(AmbisonicsSpecError::ChannelCountMismatch(
                self.order.channel_count(),
                rhs.order.channel_count(),
            ));
        }
        let mut blocks = Vec::with_capacity(self.blocks.len());
        for (lhs_b, rhs_b) in self.blocks.iter().zip(rhs.blocks.iter()) {
            if let Some(prod) = lhs_b.multiply(rhs_b) {
                blocks.push(prod);
            }
        }
        Ok(Self {
            order: self.order,
            spatial_matrix: self.spatial_matrix.multiply(rhs.spatial_matrix),
            blocks,
        })
    }

    pub fn inverse(&self) -> Self {
        Self {
            order: self.order,
            spatial_matrix: self.spatial_matrix.transpose(),
            blocks: self
                .blocks
                .iter()
                .map(DegreeRotationBlock::transpose)
                .collect(),
        }
    }
}

fn factorial_f64(n: u32) -> f64 {
    let mut acc = 1.0;
    for k in 2..=n {
        acc *= f64::from(k);
    }
    acc
}

fn associated_legendre_positive(l: u8, m: u8, x: f64) -> f64 {
    let mut pmm = 1.0;
    if m > 0 {
        let somx2 = ((1.0 - x) * (1.0 + x)).max(0.0).sqrt();
        let mut fact = 1.0;
        for _ in 1..=m {
            pmm *= fact * somx2;
            fact += 2.0;
        }
    }
    if l == m {
        return pmm;
    }
    let pmmp1 = x * (2.0 * f64::from(m) + 1.0) * pmm;
    if l == m + 1 {
        return pmmp1;
    }
    let (mut p_prev2, mut p_prev1, mut p_cur) = (pmm, pmmp1, 0.0);
    for ll in (m + 2)..=l {
        let (ll_f, m_f) = (f64::from(ll), f64::from(m));
        p_cur = (x * (2.0 * ll_f - 1.0) * p_prev1 - (ll_f + m_f - 1.0) * p_prev2) / (ll_f - m_f);
        p_prev2 = p_prev1;
        p_prev1 = p_cur;
    }
    p_cur
}

pub fn evaluate_real_spherical_harmonics_sn3d(
    order: AmbisonicsOrder,
    direction: [f64; 3],
) -> Result<Vec<f64>, AmbisonicsSpecError> {
    if !direction[0].is_finite() || !direction[1].is_finite() || !direction[2].is_finite() {
        return Err(AmbisonicsSpecError::InvalidDirectionVector);
    }
    let norm =
        (direction[0] * direction[0] + direction[1] * direction[1] + direction[2] * direction[2])
            .sqrt();
    if norm < MIN_QUATERNION_NORM {
        return Err(AmbisonicsSpecError::InvalidDirectionVector);
    }
    let (ux, uy, uz) = (
        direction[0] / norm,
        direction[1] / norm,
        (direction[2] / norm).clamp(-1.0, 1.0),
    );
    let phi = uy.atan2(ux);
    let mut out = vec![0.0; order.channel_count()];
    for l in 0..=order.value() {
        let l_i16 = i16::from(l);
        for m in -l_i16..=l_i16 {
            let abs_m = m.unsigned_abs() as u8;
            let p_lm = associated_legendre_positive(l, abs_m, uz);
            let sn3d_norm = if abs_m == 0 {
                1.0
            } else {
                let ratio =
                    factorial_f64(u32::from(l - abs_m)) / factorial_f64(u32::from(l + abs_m));
                (2.0 * ratio).sqrt()
            };
            let trig = if m == 0 {
                1.0
            } else if m > 0 {
                (f64::from(abs_m) * phi).cos()
            } else {
                (f64::from(abs_m) * phi).sin()
            };
            if let Some(acn) = AmbisonicsOrder::acn_index(l, m) {
                out[acn] = sn3d_norm * p_lm * trig;
            }
        }
    }
    Ok(out)
}

pub fn compute_max_re_weights(order: AmbisonicsOrder) -> Vec<f64> {
    let n = order.value();
    if n == 0 {
        return vec![1.0];
    }
    let cos_arg = (137.9_f64 * DEG_TO_RAD / (f64::from(n) + 1.51)).cos();
    (0..=n)
        .map(|l| associated_legendre_positive(l, 0, cos_arg).max(0.0))
        .collect()
}

pub fn compute_in_phase_weights(order: AmbisonicsOrder) -> Vec<f64> {
    let n = u32::from(order.value());
    let n_fact = factorial_f64(n);
    let num = n_fact * n_fact;
    let mut weights: Vec<f64> = (0..=n)
        .map(|l| {
            let denom = factorial_f64(n + l + 1) * factorial_f64(n - l);
            if denom > 0.0 {
                num / denom * f64::from(n + 1)
            } else {
                0.0
            }
        })
        .collect();
    if let Some(&w0) = weights.first()
        && w0 > 0.0
    {
        for w in &mut weights {
            *w /= w0;
        }
    }
    weights
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelLayoutMap {
    pub order: AmbisonicsOrder,
    pub ordering: ChannelOrdering,
    pub normalization: NormalizationScheme,
    pub external_to_acn: Vec<usize>,
    pub acn_to_external: Vec<usize>,
    pub sn3d_to_target_gain: Vec<f64>,
    pub target_to_sn3d_gain: Vec<f64>,
}

impl ChannelLayoutMap {
    pub fn build(
        order: AmbisonicsOrder,
        ordering: ChannelOrdering,
        normalization: NormalizationScheme,
    ) -> Result<Self, AmbisonicsSpecError> {
        ordering.validate_for_order(order)?;
        normalization.validate_for_order(order)?;
        let ch = order.channel_count();
        let external_to_acn = match ordering {
            ChannelOrdering::Acn => (0..ch).collect(),
            ChannelOrdering::Sid => build_sid_to_acn(order),
            ChannelOrdering::FuMa => build_fuma_to_acn(order),
        };
        let mut acn_to_external = vec![0usize; ch];
        for (ext_idx, &acn_idx) in external_to_acn.iter().enumerate() {
            acn_to_external[acn_idx] = ext_idx;
        }
        let mut sn3d_to_target_gain = vec![1.0; ch];
        let mut target_to_sn3d_gain = vec![1.0; ch];
        for acn in 0..ch {
            let (deg, m) = AmbisonicsOrder::acn_to_degree_order(acn);
            let scale = normalization.scale_from_sn3d(deg, m)?;
            sn3d_to_target_gain[acn] = scale;
            target_to_sn3d_gain[acn] = 1.0 / scale;
        }
        Ok(Self {
            order,
            ordering,
            normalization,
            external_to_acn,
            acn_to_external,
            sn3d_to_target_gain,
            target_to_sn3d_gain,
        })
    }

    pub fn to_acn_sn3d(&self, external_frame: &[f64]) -> Result<Vec<f64>, AmbisonicsSpecError> {
        let ch = self.order.channel_count();
        if external_frame.len() != ch {
            return Err(AmbisonicsSpecError::ChannelCountMismatch(
                ch,
                external_frame.len(),
            ));
        }
        let mut acn_frame = vec![0.0; ch];
        for (ext_idx, &val) in external_frame.iter().enumerate() {
            if !val.is_finite() {
                return Err(AmbisonicsSpecError::NonFiniteScalar("外部球谐帧采样"));
            }
            let acn = self.external_to_acn[ext_idx];
            acn_frame[acn] = val * self.target_to_sn3d_gain[acn];
        }
        Ok(acn_frame)
    }

    pub fn from_acn_sn3d(&self, acn_frame: &[f64]) -> Result<Vec<f64>, AmbisonicsSpecError> {
        let ch = self.order.channel_count();
        if acn_frame.len() != ch {
            return Err(AmbisonicsSpecError::ChannelCountMismatch(
                ch,
                acn_frame.len(),
            ));
        }
        let mut ext_frame = vec![0.0; ch];
        for (ext_idx, &acn) in self.external_to_acn.iter().enumerate() {
            let val = acn_frame[acn];
            if !val.is_finite() {
                return Err(AmbisonicsSpecError::NonFiniteScalar("内部标准球谐采样"));
            }
            ext_frame[ext_idx] = val * self.sn3d_to_target_gain[acn];
        }
        Ok(ext_frame)
    }
}

fn build_sid_to_acn(order: AmbisonicsOrder) -> Vec<usize> {
    let mut mapping = Vec::with_capacity(order.channel_count());
    mapping.push(0);
    for l in 1..=order.value() {
        let l_i16 = i16::from(l);
        for k in (1..=l_i16).rev() {
            if let Some(pos) = AmbisonicsOrder::acn_index(l, k) {
                mapping.push(pos);
            }
            if let Some(neg) = AmbisonicsOrder::acn_index(l, -k) {
                mapping.push(neg);
            }
        }
        if let Some(zero) = AmbisonicsOrder::acn_index(l, 0) {
            mapping.push(zero);
        }
    }
    mapping
}

fn build_fuma_to_acn(order: AmbisonicsOrder) -> Vec<usize> {
    let full_fuma: [usize; 16] = [0, 3, 1, 2, 6, 7, 5, 8, 4, 12, 13, 11, 14, 10, 15, 9];
    full_fuma[..order.channel_count()].to_vec()
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrderTruncationPlan {
    pub input_order: AmbisonicsOrder,
    pub output_order: AmbisonicsOrder,
    pub policy: OrderTruncationPolicy,
    pub order_weights: Vec<f64>,
    pub dropped_orders: BTreeSet<u8>,
    pub retained_orders: BTreeSet<u8>,
}

impl OrderTruncationPlan {
    pub fn build(
        input_order: AmbisonicsOrder,
        output_order: AmbisonicsOrder,
        policy: OrderTruncationPolicy,
    ) -> Result<Self, AmbisonicsSpecError> {
        if output_order.value() > input_order.value() {
            return Err(AmbisonicsSpecError::TruncationOrderExceedsInput(
                input_order.value(),
                output_order.value(),
            ));
        }
        let out_count = usize::from(output_order.value()) + 1;
        let order_weights = match &policy {
            OrderTruncationPolicy::HardCut => vec![1.0; out_count],
            OrderTruncationPolicy::MaxReTapering => compute_max_re_weights(output_order),
            OrderTruncationPolicy::InPhaseTapering => compute_in_phase_weights(output_order),
            OrderTruncationPolicy::EnergyPreservingRenorm { max_boost_db } => {
                if !max_boost_db.is_finite() || *max_boost_db < 0.0 {
                    return Err(AmbisonicsSpecError::InvalidParameter(
                        "能量补偿上限",
                        *max_boost_db,
                    ));
                }
                vec![1.0; out_count]
            }
            OrderTruncationPolicy::CustomOrderWeights { weights } => {
                if weights.len() != out_count {
                    return Err(AmbisonicsSpecError::OrderGainCountMismatch(
                        out_count,
                        weights.len(),
                    ));
                }
                for &w in weights {
                    if !w.is_finite() || w < 0.0 {
                        return Err(AmbisonicsSpecError::InvalidParameter("裁剪阶次权重", w));
                    }
                }
                weights.clone()
            }
        };
        let retained_orders = (0..=output_order.value()).collect();
        let dropped_orders = ((output_order.value() + 1)..=input_order.value()).collect();
        Ok(Self {
            input_order,
            output_order,
            policy,
            order_weights,
            dropped_orders,
            retained_orders,
        })
    }

    pub fn apply_to_acn_sn3d(
        &self,
        input_acn: &[f64],
    ) -> Result<(Vec<f64>, f64), AmbisonicsSpecError> {
        let in_ch = self.input_order.channel_count();
        if input_acn.len() != in_ch {
            return Err(AmbisonicsSpecError::ChannelCountMismatch(
                in_ch,
                input_acn.len(),
            ));
        }
        let mut out = vec![0.0; self.output_order.channel_count()];
        for l in 0..=self.output_order.value() {
            let start = AmbisonicsOrder::degree_start_channel(l);
            let dim = AmbisonicsOrder::degree_channel_count(l);
            let w = self.order_weights[usize::from(l)];
            for i in 0..dim {
                out[start + i] = input_acn[start + i] * w;
            }
        }
        let mut applied_gain = 1.0;
        if let OrderTruncationPolicy::EnergyPreservingRenorm { max_boost_db } = self.policy {
            let total_in = compute_total_energy_sn3d(input_acn);
            let retained = compute_total_energy_sn3d(&out);
            if total_in > 1.0e-18 && retained > 1.0e-18 {
                let max_lin = 10.0_f64.powf(max_boost_db / 20.0);
                applied_gain = (total_in / retained).sqrt().min(max_lin);
                for val in &mut out {
                    *val *= applied_gain;
                }
            }
        }
        Ok((out, applied_gain))
    }
}

pub fn compute_per_degree_energy_sn3d(
    order: AmbisonicsOrder,
    acn_sn3d: &[f64],
) -> BTreeMap<u8, f64> {
    let mut energies = BTreeMap::new();
    for l in 0..=order.value() {
        let start = AmbisonicsOrder::degree_start_channel(l);
        let end = (start + AmbisonicsOrder::degree_channel_count(l)).min(acn_sn3d.len());
        let sum_sq = acn_sn3d[start..end].iter().map(|v| v * v).sum();
        energies.insert(l, sum_sq);
    }
    energies
}

pub fn compute_total_energy_sn3d(acn_sn3d: &[f64]) -> f64 {
    acn_sn3d.iter().map(|v| v * v).sum()
}

#[derive(Debug, Clone, PartialEq)]
pub struct AmbisonicsRotationSpec {
    pub input_order: AmbisonicsOrder,
    pub output_order: AmbisonicsOrder,
    pub input_ordering: ChannelOrdering,
    pub output_ordering: ChannelOrdering,
    pub input_normalization: NormalizationScheme,
    pub output_normalization: NormalizationScheme,
    pub euler_sequence: EulerSequence,
    pub rotation_direction: RotationDirection,
    pub truncation_policy: OrderTruncationPolicy,
    pub orthogonality_tolerance: f64,
}

impl AmbisonicsRotationSpec {
    pub fn validate(&self) -> Result<ValidatedRotationPipeline, AmbisonicsSpecError> {
        if !self.orthogonality_tolerance.is_finite() || self.orthogonality_tolerance <= 0.0 {
            return Err(AmbisonicsSpecError::InvalidParameter(
                "正交校验容差",
                self.orthogonality_tolerance,
            ));
        }
        let input_layout = ChannelLayoutMap::build(
            self.input_order,
            self.input_ordering,
            self.input_normalization,
        )?;
        let output_layout = ChannelLayoutMap::build(
            self.output_order,
            self.output_ordering,
            self.output_normalization,
        )?;
        let truncation_plan = OrderTruncationPlan::build(
            self.input_order,
            self.output_order,
            self.truncation_policy.clone(),
        )?;
        Ok(ValidatedRotationPipeline {
            spec: self.clone(),
            input_layout,
            output_layout,
            truncation_plan,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameProcessAudit {
    pub input_total_energy: f64,
    pub rotated_total_energy: f64,
    pub output_total_energy: f64,
    pub rotation_energy_drift: f64,
    pub truncation_loss_db: f64,
    pub applied_renorm_gain: f64,
    pub max_orthogonality_residual: f64,
    pub gimbal_lock_margin_deg: f64,
    pub gimbal_lock_warning: bool,
    pub input_degree_energies: BTreeMap<u8, f64>,
    pub output_degree_energies: BTreeMap<u8, f64>,
    pub dropped_orders: BTreeSet<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameProcessOutput {
    pub channels: Vec<f64>,
    pub audit: FrameProcessAudit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockProcessOutput {
    pub output_channels: Vec<Vec<f64>>,
    pub frame_count: usize,
    pub angular_sweep_deg: f64,
    pub max_orthogonality_residual: f64,
    pub mean_input_energy: f64,
    pub mean_output_energy: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedRotationPipeline {
    pub spec: AmbisonicsRotationSpec,
    pub input_layout: ChannelLayoutMap,
    pub output_layout: ChannelLayoutMap,
    pub truncation_plan: OrderTruncationPlan,
}

impl ValidatedRotationPipeline {
    pub fn build_rotation_operator(
        &self,
        angles: EulerAnglesDeg,
    ) -> Result<BlockDiagonalRotation, AmbisonicsSpecError> {
        let rot = BlockDiagonalRotation::from_euler(
            self.spec.input_order,
            angles,
            self.spec.euler_sequence,
            self.spec.rotation_direction,
        )?;
        let res = rot.max_orthogonality_residual();
        if res > self.spec.orthogonality_tolerance {
            return Err(AmbisonicsSpecError::NonOrthogonalRotationMatrix(
                res,
                self.spec.orthogonality_tolerance,
            ));
        }
        Ok(rot)
    }

    pub fn process_frame(
        &self,
        external_input: &[f64],
        angles: EulerAnglesDeg,
    ) -> Result<FrameProcessOutput, AmbisonicsSpecError> {
        let acn_in = self.input_layout.to_acn_sn3d(external_input)?;
        let operator = self.build_rotation_operator(angles)?;
        let rotated_acn = operator.apply_acn_frame(&acn_in)?;
        let (truncated_acn, applied_renorm_gain) =
            self.truncation_plan.apply_to_acn_sn3d(&rotated_acn)?;
        let external_out = self.output_layout.from_acn_sn3d(&truncated_acn)?;

        let input_total_energy = compute_total_energy_sn3d(&acn_in);
        let rotated_total_energy = compute_total_energy_sn3d(&rotated_acn);
        let output_total_energy = compute_total_energy_sn3d(&truncated_acn);
        let truncation_loss_db = if input_total_energy > 1.0e-18 && output_total_energy > 1.0e-18 {
            10.0 * (output_total_energy / input_total_energy).log10()
        } else if input_total_energy > 1.0e-18 {
            -120.0
        } else {
            0.0
        };
        let audit = FrameProcessAudit {
            input_total_energy,
            rotated_total_energy,
            output_total_energy,
            rotation_energy_drift: (rotated_total_energy - input_total_energy).abs(),
            truncation_loss_db,
            applied_renorm_gain,
            max_orthogonality_residual: operator.max_orthogonality_residual(),
            gimbal_lock_margin_deg: angles.gimbal_lock_margin_deg(self.spec.euler_sequence),
            gimbal_lock_warning: angles.is_near_gimbal_lock(self.spec.euler_sequence),
            input_degree_energies: compute_per_degree_energy_sn3d(self.spec.input_order, &acn_in),
            output_degree_energies: compute_per_degree_energy_sn3d(
                self.spec.output_order,
                &truncated_acn,
            ),
            dropped_orders: self.truncation_plan.dropped_orders.clone(),
        };
        Ok(FrameProcessOutput {
            channels: external_out,
            audit,
        })
    }

    pub fn process_planar_block_slerp(
        &self,
        input_channels: &[Vec<f64>],
        start_angles: EulerAnglesDeg,
        end_angles: EulerAnglesDeg,
    ) -> Result<BlockProcessOutput, AmbisonicsSpecError> {
        let in_ch = self.spec.input_order.channel_count();
        if input_channels.len() != in_ch {
            return Err(AmbisonicsSpecError::ChannelCountMismatch(
                in_ch,
                input_channels.len(),
            ));
        }
        let frame_count = input_channels[0].len();
        if frame_count == 0 {
            return Err(AmbisonicsSpecError::EmptyAudioBlock);
        }
        for (idx, ch_buf) in input_channels.iter().enumerate() {
            if ch_buf.len() != frame_count {
                return Err(AmbisonicsSpecError::InconsistentBlockFrameLength(
                    idx,
                    frame_count,
                    ch_buf.len(),
                ));
            }
        }
        let q_start = Quaternion::from_euler(
            start_angles,
            self.spec.euler_sequence,
            self.spec.rotation_direction,
        )?;
        let q_end = Quaternion::from_euler(
            end_angles,
            self.spec.euler_sequence,
            self.spec.rotation_direction,
        )?;
        let out_ch = self.spec.output_order.channel_count();
        let mut output_channels = vec![vec![0.0; frame_count]; out_ch];
        let mut max_residual = 0.0_f64;
        let mut total_in_energy = 0.0;
        let mut total_out_energy = 0.0;
        let mut frame_buf = vec![0.0; in_ch];

        for frame_idx in 0..frame_count {
            let alpha = if frame_count == 1 {
                1.0
            } else {
                (frame_idx as f64) / ((frame_count - 1) as f64)
            };
            let q_cur = q_start.slerp(q_end, alpha)?;
            let op = BlockDiagonalRotation::from_quaternion(self.spec.input_order, q_cur)?;
            max_residual = max_residual.max(op.max_orthogonality_residual());
            for ch_idx in 0..in_ch {
                frame_buf[ch_idx] = input_channels[ch_idx][frame_idx];
            }
            let acn_in = self.input_layout.to_acn_sn3d(&frame_buf)?;
            let rot_acn = op.apply_acn_frame(&acn_in)?;
            let (trunc_acn, _) = self.truncation_plan.apply_to_acn_sn3d(&rot_acn)?;
            let ext_out = self.output_layout.from_acn_sn3d(&trunc_acn)?;
            total_in_energy += compute_total_energy_sn3d(&acn_in);
            total_out_energy += compute_total_energy_sn3d(&trunc_acn);
            for ch_idx in 0..out_ch {
                output_channels[ch_idx][frame_idx] = ext_out[ch_idx];
            }
        }
        Ok(BlockProcessOutput {
            output_channels,
            frame_count,
            angular_sweep_deg: q_start.angular_distance_deg(q_end),
            max_orthogonality_residual: max_residual,
            mean_input_energy: total_in_energy / (frame_count as f64),
            mean_output_energy: total_out_energy / (frame_count as f64),
        })
    }
}

pub fn build_default_rotation_spec(
    input_order: u8,
    output_order: u8,
    policy: OrderTruncationPolicy,
) -> Result<AmbisonicsRotationSpec, AmbisonicsSpecError> {
    Ok(AmbisonicsRotationSpec {
        input_order: AmbisonicsOrder::new(input_order)?,
        output_order: AmbisonicsOrder::new(output_order)?,
        input_ordering: ChannelOrdering::Acn,
        output_ordering: ChannelOrdering::Acn,
        input_normalization: NormalizationScheme::Sn3d,
        output_normalization: NormalizationScheme::Sn3d,
        euler_sequence: EulerSequence::ZyxYawPitchRoll,
        rotation_direction: RotationDirection::ActiveSceneRotation,
        truncation_policy: policy,
        orthogonality_tolerance: DEFAULT_ORTHOGONALITY_TOL,
    })
}

pub fn default_energy_ceiling_db() -> f64 {
    DEFAULT_ENERGY_CEILING_DB
}

#[cfg(test)]
mod tests;
