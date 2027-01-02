use std::collections::{BTreeMap, BTreeSet};

const MAX_HOA_ORDER: u8 = 7;
const MAX_HOA_CHANNELS: usize = 64;
const DEFAULT_STRICT_TOLERANCE: f64 = 1e-12;
const DEFAULT_RT_F32_TOLERANCE: f64 = 1e-5;
const ZERO_TOLERANCE: f64 = 1e-15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalizationKind {
    Sn3d,
    N3d,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EulerOrder {
    Zyx,
    Yxz,
    Xyz,
    Zyz,
    Xzx,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerRotationDeg {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
    pub order: EulerOrder,
}

impl EulerRotationDeg {
    pub fn identity(order: EulerOrder) -> Self {
        Self {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
            order,
        }
    }

    pub fn new(yaw_deg: f64, pitch_deg: f64, roll_deg: f64, order: EulerOrder) -> Self {
        Self {
            yaw_deg: clean_signed_zero(yaw_deg),
            pitch_deg: clean_signed_zero(pitch_deg),
            roll_deg: clean_signed_zero(roll_deg),
            order,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcnChannelSpec {
    pub acn: usize,
    pub degree: u8,
    pub order: i8,
    pub sn3d_norm_factor: f64,
    pub n3d_norm_factor: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix3 {
    pub rows: [[f64; 3]; 3],
}

impl Matrix3 {
    pub fn identity() -> Self {
        Self {
            rows: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        }
    }

    pub fn from_euler(rot: EulerRotationDeg) -> Result<Self, RotationSpecError> {
        ensure_finite(rot.yaw_deg, "偏航角")?;
        ensure_finite(rot.pitch_deg, "俯仰角")?;
        ensure_finite(rot.roll_deg, "横滚角")?;
        let r_yaw = rot_z(rot.yaw_deg.to_radians());
        let r_pitch = rot_y(rot.pitch_deg.to_radians());
        let r_roll = rot_x(rot.roll_deg.to_radians());
        let mat = match rot.order {
            EulerOrder::Zyx => r_yaw.multiply(&r_pitch).multiply(&r_roll),
            EulerOrder::Yxz => r_pitch.multiply(&r_roll).multiply(&r_yaw),
            EulerOrder::Xyz => r_roll.multiply(&r_pitch).multiply(&r_yaw),
            EulerOrder::Zyz => rot_z(rot.yaw_deg.to_radians())
                .multiply(&rot_y(rot.pitch_deg.to_radians()))
                .multiply(&rot_z(rot.roll_deg.to_radians())),
            EulerOrder::Xzx => rot_x(rot.yaw_deg.to_radians())
                .multiply(&rot_z(rot.pitch_deg.to_radians()))
                .multiply(&rot_x(rot.roll_deg.to_radians())),
        };
        Ok(mat)
    }

    pub fn multiply(&self, rhs: &Self) -> Self {
        let mut out = [[0.0_f64; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                let mut sum = 0.0_f64;
                for k in 0..3 {
                    sum += self.rows[i][k] * rhs.rows[k][j];
                }
                out[i][j] = clean_signed_zero(sum);
            }
        }
        Self { rows: out }
    }

    pub fn transpose(&self) -> Self {
        let mut out = [[0.0_f64; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                out[i][j] = clean_signed_zero(self.rows[j][i]);
            }
        }
        Self { rows: out }
    }

    pub fn determinant(&self) -> f64 {
        let m = &self.rows;
        let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
        clean_signed_zero(det)
    }

    pub fn apply(&self, v: [f64; 3]) -> [f64; 3] {
        [
            clean_signed_zero(
                self.rows[0][0] * v[0] + self.rows[0][1] * v[1] + self.rows[0][2] * v[2],
            ),
            clean_signed_zero(
                self.rows[1][0] * v[0] + self.rows[1][1] * v[1] + self.rows[1][2] * v[2],
            ),
            clean_signed_zero(
                self.rows[2][0] * v[0] + self.rows[2][1] * v[1] + self.rows[2][2] * v[2],
            ),
        ]
    }

    pub fn orthogonality_error(&self) -> f64 {
        let gram = self.transpose().multiply(self);
        let id = Self::identity();
        let mut max_err = 0.0_f64;
        for i in 0..3 {
            for j in 0..3 {
                let err = (gram.rows[i][j] - id.rows[i][j]).abs();
                if err > max_err {
                    max_err = err;
                }
            }
        }
        max_err
    }

    pub fn validate_so3(&self, tol: f64) -> Result<So3CheckReport, RotationSpecError> {
        ensure_positive_tolerance(tol)?;
        for row in &self.rows {
            for &val in row {
                ensure_finite(val, "三维旋转矩阵元素")?;
            }
        }
        let max_ortho_error = self.orthogonality_error();
        let det = self.determinant();
        let det_error = (det - 1.0).abs();
        let passed = max_ortho_error <= tol && det_error <= tol;
        Ok(So3CheckReport {
            max_orthogonality_error: max_ortho_error,
            determinant: det,
            det_error,
            tolerance: tol,
            passed,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct So3CheckReport {
    pub max_orthogonality_error: f64,
    pub determinant: f64,
    pub det_error: f64,
    pub tolerance: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DenseMatrix {
    pub dim: usize,
    pub data: Vec<f64>,
}

impl DenseMatrix {
    pub fn zeros(dim: usize) -> Result<Self, RotationSpecError> {
        if dim == 0 || dim > MAX_HOA_CHANNELS {
            return Err(RotationSpecError::DimensionOutOfRange {
                dim,
                max_dim: MAX_HOA_CHANNELS,
            });
        }
        Ok(Self {
            dim,
            data: vec![0.0_f64; dim * dim],
        })
    }

    pub fn identity(dim: usize) -> Result<Self, RotationSpecError> {
        let mut mat = Self::zeros(dim)?;
        for i in 0..dim {
            mat.data[i * dim + i] = 1.0;
        }
        Ok(mat)
    }

    pub fn from_vec(dim: usize, data: Vec<f64>) -> Result<Self, RotationSpecError> {
        if dim == 0 || dim > MAX_HOA_CHANNELS {
            return Err(RotationSpecError::DimensionOutOfRange {
                dim,
                max_dim: MAX_HOA_CHANNELS,
            });
        }
        let expected = dim * dim;
        if data.len() != expected {
            return Err(RotationSpecError::MatrixLengthMismatch {
                expected,
                actual: data.len(),
            });
        }
        for &val in &data {
            ensure_finite(val, "高阶旋转矩阵元素")?;
        }
        Ok(Self { dim, data })
    }

    pub fn get(&self, row: usize, col: usize) -> Result<f64, RotationSpecError> {
        if row >= self.dim || col >= self.dim {
            return Err(RotationSpecError::IndexOutOfBounds {
                row,
                col,
                dim: self.dim,
            });
        }
        Ok(self.data[row * self.dim + col])
    }

    pub fn set(&mut self, row: usize, col: usize, val: f64) -> Result<(), RotationSpecError> {
        if row >= self.dim || col >= self.dim {
            return Err(RotationSpecError::IndexOutOfBounds {
                row,
                col,
                dim: self.dim,
            });
        }
        ensure_finite(val, "高阶旋转矩阵元素")?;
        self.data[row * self.dim + col] = clean_signed_zero(val);
        Ok(())
    }

    pub fn transpose(&self) -> Result<Self, RotationSpecError> {
        let mut out = Self::zeros(self.dim)?;
        for i in 0..self.dim {
            for j in 0..self.dim {
                out.data[j * self.dim + i] = clean_signed_zero(self.data[i * self.dim + j]);
            }
        }
        Ok(out)
    }

    pub fn multiply(&self, rhs: &Self) -> Result<Self, RotationSpecError> {
        if self.dim != rhs.dim {
            return Err(RotationSpecError::DimensionMismatch {
                left: self.dim,
                right: rhs.dim,
            });
        }
        let n = self.dim;
        let mut out = Self::zeros(n)?;
        for i in 0..n {
            for j in 0..n {
                let mut sum = 0.0_f64;
                for k in 0..n {
                    sum += self.data[i * n + k] * rhs.data[k * n + j];
                }
                out.data[i * n + j] = clean_signed_zero(sum);
            }
        }
        Ok(out)
    }

    pub fn max_abs_diff(&self, rhs: &Self) -> Result<f64, RotationSpecError> {
        if self.dim != rhs.dim {
            return Err(RotationSpecError::DimensionMismatch {
                left: self.dim,
                right: rhs.dim,
            });
        }
        let mut max_err = 0.0_f64;
        for (a, b) in self.data.iter().zip(rhs.data.iter()) {
            let err = (a - b).abs();
            if err > max_err {
                max_err = err;
            }
        }
        Ok(max_err)
    }

    pub fn frobenius_diff(&self, rhs: &Self) -> Result<f64, RotationSpecError> {
        if self.dim != rhs.dim {
            return Err(RotationSpecError::DimensionMismatch {
                left: self.dim,
                right: rhs.dim,
            });
        }
        let mut sum_sq = 0.0_f64;
        for (a, b) in self.data.iter().zip(rhs.data.iter()) {
            let d = a - b;
            sum_sq += d * d;
        }
        Ok(sum_sq.sqrt())
    }

    pub fn determinant(&self) -> Result<f64, RotationSpecError> {
        let n = self.dim;
        let mut a = self.data.clone();
        let mut sign = 1.0_f64;
        for k in 0..n {
            let mut pivot_row = k;
            let mut pivot_abs = a[k * n + k].abs();
            for i in (k + 1)..n {
                let v = a[i * n + k].abs();
                if v > pivot_abs {
                    pivot_abs = v;
                    pivot_row = i;
                }
            }
            if pivot_abs <= ZERO_TOLERANCE {
                return Ok(0.0);
            }
            if pivot_row != k {
                for j in k..n {
                    a.swap(k * n + j, pivot_row * n + j);
                }
                sign = -sign;
            }
            let pivot = a[k * n + k];
            for i in (k + 1)..n {
                let factor = a[i * n + k] / pivot;
                for j in (k + 1)..n {
                    a[i * n + j] -= factor * a[k * n + j];
                }
            }
        }
        let mut det = sign;
        for k in 0..n {
            det *= a[k * n + k];
        }
        Ok(clean_signed_zero(det))
    }

    pub fn extract_block(&self, start: usize, size: usize) -> Result<Self, RotationSpecError> {
        if size == 0 || start + size > self.dim {
            return Err(RotationSpecError::IndexOutOfBounds {
                row: start + size,
                col: start + size,
                dim: self.dim,
            });
        }
        let mut block = Self::zeros(size)?;
        for i in 0..size {
            for j in 0..size {
                block.data[i * size + j] = self.data[(start + i) * self.dim + (start + j)];
            }
        }
        Ok(block)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockReport {
    pub degree: u8,
    pub start_acn: usize,
    pub size: usize,
    pub max_orthogonality_error: f64,
    pub frobenius_error: f64,
    pub det_error: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrthogonalityReport {
    pub hoa_order: u8,
    pub channel_count: usize,
    pub normalization: NormalizationKind,
    pub max_orthogonality_error: f64,
    pub frobenius_orthogonality_error: f64,
    pub block_leakage_error: f64,
    pub global_energy_preservation_error: f64,
    pub blocks: BTreeMap<u8, BlockReport>,
    pub policy: RotationTolerancePolicy,
    pub passed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotationTolerancePolicy {
    pub max_orthogonality_error: f64,
    pub max_block_leakage_error: f64,
    pub max_det_error: f64,
}

impl RotationTolerancePolicy {
    pub fn strict() -> Self {
        Self {
            max_orthogonality_error: DEFAULT_STRICT_TOLERANCE,
            max_block_leakage_error: DEFAULT_STRICT_TOLERANCE,
            max_det_error: DEFAULT_STRICT_TOLERANCE,
        }
    }

    pub fn realtime_f32_compatible() -> Self {
        Self {
            max_orthogonality_error: DEFAULT_RT_F32_TOLERANCE,
            max_block_leakage_error: DEFAULT_RT_F32_TOLERANCE,
            max_det_error: DEFAULT_RT_F32_TOLERANCE,
        }
    }

    pub fn validate(&self) -> Result<(), RotationSpecError> {
        ensure_positive_tolerance(self.max_orthogonality_error)?;
        ensure_positive_tolerance(self.max_block_leakage_error)?;
        ensure_positive_tolerance(self.max_det_error)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RotationValidationSummary {
    pub passed_cases: usize,
    pub failed_cases: usize,
    pub worst_orthogonality_error: f64,
    pub worst_det_error: f64,
    pub failed_degrees: BTreeSet<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RotationSpecError {
    UnsupportedOrder { order: u8, max_order: u8 },
    InvalidDegreeOrderPair { degree: u8, order: i8 },
    AcnOutOfRange { acn: usize, max_acn: usize },
    DimensionOutOfRange { dim: usize, max_dim: usize },
    DimensionMismatch { left: usize, right: usize },
    MatrixLengthMismatch { expected: usize, actual: usize },
    IndexOutOfBounds { row: usize, col: usize, dim: usize },
    VectorLengthMismatch { expected: usize, actual: usize },
    NonFiniteValue { field: &'static str },
    InvalidTolerance,
    EmptyRotationSweep,
}

impl RotationSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::UnsupportedOrder { .. } => "高阶 Ambisonics 阶数超出支持范围（0 至 7 阶）",
            Self::InvalidDegreeOrderPair { .. } => "球谐阶数与级数不合法（必须满足 |m| <= l）",
            Self::AcnOutOfRange { .. } => "ACN 声道索引超出支持范围（0 至 63）",
            Self::DimensionOutOfRange { .. } => "旋转矩阵维度非法或超过最大通道数上限",
            Self::DimensionMismatch { .. } => "旋转矩阵维度不匹配，无法执行运算",
            Self::MatrixLengthMismatch { .. } => "旋转矩阵元素数量与声明维度平方不一致",
            Self::IndexOutOfBounds { .. } => "矩阵行列索引越界",
            Self::VectorLengthMismatch { .. } => "声场向量长度与旋转矩阵通道数不一致",
            Self::NonFiniteValue { .. } => "输入参数或矩阵元素包含非法数值（NaN 或无穷大）",
            Self::InvalidTolerance => "校验容差必须为有限正数",
            Self::EmptyRotationSweep => "欧拉角扫描列表不能为空",
        }
    }
}

impl core::fmt::Display for RotationSpecError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl std::error::Error for RotationSpecError {}

pub fn channel_count_for_order(hoa_order: u8) -> Result<usize, RotationSpecError> {
    if hoa_order > MAX_HOA_ORDER {
        return Err(RotationSpecError::UnsupportedOrder {
            order: hoa_order,
            max_order: MAX_HOA_ORDER,
        });
    }
    let n = usize::from(hoa_order) + 1;
    Ok(n * n)
}

pub fn lm_to_acn(degree: u8, order: i8) -> Result<usize, RotationSpecError> {
    if degree > MAX_HOA_ORDER {
        return Err(RotationSpecError::UnsupportedOrder {
            order: degree,
            max_order: MAX_HOA_ORDER,
        });
    }
    let l = i16::from(degree);
    let m = i16::from(order);
    if m.abs() > l {
        return Err(RotationSpecError::InvalidDegreeOrderPair { degree, order });
    }
    let acn = l * l + l + m;
    Ok(
        usize::try_from(acn).map_err(|_| RotationSpecError::AcnOutOfRange {
            acn: 0,
            max_acn: MAX_HOA_CHANNELS - 1,
        })?,
    )
}

pub fn acn_to_lm(acn: usize) -> Result<(u8, i8), RotationSpecError> {
    if acn >= MAX_HOA_CHANNELS {
        return Err(RotationSpecError::AcnOutOfRange {
            acn,
            max_acn: MAX_HOA_CHANNELS - 1,
        });
    }
    let mut l = 0_usize;
    while (l + 1) * (l + 1) <= acn {
        l += 1;
    }
    let m = (acn as isize) - ((l * l + l) as isize);
    let degree = u8::try_from(l).map_err(|_| RotationSpecError::UnsupportedOrder {
        order: MAX_HOA_ORDER,
        max_order: MAX_HOA_ORDER,
    })?;
    let order = i8::try_from(m)
        .map_err(|_| RotationSpecError::InvalidDegreeOrderPair { degree, order: 0 })?;
    Ok((degree, order))
}

pub fn sn3d_normalization_factor(degree: u8, order: i8) -> Result<f64, RotationSpecError> {
    let _ = lm_to_acn(degree, order)?;
    let l = usize::from(degree);
    let m_abs = usize::from(order.unsigned_abs());
    let delta_zero = if m_abs == 0 { 1.0_f64 } else { 0.0_f64 };
    let num = factorial(l - m_abs);
    let den = factorial(l + m_abs);
    Ok(((2.0 - delta_zero) * (num / den)).sqrt())
}

pub fn n3d_normalization_factor(degree: u8, order: i8) -> Result<f64, RotationSpecError> {
    let sn3d = sn3d_normalization_factor(degree, order)?;
    let scale = (f64::from(degree) * 2.0 + 1.0).sqrt();
    Ok(sn3d * scale)
}

pub fn n3d_to_sn3d_scale(degree: u8) -> Result<f64, RotationSpecError> {
    if degree > MAX_HOA_ORDER {
        return Err(RotationSpecError::UnsupportedOrder {
            order: degree,
            max_order: MAX_HOA_ORDER,
        });
    }
    Ok(1.0 / (f64::from(degree) * 2.0 + 1.0).sqrt())
}

pub fn sn3d_to_n3d_scale(degree: u8) -> Result<f64, RotationSpecError> {
    if degree > MAX_HOA_ORDER {
        return Err(RotationSpecError::UnsupportedOrder {
            order: degree,
            max_order: MAX_HOA_ORDER,
        });
    }
    Ok((f64::from(degree) * 2.0 + 1.0).sqrt())
}

pub fn build_channel_table(
    hoa_order: u8,
) -> Result<BTreeMap<usize, AcnChannelSpec>, RotationSpecError> {
    let count = channel_count_for_order(hoa_order)?;
    let mut table = BTreeMap::new();
    for acn in 0..count {
        let (degree, order) = acn_to_lm(acn)?;
        let sn3d_norm_factor = sn3d_normalization_factor(degree, order)?;
        let n3d_norm_factor = n3d_normalization_factor(degree, order)?;
        table.insert(
            acn,
            AcnChannelSpec {
                acn,
                degree,
                order,
                sn3d_norm_factor,
                n3d_norm_factor,
            },
        );
    }
    Ok(table)
}

pub fn build_hoa_rotation_matrix(
    rot: EulerRotationDeg,
    hoa_order: u8,
) -> Result<DenseMatrix, RotationSpecError> {
    let base = Matrix3::from_euler(rot)?;
    build_hoa_rotation_from_so3(&base, hoa_order)
}

pub fn build_hoa_rotation_from_so3(
    base: &Matrix3,
    hoa_order: u8,
) -> Result<DenseMatrix, RotationSpecError> {
    let dim = channel_count_for_order(hoa_order)?;
    let mut full = DenseMatrix::identity(dim)?;
    if hoa_order == 0 {
        return Ok(full);
    }
    let mut prev_block = DenseMatrix::zeros(3)?;
    for m in -1_i8..=1_i8 {
        for n in -1_i8..=1_i8 {
            let val = r1_entry(base, m, n);
            prev_block.set((m + 1) as usize, (n + 1) as usize, val)?;
            full.set((1 + 1 + m) as usize, (1 + 1 + n) as usize, val)?;
        }
    }
    for l in 2_i32..=i32::from(hoa_order) {
        let size = (2 * l + 1) as usize;
        let offset = (l * l) as usize;
        let mut cur_block = DenseMatrix::zeros(size)?;
        for m in -l..=l {
            for n in -l..=l {
                let (u, v, w) = ivanic_coefficients(l, m, n);
                let mut val = 0.0_f64;
                if u != 0.0 {
                    val += u * p_term(base, &prev_block, 0, l, m, n);
                }
                if v != 0.0 {
                    val += v * v_term(base, &prev_block, l, m, n);
                }
                if w != 0.0 {
                    val += w * w_term(base, &prev_block, l, m, n);
                }
                let r_idx = (m + l) as usize;
                let c_idx = (n + l) as usize;
                cur_block.set(r_idx, c_idx, val)?;
                full.set(offset + r_idx, offset + c_idx, val)?;
            }
        }
        prev_block = cur_block;
    }
    Ok(full)
}

pub fn apply_hoa_rotation(mat: &DenseMatrix, input: &[f64]) -> Result<Vec<f64>, RotationSpecError> {
    if input.len() != mat.dim {
        return Err(RotationSpecError::VectorLengthMismatch {
            expected: mat.dim,
            actual: input.len(),
        });
    }
    for &x in input {
        ensure_finite(x, "声场输入分量")?;
    }
    let mut output = vec![0.0_f64; mat.dim];
    for i in 0..mat.dim {
        let mut sum = 0.0_f64;
        for j in 0..mat.dim {
            sum += mat.data[i * mat.dim + j] * input[j];
        }
        output[i] = clean_signed_zero(sum);
    }
    Ok(output)
}

pub fn validate_rotation_matrix(
    mat: &DenseMatrix,
    hoa_order: u8,
    normalization: NormalizationKind,
    policy: RotationTolerancePolicy,
) -> Result<OrthogonalityReport, RotationSpecError> {
    policy.validate()?;
    let expected_dim = channel_count_for_order(hoa_order)?;
    if mat.dim != expected_dim {
        return Err(RotationSpecError::DimensionMismatch {
            left: mat.dim,
            right: expected_dim,
        });
    }
    for &v in &mat.data {
        ensure_finite(v, "高阶旋转矩阵元素")?;
    }
    let transpose = mat.transpose()?;
    let gram = transpose.multiply(mat)?;
    let id = DenseMatrix::identity(expected_dim)?;
    let max_orthogonality_error = gram.max_abs_diff(&id)?;
    let frobenius_orthogonality_error = gram.frobenius_diff(&id)?;

    let mut block_leakage_error = 0.0_f64;
    for i in 0..expected_dim {
        let (li, _) = acn_to_lm(i)?;
        for j in 0..expected_dim {
            let (lj, _) = acn_to_lm(j)?;
            if li != lj {
                let leak = mat.data[i * expected_dim + j].abs();
                if leak > block_leakage_error {
                    block_leakage_error = leak;
                }
            }
        }
    }

    let mut global_energy_preservation_error = 0.0_f64;
    let mut probe = vec![0.0_f64; expected_dim];
    for ch in 0..expected_dim {
        probe[ch] = 1.0;
        let rotated = apply_hoa_rotation(mat, &probe)?;
        let energy: f64 = rotated.iter().map(|x| x * x).sum();
        let err = (energy - 1.0).abs();
        if err > global_energy_preservation_error {
            global_energy_preservation_error = err;
        }
        probe[ch] = 0.0;
    }

    let mut blocks = BTreeMap::new();
    let mut all_blocks_passed = true;
    for degree in 0..=hoa_order {
        let l = usize::from(degree);
        let start_acn = l * l;
        let size = 2 * l + 1;
        let block = mat.extract_block(start_acn, size)?;
        let bt = block.transpose()?;
        let bg = bt.multiply(&block)?;
        let bid = DenseMatrix::identity(size)?;
        let b_max_err = bg.max_abs_diff(&bid)?;
        let b_frob_err = bg.frobenius_diff(&bid)?;
        let det = block.determinant()?;
        let det_error = (det - 1.0).abs();
        let passed =
            b_max_err <= policy.max_orthogonality_error && det_error <= policy.max_det_error;
        if !passed {
            all_blocks_passed = false;
        }
        blocks.insert(
            degree,
            BlockReport {
                degree,
                start_acn,
                size,
                max_orthogonality_error: b_max_err,
                frobenius_error: b_frob_err,
                det_error,
                passed,
            },
        );
    }

    let passed = all_blocks_passed
        && max_orthogonality_error <= policy.max_orthogonality_error
        && block_leakage_error <= policy.max_block_leakage_error;

    Ok(OrthogonalityReport {
        hoa_order,
        channel_count: expected_dim,
        normalization,
        max_orthogonality_error,
        frobenius_orthogonality_error,
        block_leakage_error,
        global_energy_preservation_error,
        blocks,
        policy,
        passed,
    })
}

pub fn validate_group_composition(
    first: &DenseMatrix,
    second: &DenseMatrix,
    composed: &DenseMatrix,
    tol: f64,
) -> Result<f64, RotationSpecError> {
    ensure_positive_tolerance(tol)?;
    let product = second.multiply(first)?;
    let err = product.max_abs_diff(composed)?;
    Ok(err)
}

pub fn validate_inverse_roundtrip(
    forward: &DenseMatrix,
    inverse: &DenseMatrix,
    tol: f64,
) -> Result<f64, RotationSpecError> {
    ensure_positive_tolerance(tol)?;
    let product = forward.multiply(inverse)?;
    let id = DenseMatrix::identity(forward.dim)?;
    let err = product.max_abs_diff(&id)?;
    Ok(err)
}

pub fn validate_zero_degree_invariance(
    mat: &DenseMatrix,
    tol: f64,
) -> Result<f64, RotationSpecError> {
    ensure_positive_tolerance(tol)?;
    if mat.dim == 0 {
        return Err(RotationSpecError::DimensionOutOfRange {
            dim: 0,
            max_dim: MAX_HOA_CHANNELS,
        });
    }
    let w_entry = mat.get(0, 0)?;
    Ok((w_entry - 1.0).abs())
}

pub fn audit_euler_sweep(
    hoa_order: u8,
    rotations: &[EulerRotationDeg],
    policy: RotationTolerancePolicy,
) -> Result<RotationValidationSummary, RotationSpecError> {
    policy.validate()?;
    if rotations.is_empty() {
        return Err(RotationSpecError::EmptyRotationSweep);
    }
    let mut passed_cases = 0_usize;
    let mut failed_cases = 0_usize;
    let mut worst_orthogonality_error = 0.0_f64;
    let mut worst_det_error = 0.0_f64;
    let mut failed_degrees = BTreeSet::new();

    for &rot in rotations {
        let mat = build_hoa_rotation_matrix(rot, hoa_order)?;
        let report = validate_rotation_matrix(&mat, hoa_order, NormalizationKind::Sn3d, policy)?;
        if report.max_orthogonality_error > worst_orthogonality_error {
            worst_orthogonality_error = report.max_orthogonality_error;
        }
        for (&deg, block) in &report.blocks {
            if block.det_error > worst_det_error {
                worst_det_error = block.det_error;
            }
            if !block.passed {
                failed_degrees.insert(deg);
            }
        }
        if report.passed {
            passed_cases += 1;
        } else {
            failed_cases += 1;
        }
    }

    Ok(RotationValidationSummary {
        passed_cases,
        failed_cases,
        worst_orthogonality_error,
        worst_det_error,
        failed_degrees,
    })
}

fn rot_x(rad: f64) -> Matrix3 {
    let (s, c) = rad.sin_cos();
    Matrix3 {
        rows: [
            [1.0, 0.0, 0.0],
            [0.0, clean_signed_zero(c), clean_signed_zero(-s)],
            [0.0, clean_signed_zero(s), clean_signed_zero(c)],
        ],
    }
}

fn rot_y(rad: f64) -> Matrix3 {
    let (s, c) = rad.sin_cos();
    Matrix3 {
        rows: [
            [clean_signed_zero(c), 0.0, clean_signed_zero(s)],
            [0.0, 1.0, 0.0],
            [clean_signed_zero(-s), 0.0, clean_signed_zero(c)],
        ],
    }
}

fn rot_z(rad: f64) -> Matrix3 {
    let (s, c) = rad.sin_cos();
    Matrix3 {
        rows: [
            [clean_signed_zero(c), clean_signed_zero(-s), 0.0],
            [clean_signed_zero(s), clean_signed_zero(c), 0.0],
            [0.0, 0.0, 1.0],
        ],
    }
}

fn axis_index(sh_order: i8) -> usize {
    match sh_order {
        -1 => 1,
        0 => 2,
        1 => 0,
        _ => 0,
    }
}

fn r1_entry(base: &Matrix3, m: i8, n: i8) -> f64 {
    base.rows[axis_index(m)][axis_index(n)]
}

fn prev_entry(prev: &DenseMatrix, l_prev: i32, m: i32, n: i32) -> f64 {
    if m.abs() > l_prev || n.abs() > l_prev {
        return 0.0;
    }
    let r = (m + l_prev) as usize;
    let c = (n + l_prev) as usize;
    prev.data[r * prev.dim + c]
}

fn p_term(base: &Matrix3, prev: &DenseMatrix, i: i8, l: i32, a: i32, b: i32) -> f64 {
    let l_prev = l - 1;
    if b == l {
        r1_entry(base, i, 1) * prev_entry(prev, l_prev, a, l_prev)
            - r1_entry(base, i, -1) * prev_entry(prev, l_prev, a, -l_prev)
    } else if b == -l {
        r1_entry(base, i, 1) * prev_entry(prev, l_prev, a, -l_prev)
            + r1_entry(base, i, -1) * prev_entry(prev, l_prev, a, l_prev)
    } else {
        r1_entry(base, i, 0) * prev_entry(prev, l_prev, a, b)
    }
}

fn v_term(base: &Matrix3, prev: &DenseMatrix, l: i32, m: i32, n: i32) -> f64 {
    if m == 0 {
        p_term(base, prev, 1, l, 1, n) + p_term(base, prev, -1, l, -1, n)
    } else if m > 0 {
        if m == 1 {
            core::f64::consts::SQRT_2 * p_term(base, prev, 1, l, 0, n)
        } else {
            p_term(base, prev, 1, l, m - 1, n) - p_term(base, prev, -1, l, -(m - 1), n)
        }
    } else if m == -1 {
        core::f64::consts::SQRT_2 * p_term(base, prev, -1, l, 0, n)
    } else {
        p_term(base, prev, 1, l, m + 1, n) + p_term(base, prev, -1, l, -(m + 1), n)
    }
}

fn w_term(base: &Matrix3, prev: &DenseMatrix, l: i32, m: i32, n: i32) -> f64 {
    if m > 0 {
        p_term(base, prev, 1, l, m + 1, n) + p_term(base, prev, -1, l, -(m + 1), n)
    } else if m < 0 {
        p_term(base, prev, 1, l, m - 1, n) - p_term(base, prev, -1, l, -(m - 1), n)
    } else {
        0.0
    }
}

fn ivanic_coefficients(l: i32, m: i32, n: i32) -> (f64, f64, f64) {
    let delta_zero = if m == 0 { 1.0_f64 } else { 0.0_f64 };
    let denom = if n.abs() == l {
        ((2 * l) * (2 * l - 1)) as f64
    } else {
        ((l + n) * (l - n)) as f64
    };
    let abs_m = m.abs();
    let u = (((l + m) * (l - m)) as f64 / denom).sqrt();
    let v = 0.5
        * (((1.0 + delta_zero) * (((l + abs_m - 1) * (l + abs_m)) as f64)) / denom).sqrt()
        * (1.0 - 2.0 * delta_zero);
    let w = -0.5 * ((((l - abs_m - 1) * (l - abs_m)) as f64) / denom).sqrt() * (1.0 - delta_zero);
    (u, v, w)
}

fn factorial(n: usize) -> f64 {
    let mut acc = 1.0_f64;
    for i in 2..=n {
        acc *= i as f64;
    }
    acc
}

fn clean_signed_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

fn ensure_finite(v: f64, field: &'static str) -> Result<(), RotationSpecError> {
    if !v.is_finite() {
        return Err(RotationSpecError::NonFiniteValue { field });
    }
    Ok(())
}

fn ensure_positive_tolerance(tol: f64) -> Result<(), RotationSpecError> {
    if !tol.is_finite() || tol <= 0.0 {
        return Err(RotationSpecError::InvalidTolerance);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
