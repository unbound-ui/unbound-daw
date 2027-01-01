use std::error::Error;
use std::f64::consts::{FRAC_1_SQRT_2, SQRT_2};
use std::fmt;

const FUMA_W_SCALE_FROM_SN3D: f64 = FRAC_1_SQRT_2;
const SN3D_W_SCALE_FROM_FUMA: f64 = SQRT_2;
const DEFAULT_ORTHOGONALITY_TOLERANCE: f64 = 1e-9;
const DEFAULT_ENERGY_TOLERANCE: f64 = 1e-9;
const QUATERNION_NORM_EPSILON: f64 = 1e-12;
const SLERP_DOT_THRESHOLD: f64 = 0.999_999_95;

#[derive(Debug, Clone, PartialEq)]
pub enum FoaRotationError {
    NonFiniteChannelValue {
        channel: &'static str,
        value: f64,
    },
    NonFiniteAngle {
        axis: &'static str,
        value: f64,
    },
    NonFiniteQuaternionComponent {
        component: &'static str,
        value: f64,
    },
    ZeroNormQuaternion,
    ZeroNormAxis,
    NonFiniteMatrixEntry {
        row: usize,
        col: usize,
        value: f64,
    },
    InvalidTolerance {
        value: f64,
    },
    NonOrthogonalMatrix {
        max_error: f64,
        tolerance: f64,
    },
    InvalidDeterminant {
        determinant: f64,
        tolerance: f64,
    },
    WChannelNotInvariant {
        max_error: f64,
        tolerance: f64,
    },
    NonFiniteInterpolationFactor {
        value: f64,
    },
    InterpolationFactorOutOfRange {
        value: f64,
    },
    EmptyAudioBlock,
    BlockLengthMismatch {
        input_len: usize,
        output_len: usize,
    },
    EnergyNotConserved {
        input_energy: f64,
        output_energy: f64,
        relative_error: f64,
        tolerance: f64,
    },
}

impl fmt::Display for FoaRotationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteChannelValue { channel, value } => {
                write!(f, "声场通道 {} 包含非有限数值: {}", channel, value)
            }
            Self::NonFiniteAngle { axis, value } => {
                write!(f, "旋转角 {} 包含非有限数值: {}", axis, value)
            }
            Self::NonFiniteQuaternionComponent { component, value } => {
                write!(f, "四元数分量 {} 包含非有限数值: {}", component, value)
            }
            Self::ZeroNormQuaternion => {
                write!(f, "四元数模长接近零，无法执行归一化")
            }
            Self::ZeroNormAxis => {
                write!(f, "旋转轴向量模长接近零，无法构造旋转四元数")
            }
            Self::NonFiniteMatrixEntry { row, col, value } => {
                write!(
                    f,
                    "旋转矩阵元素 ({}, {}) 包含非有限数值: {}",
                    row, col, value
                )
            }
            Self::InvalidTolerance { value } => {
                write!(f, "校验容差必须为有限正数，当前值: {}", value)
            }
            Self::NonOrthogonalMatrix {
                max_error,
                tolerance,
            } => {
                write!(
                    f,
                    "旋转矩阵不满足正交性条件，最大误差 {} 超过容差 {}",
                    max_error, tolerance
                )
            }
            Self::InvalidDeterminant {
                determinant,
                tolerance,
            } => {
                write!(
                    f,
                    "旋转矩阵行列式 {} 偏离标准右手正交值 1.0，超过容差 {}",
                    determinant, tolerance
                )
            }
            Self::WChannelNotInvariant {
                max_error,
                tolerance,
            } => {
                write!(
                    f,
                    "全向通道 W 未保持旋转不变性，最大误差 {} 超过容差 {}",
                    max_error, tolerance
                )
            }
            Self::NonFiniteInterpolationFactor { value } => {
                write!(f, "平滑插值系数包含非有限数值: {}", value)
            }
            Self::InterpolationFactorOutOfRange { value } => {
                write!(f, "平滑插值系数 {} 超出有效范围 [0.0, 1.0]", value)
            }
            Self::EmptyAudioBlock => {
                write!(f, "音频块为空，无法执行块级旋转处理")
            }
            Self::BlockLengthMismatch {
                input_len,
                output_len,
            } => {
                write!(
                    f,
                    "输入音频块长度 {} 与输出缓冲区长度 {} 不一致",
                    input_len, output_len
                )
            }
            Self::EnergyNotConserved {
                input_energy,
                output_energy,
                relative_error,
                tolerance,
            } => {
                write!(
                    f,
                    "声场旋转前后能量不守恒：输入能量 {}，输出能量 {}，相对误差 {} 超过容差 {}",
                    input_energy, output_energy, relative_error, tolerance
                )
            }
        }
    }
}

impl Error for FoaRotationError {}

pub fn fuma_w_scale_from_sn3d() -> f64 {
    FUMA_W_SCALE_FROM_SN3D
}

pub fn sn3d_w_scale_from_fuma() -> f64 {
    SN3D_W_SCALE_FROM_FUMA
}

pub fn default_orthogonality_tolerance() -> f64 {
    DEFAULT_ORTHOGONALITY_TOLERANCE
}

pub fn default_energy_tolerance() -> f64 {
    DEFAULT_ENERGY_TOLERANCE
}

fn ensure_finite_channel(channel: &'static str, value: f64) -> Result<f64, FoaRotationError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(FoaRotationError::NonFiniteChannelValue { channel, value })
    }
}

fn ensure_finite_angle(axis: &'static str, value: f64) -> Result<f64, FoaRotationError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(FoaRotationError::NonFiniteAngle { axis, value })
    }
}

fn ensure_finite_quat(component: &'static str, value: f64) -> Result<f64, FoaRotationError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(FoaRotationError::NonFiniteQuaternionComponent { component, value })
    }
}

fn ensure_valid_tolerance(tolerance: f64) -> Result<f64, FoaRotationError> {
    if tolerance.is_finite() && tolerance > 0.0 {
        Ok(tolerance)
    } else {
        Err(FoaRotationError::InvalidTolerance { value: tolerance })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoaChannelOrder {
    AcnSn3d,
    FuMa,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoaAcnSn3dFrame {
    pub w: f64,
    pub y: f64,
    pub z: f64,
    pub x: f64,
}

impl FoaAcnSn3dFrame {
    pub fn new(w: f64, y: f64, z: f64, x: f64) -> Result<Self, FoaRotationError> {
        Ok(Self {
            w: ensure_finite_channel("W", w)?,
            y: ensure_finite_channel("Y", y)?,
            z: ensure_finite_channel("Z", z)?,
            x: ensure_finite_channel("X", x)?,
        })
    }

    pub fn from_array(channels: [f64; 4]) -> Result<Self, FoaRotationError> {
        Self::new(channels[0], channels[1], channels[2], channels[3])
    }

    pub fn to_array(self) -> [f64; 4] {
        [self.w, self.y, self.z, self.x]
    }

    pub fn from_direction_sn3d(
        azimuth_rad: f64,
        elevation_rad: f64,
        gain: f64,
    ) -> Result<Self, FoaRotationError> {
        let az = ensure_finite_angle("方位角", azimuth_rad)?;
        let el = ensure_finite_angle("俯仰角", elevation_rad)?;
        let g = ensure_finite_channel("增益", gain)?;
        let cos_el = el.cos();
        Self::new(
            g,
            g * az.sin() * cos_el,
            g * el.sin(),
            g * az.cos() * cos_el,
        )
    }

    pub fn validate(&self) -> Result<(), FoaRotationError> {
        ensure_finite_channel("W", self.w)?;
        ensure_finite_channel("Y", self.y)?;
        ensure_finite_channel("Z", self.z)?;
        ensure_finite_channel("X", self.x)?;
        Ok(())
    }

    pub fn omni_energy(&self) -> f64 {
        self.w * self.w
    }

    pub fn dipole_energy(&self) -> f64 {
        self.y * self.y + self.z * self.z + self.x * self.x
    }

    pub fn total_energy(&self) -> f64 {
        self.omni_energy() + self.dipole_energy()
    }

    pub fn to_fuma(&self) -> Result<FoaFuMaFrame, FoaRotationError> {
        self.validate()?;
        FoaFuMaFrame::new(self.w * FUMA_W_SCALE_FROM_SN3D, self.x, self.y, self.z)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoaFuMaFrame {
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl FoaFuMaFrame {
    pub fn new(w: f64, x: f64, y: f64, z: f64) -> Result<Self, FoaRotationError> {
        Ok(Self {
            w: ensure_finite_channel("W", w)?,
            x: ensure_finite_channel("X", x)?,
            y: ensure_finite_channel("Y", y)?,
            z: ensure_finite_channel("Z", z)?,
        })
    }

    pub fn from_array(channels: [f64; 4]) -> Result<Self, FoaRotationError> {
        Self::new(channels[0], channels[1], channels[2], channels[3])
    }

    pub fn to_array(self) -> [f64; 4] {
        [self.w, self.x, self.y, self.z]
    }

    pub fn validate(&self) -> Result<(), FoaRotationError> {
        ensure_finite_channel("W", self.w)?;
        ensure_finite_channel("X", self.x)?;
        ensure_finite_channel("Y", self.y)?;
        ensure_finite_channel("Z", self.z)?;
        Ok(())
    }

    pub fn to_acn_sn3d(&self) -> Result<FoaAcnSn3dFrame, FoaRotationError> {
        self.validate()?;
        FoaAcnSn3dFrame::new(self.w * SN3D_W_SCALE_FROM_FUMA, self.y, self.z, self.x)
    }
}

pub fn convert_acn_sn3d_block_to_fuma(
    input: &[FoaAcnSn3dFrame],
) -> Result<Vec<FoaFuMaFrame>, FoaRotationError> {
    let mut output = Vec::with_capacity(input.len());
    for frame in input {
        output.push(frame.to_fuma()?);
    }
    Ok(output)
}

pub fn convert_fuma_block_to_acn_sn3d(
    input: &[FoaFuMaFrame],
) -> Result<Vec<FoaAcnSn3dFrame>, FoaRotationError> {
    let mut output = Vec::with_capacity(input.len());
    for frame in input {
        output.push(frame.to_acn_sn3d()?);
    }
    Ok(output)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EulerRotationOrder {
    YawPitchRollZyx,
    RollPitchYawXyz,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoaEulerAngles {
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
}

impl FoaEulerAngles {
    pub fn new_radians(
        yaw_rad: f64,
        pitch_rad: f64,
        roll_rad: f64,
    ) -> Result<Self, FoaRotationError> {
        Ok(Self {
            yaw_rad: ensure_finite_angle("偏航角", yaw_rad)?,
            pitch_rad: ensure_finite_angle("俯仰角", pitch_rad)?,
            roll_rad: ensure_finite_angle("横滚角", roll_rad)?,
        })
    }

    pub fn new_degrees(
        yaw_deg: f64,
        pitch_deg: f64,
        roll_deg: f64,
    ) -> Result<Self, FoaRotationError> {
        let yaw = ensure_finite_angle("偏航角", yaw_deg)?.to_radians();
        let pitch = ensure_finite_angle("俯仰角", pitch_deg)?.to_radians();
        let roll = ensure_finite_angle("横滚角", roll_deg)?.to_radians();
        Self::new_radians(yaw, pitch, roll)
    }

    pub fn zero() -> Self {
        Self {
            yaw_rad: 0.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), FoaRotationError> {
        ensure_finite_angle("偏航角", self.yaw_rad)?;
        ensure_finite_angle("俯仰角", self.pitch_rad)?;
        ensure_finite_angle("横滚角", self.roll_rad)?;
        Ok(())
    }

    pub fn to_quaternion(
        &self,
        order: EulerRotationOrder,
    ) -> Result<FoaQuaternion, FoaRotationError> {
        FoaQuaternion::from_euler(*self, order)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoaQuaternion {
    w: f64,
    x: f64,
    y: f64,
    z: f64,
}

impl FoaQuaternion {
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
    ) -> Result<Self, FoaRotationError> {
        let w = ensure_finite_quat("w", w)?;
        let x = ensure_finite_quat("x", x)?;
        let y = ensure_finite_quat("y", y)?;
        let z = ensure_finite_quat("z", z)?;
        let norm_sq = w * w + x * x + y * y + z * z;
        if !norm_sq.is_finite() || norm_sq <= QUATERNION_NORM_EPSILON * QUATERNION_NORM_EPSILON {
            return Err(FoaRotationError::ZeroNormQuaternion);
        }
        let inv_norm = 1.0 / norm_sq.sqrt();
        Ok(Self {
            w: w * inv_norm,
            x: x * inv_norm,
            y: y * inv_norm,
            z: z * inv_norm,
        })
    }

    pub fn from_axis_angle(axis: [f64; 3], angle_rad: f64) -> Result<Self, FoaRotationError> {
        let ax = ensure_finite_quat("轴x", axis[0])?;
        let ay = ensure_finite_quat("轴y", axis[1])?;
        let az = ensure_finite_quat("轴z", axis[2])?;
        let angle = ensure_finite_angle("旋转角", angle_rad)?;
        let norm_sq = ax * ax + ay * ay + az * az;
        if !norm_sq.is_finite() || norm_sq <= QUATERNION_NORM_EPSILON * QUATERNION_NORM_EPSILON {
            return Err(FoaRotationError::ZeroNormAxis);
        }
        let inv_norm = 1.0 / norm_sq.sqrt();
        let half = 0.5 * angle;
        let sin_half = half.sin();
        Self::from_components_normalized(
            half.cos(),
            ax * inv_norm * sin_half,
            ay * inv_norm * sin_half,
            az * inv_norm * sin_half,
        )
    }

    pub fn from_euler(
        angles: FoaEulerAngles,
        order: EulerRotationOrder,
    ) -> Result<Self, FoaRotationError> {
        angles.validate()?;
        let qz = Self::from_components_normalized(
            (0.5 * angles.yaw_rad).cos(),
            0.0,
            0.0,
            (0.5 * angles.yaw_rad).sin(),
        )?;
        let qy = Self::from_components_normalized(
            (0.5 * angles.pitch_rad).cos(),
            0.0,
            (0.5 * angles.pitch_rad).sin(),
            0.0,
        )?;
        let qx = Self::from_components_normalized(
            (0.5 * angles.roll_rad).cos(),
            (0.5 * angles.roll_rad).sin(),
            0.0,
            0.0,
        )?;
        match order {
            EulerRotationOrder::YawPitchRollZyx => qz.multiply(&qy)?.multiply(&qx),
            EulerRotationOrder::RollPitchYawXyz => qx.multiply(&qy)?.multiply(&qz),
        }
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

    pub fn norm(&self) -> f64 {
        (self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn conjugate(&self) -> Self {
        Self {
            w: self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }

    pub fn dot(&self, rhs: &Self) -> f64 {
        self.w * rhs.w + self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    pub fn multiply(&self, rhs: &Self) -> Result<Self, FoaRotationError> {
        let w = self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z;
        let x = self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y;
        let y = self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x;
        let z = self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w;
        Self::from_components_normalized(w, x, y, z)
    }

    pub fn slerp(&self, target: &Self, t: f64) -> Result<Self, FoaRotationError> {
        if !t.is_finite() {
            return Err(FoaRotationError::NonFiniteInterpolationFactor { value: t });
        }
        if !(0.0..=1.0).contains(&t) {
            return Err(FoaRotationError::InterpolationFactorOutOfRange { value: t });
        }
        let mut dot = self.dot(target);
        let adjusted_target = if dot < 0.0 {
            dot = -dot;
            Self {
                w: -target.w,
                x: -target.x,
                y: -target.y,
                z: -target.z,
            }
        } else {
            *target
        };
        let clamped_dot = dot.min(1.0);
        if clamped_dot > SLERP_DOT_THRESHOLD {
            let one_minus_t = 1.0 - t;
            return Self::from_components_normalized(
                one_minus_t * self.w + t * adjusted_target.w,
                one_minus_t * self.x + t * adjusted_target.x,
                one_minus_t * self.y + t * adjusted_target.y,
                one_minus_t * self.z + t * adjusted_target.z,
            );
        }
        let theta_0 = clamped_dot.acos();
        let sin_theta_0 = theta_0.sin();
        let theta = theta_0 * t;
        let sin_theta = theta.sin();
        let s0 = ((1.0 - t) * theta_0).sin() / sin_theta_0;
        let s1 = sin_theta / sin_theta_0;
        Self::from_components_normalized(
            s0 * self.w + s1 * adjusted_target.w,
            s0 * self.x + s1 * adjusted_target.x,
            s0 * self.y + s1 * adjusted_target.y,
            s0 * self.z + s1 * adjusted_target.z,
        )
    }

    pub fn to_foa_rotation_matrix(&self) -> Result<FoaRotationMatrix, FoaRotationError> {
        FoaRotationMatrix::from_quaternion(self)
    }
}

fn mat3_mul(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0; 3]; 3];
    for row in 0..3 {
        for col in 0..3 {
            out[row][col] = a[row][0] * b[0][col] + a[row][1] * b[1][col] + a[row][2] * b[2][col];
        }
    }
    out
}

fn mat3_rotation_z(yaw_rad: f64) -> [[f64; 3]; 3] {
    let c = yaw_rad.cos();
    let s = yaw_rad.sin();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

fn mat3_rotation_y(pitch_rad: f64) -> [[f64; 3]; 3] {
    let c = pitch_rad.cos();
    let s = pitch_rad.sin();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

fn mat3_rotation_x(roll_rad: f64) -> [[f64; 3]; 3] {
    let c = roll_rad.cos();
    let s = roll_rad.sin();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

fn cartesian_to_acn_matrix(r_xyz: [[f64; 3]; 3]) -> [[f64; 4]; 4] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, r_xyz[1][1], r_xyz[1][2], r_xyz[1][0]],
        [0.0, r_xyz[2][1], r_xyz[2][2], r_xyz[2][0]],
        [0.0, r_xyz[0][1], r_xyz[0][2], r_xyz[0][0]],
    ]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrthogonalityReport {
    pub max_orthogonality_error: f64,
    pub determinant: f64,
    pub w_invariance_error: f64,
    pub is_proper_orthogonal: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoaRotationMatrix {
    entries: [[f64; 4]; 4],
}

impl FoaRotationMatrix {
    pub fn identity() -> Self {
        Self {
            entries: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    pub fn from_raw_checked(
        entries: [[f64; 4]; 4],
        tolerance: f64,
    ) -> Result<Self, FoaRotationError> {
        let tol = ensure_valid_tolerance(tolerance)?;
        for (row_idx, row) in entries.iter().enumerate() {
            for (col_idx, &value) in row.iter().enumerate() {
                if !value.is_finite() {
                    return Err(FoaRotationError::NonFiniteMatrixEntry {
                        row: row_idx,
                        col: col_idx,
                        value,
                    });
                }
            }
        }
        let candidate = Self { entries };
        candidate.validate_orthogonality(tol)?;
        Ok(candidate)
    }

    pub fn from_cartesian_so3(r_xyz: [[f64; 3]; 3]) -> Result<Self, FoaRotationError> {
        let entries = cartesian_to_acn_matrix(r_xyz);
        Self::from_raw_checked(entries, DEFAULT_ORTHOGONALITY_TOLERANCE)
    }

    pub fn from_euler(
        angles: FoaEulerAngles,
        order: EulerRotationOrder,
    ) -> Result<Self, FoaRotationError> {
        angles.validate()?;
        let rz = mat3_rotation_z(angles.yaw_rad);
        let ry = mat3_rotation_y(angles.pitch_rad);
        let rx = mat3_rotation_x(angles.roll_rad);
        let r_xyz = match order {
            EulerRotationOrder::YawPitchRollZyx => mat3_mul(mat3_mul(rz, ry), rx),
            EulerRotationOrder::RollPitchYawXyz => mat3_mul(mat3_mul(rx, ry), rz),
        };
        Self::from_cartesian_so3(r_xyz)
    }

    pub fn from_yaw_pitch_roll(
        yaw_rad: f64,
        pitch_rad: f64,
        roll_rad: f64,
    ) -> Result<Self, FoaRotationError> {
        let angles = FoaEulerAngles::new_radians(yaw_rad, pitch_rad, roll_rad)?;
        Self::from_euler(angles, EulerRotationOrder::YawPitchRollZyx)
    }

    pub fn from_quaternion(q: &FoaQuaternion) -> Result<Self, FoaRotationError> {
        let qn = FoaQuaternion::from_components_normalized(q.w, q.x, q.y, q.z)?;
        let (w, x, y, z) = (qn.w, qn.x, qn.y, qn.z);
        let r_xyz = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - w * z),
                2.0 * (x * z + w * y),
            ],
            [
                2.0 * (x * y + w * z),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - w * x),
            ],
            [
                2.0 * (x * z - w * y),
                2.0 * (y * z + w * x),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        Self::from_cartesian_so3(r_xyz)
    }

    pub fn entries(&self) -> &[[f64; 4]; 4] {
        &self.entries
    }

    pub fn transpose(&self) -> Self {
        let mut out = [[0.0; 4]; 4];
        for row in 0..4 {
            for col in 0..4 {
                out[row][col] = self.entries[col][row];
            }
        }
        Self { entries: out }
    }

    pub fn compose(&self, rhs: &Self) -> Result<Self, FoaRotationError> {
        let mut out = [[0.0; 4]; 4];
        for row in 0..4 {
            for col in 0..4 {
                out[row][col] = self.entries[row][0] * rhs.entries[0][col]
                    + self.entries[row][1] * rhs.entries[1][col]
                    + self.entries[row][2] * rhs.entries[2][col]
                    + self.entries[row][3] * rhs.entries[3][col];
            }
        }
        Self::from_raw_checked(out, DEFAULT_ORTHOGONALITY_TOLERANCE)
    }

    pub fn determinant_3x3(&self) -> f64 {
        let m = &self.entries;
        let a = m[1][1];
        let b = m[1][2];
        let c = m[1][3];
        let d = m[2][1];
        let e = m[2][2];
        let f = m[2][3];
        let g = m[3][1];
        let h = m[3][2];
        let i = m[3][3];
        a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
    }

    pub fn orthogonality_report(
        &self,
        tolerance: f64,
    ) -> Result<OrthogonalityReport, FoaRotationError> {
        let tol = ensure_valid_tolerance(tolerance)?;
        let mut w_invariance_error = (self.entries[0][0] - 1.0).abs();
        for idx in 1..4 {
            w_invariance_error = w_invariance_error
                .max(self.entries[0][idx].abs())
                .max(self.entries[idx][0].abs());
        }
        let mut max_orthogonality_error = 0.0_f64;
        for row in 0..4 {
            for col in 0..4 {
                let dot = self.entries[0][row] * self.entries[0][col]
                    + self.entries[1][row] * self.entries[1][col]
                    + self.entries[2][row] * self.entries[2][col]
                    + self.entries[3][row] * self.entries[3][col];
                let expected = if row == col { 1.0 } else { 0.0 };
                max_orthogonality_error = max_orthogonality_error.max((dot - expected).abs());
            }
        }
        let determinant = self.determinant_3x3();
        let is_proper_orthogonal = w_invariance_error <= tol
            && max_orthogonality_error <= tol
            && (determinant - 1.0).abs() <= tol;
        Ok(OrthogonalityReport {
            max_orthogonality_error,
            determinant,
            w_invariance_error,
            is_proper_orthogonal,
        })
    }

    pub fn validate_orthogonality(
        &self,
        tolerance: f64,
    ) -> Result<OrthogonalityReport, FoaRotationError> {
        let tol = ensure_valid_tolerance(tolerance)?;
        let report = self.orthogonality_report(tol)?;
        if report.w_invariance_error > tol {
            return Err(FoaRotationError::WChannelNotInvariant {
                max_error: report.w_invariance_error,
                tolerance: tol,
            });
        }
        if report.max_orthogonality_error > tol {
            return Err(FoaRotationError::NonOrthogonalMatrix {
                max_error: report.max_orthogonality_error,
                tolerance: tol,
            });
        }
        if (report.determinant - 1.0).abs() > tol {
            return Err(FoaRotationError::InvalidDeterminant {
                determinant: report.determinant,
                tolerance: tol,
            });
        }
        Ok(report)
    }

    pub fn apply_frame(&self, frame: FoaAcnSn3dFrame) -> Result<FoaAcnSn3dFrame, FoaRotationError> {
        frame.validate()?;
        let v = frame.to_array();
        let m = &self.entries;
        let w = m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2] + m[0][3] * v[3];
        let y = m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2] + m[1][3] * v[3];
        let z = m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2] + m[2][3] * v[3];
        let x = m[3][0] * v[0] + m[3][1] * v[1] + m[3][2] * v[2] + m[3][3] * v[3];
        FoaAcnSn3dFrame::new(w, y, z, x)
    }

    pub fn apply_block(
        &self,
        input: &[FoaAcnSn3dFrame],
    ) -> Result<Vec<FoaAcnSn3dFrame>, FoaRotationError> {
        if input.is_empty() {
            return Err(FoaRotationError::EmptyAudioBlock);
        }
        let mut output = Vec::with_capacity(input.len());
        for &frame in input {
            output.push(self.apply_frame(frame)?);
        }
        Ok(output)
    }

    pub fn apply_block_into(
        &self,
        input: &[FoaAcnSn3dFrame],
        output: &mut [FoaAcnSn3dFrame],
    ) -> Result<(), FoaRotationError> {
        if input.is_empty() {
            return Err(FoaRotationError::EmptyAudioBlock);
        }
        if input.len() != output.len() {
            return Err(FoaRotationError::BlockLengthMismatch {
                input_len: input.len(),
                output_len: output.len(),
            });
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.apply_frame(*src)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnergyConservationReport {
    pub input_total_energy: f64,
    pub output_total_energy: f64,
    pub input_omni_energy: f64,
    pub output_omni_energy: f64,
    pub input_dipole_energy: f64,
    pub output_dipole_energy: f64,
    pub relative_error: f64,
    pub conserved: bool,
}

pub fn verify_frame_energy_conservation(
    input: FoaAcnSn3dFrame,
    output: FoaAcnSn3dFrame,
    tolerance: f64,
) -> Result<EnergyConservationReport, FoaRotationError> {
    let tol = ensure_valid_tolerance(tolerance)?;
    input.validate()?;
    output.validate()?;
    let input_total_energy = input.total_energy();
    let output_total_energy = output.total_energy();
    let denom = input_total_energy.max(1.0);
    let relative_error = (output_total_energy - input_total_energy).abs() / denom;
    let conserved = relative_error <= tol;
    if !conserved {
        return Err(FoaRotationError::EnergyNotConserved {
            input_energy: input_total_energy,
            output_energy: output_total_energy,
            relative_error,
            tolerance: tol,
        });
    }
    Ok(EnergyConservationReport {
        input_total_energy,
        output_total_energy,
        input_omni_energy: input.omni_energy(),
        output_omni_energy: output.omni_energy(),
        input_dipole_energy: input.dipole_energy(),
        output_dipole_energy: output.dipole_energy(),
        relative_error,
        conserved,
    })
}

pub fn verify_block_energy_conservation(
    input: &[FoaAcnSn3dFrame],
    output: &[FoaAcnSn3dFrame],
    tolerance: f64,
) -> Result<EnergyConservationReport, FoaRotationError> {
    let tol = ensure_valid_tolerance(tolerance)?;
    if input.is_empty() {
        return Err(FoaRotationError::EmptyAudioBlock);
    }
    if input.len() != output.len() {
        return Err(FoaRotationError::BlockLengthMismatch {
            input_len: input.len(),
            output_len: output.len(),
        });
    }
    let mut input_omni_energy = 0.0;
    let mut output_omni_energy = 0.0;
    let mut input_dipole_energy = 0.0;
    let mut output_dipole_energy = 0.0;
    for (&in_frame, &out_frame) in input.iter().zip(output.iter()) {
        in_frame.validate()?;
        out_frame.validate()?;
        input_omni_energy += in_frame.omni_energy();
        output_omni_energy += out_frame.omni_energy();
        input_dipole_energy += in_frame.dipole_energy();
        output_dipole_energy += out_frame.dipole_energy();
    }
    let input_total_energy = input_omni_energy + input_dipole_energy;
    let output_total_energy = output_omni_energy + output_dipole_energy;
    let denom = input_total_energy.max(1.0);
    let relative_error = (output_total_energy - input_total_energy).abs() / denom;
    let conserved = relative_error <= tol;
    if !conserved {
        return Err(FoaRotationError::EnergyNotConserved {
            input_energy: input_total_energy,
            output_energy: output_total_energy,
            relative_error,
            tolerance: tol,
        });
    }
    Ok(EnergyConservationReport {
        input_total_energy,
        output_total_energy,
        input_omni_energy,
        output_omni_energy,
        input_dipole_energy,
        output_dipole_energy,
        relative_error,
        conserved,
    })
}

pub fn rotate_block_interpolated(
    start: &FoaQuaternion,
    end: &FoaQuaternion,
    input: &[FoaAcnSn3dFrame],
) -> Result<Vec<FoaAcnSn3dFrame>, FoaRotationError> {
    if input.is_empty() {
        return Err(FoaRotationError::EmptyAudioBlock);
    }
    let mut output = vec![
        FoaAcnSn3dFrame {
            w: 0.0,
            y: 0.0,
            z: 0.0,
            x: 0.0,
        };
        input.len()
    ];
    rotate_block_interpolated_into(start, end, input, &mut output)?;
    Ok(output)
}

pub fn rotate_block_interpolated_into(
    start: &FoaQuaternion,
    end: &FoaQuaternion,
    input: &[FoaAcnSn3dFrame],
    output: &mut [FoaAcnSn3dFrame],
) -> Result<(), FoaRotationError> {
    if input.is_empty() {
        return Err(FoaRotationError::EmptyAudioBlock);
    }
    if input.len() != output.len() {
        return Err(FoaRotationError::BlockLengthMismatch {
            input_len: input.len(),
            output_len: output.len(),
        });
    }
    let len = input.len();
    for (idx, (&src, dst)) in input.iter().zip(output.iter_mut()).enumerate() {
        let t = if len == 1 {
            1.0
        } else {
            (idx as f64) / ((len - 1) as f64)
        };
        let q_step = start.slerp(end, t)?;
        let matrix = FoaRotationMatrix::from_quaternion(&q_step)?;
        *dst = matrix.apply_frame(src)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoaBlockRotator {
    current_orientation: FoaQuaternion,
}

impl FoaBlockRotator {
    pub fn new(initial_orientation: FoaQuaternion) -> Self {
        Self {
            current_orientation: initial_orientation,
        }
    }

    pub fn identity() -> Self {
        Self::new(FoaQuaternion::identity())
    }

    pub fn current_orientation(&self) -> FoaQuaternion {
        self.current_orientation
    }

    pub fn set_orientation(&mut self, orientation: FoaQuaternion) {
        self.current_orientation = orientation;
    }

    pub fn process_block_to_quaternion(
        &mut self,
        target: FoaQuaternion,
        input: &[FoaAcnSn3dFrame],
    ) -> Result<Vec<FoaAcnSn3dFrame>, FoaRotationError> {
        let out = rotate_block_interpolated(&self.current_orientation, &target, input)?;
        self.current_orientation = target;
        Ok(out)
    }

    pub fn process_block_to_euler(
        &mut self,
        target_angles: FoaEulerAngles,
        order: EulerRotationOrder,
        input: &[FoaAcnSn3dFrame],
    ) -> Result<Vec<FoaAcnSn3dFrame>, FoaRotationError> {
        let target = FoaQuaternion::from_euler(target_angles, order)?;
        self.process_block_to_quaternion(target, input)
    }
}

#[cfg(test)]
mod tests;
