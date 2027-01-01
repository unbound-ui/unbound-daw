use std::f64::consts::FRAC_PI_2;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmbisonicsOrder {
    Order1,
    Order2,
    Order3,
}

impl AmbisonicsOrder {
    pub fn degree(self) -> usize {
        match self {
            Self::Order1 => 1,
            Self::Order2 => 2,
            Self::Order3 => 3,
        }
    }

    pub fn channel_count(self) -> usize {
        let l = self.degree() + 1;
        l * l
    }

    pub fn from_degree(order: u8) -> Result<Self, HoaRotationSpecError> {
        match order {
            1 => Ok(Self::Order1),
            2 => Ok(Self::Order2),
            3 => Ok(Self::Order3),
            other => Err(HoaRotationSpecError::InvalidOrderValue { order: other }),
        }
    }

    pub fn acn_index(degree: usize, harmonic: isize) -> Option<usize> {
        let l = degree as isize;
        if harmonic < -l || harmonic > l {
            return None;
        }
        Some((l * l + l + harmonic) as usize)
    }

    pub fn acn_to_degree_harmonic(acn: usize) -> (usize, isize) {
        let l = (acn as f64).sqrt().floor() as usize;
        let m = acn as isize - (l * l + l) as isize;
        (l, m)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RotationOrder {
    Zyx,
    Zxy,
    Yxz,
    Yzx,
    Xyz,
    Xzy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalDirection {
    pub azimuth_rad: f64,
    pub elevation_rad: f64,
}

impl SphericalDirection {
    pub fn new(azimuth_rad: f64, elevation_rad: f64) -> Result<Self, HoaRotationSpecError> {
        if !azimuth_rad.is_finite() || !elevation_rad.is_finite() {
            return Err(HoaRotationSpecError::NonFiniteDirection {
                azimuth_rad,
                elevation_rad,
            });
        }
        if !(-FRAC_PI_2 - 1e-12..=FRAC_PI_2 + 1e-12).contains(&elevation_rad) {
            return Err(HoaRotationSpecError::ElevationOutOfRange { elevation_rad });
        }
        let clamped_elevation = elevation_rad.clamp(-FRAC_PI_2, FRAC_PI_2);
        Ok(Self {
            azimuth_rad,
            elevation_rad: clamped_elevation,
        })
    }

    pub fn to_cartesian(self) -> Result<[f64; 3], HoaRotationSpecError> {
        let validated = Self::new(self.azimuth_rad, self.elevation_rad)?;
        let cos_el = validated.elevation_rad.cos();
        let x = cos_el * validated.azimuth_rad.cos();
        let y = cos_el * validated.azimuth_rad.sin();
        let z = validated.elevation_rad.sin();
        Ok([x, y, z])
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAngles {
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
    pub order: RotationOrder,
}

impl EulerAngles {
    pub fn new(
        yaw_rad: f64,
        pitch_rad: f64,
        roll_rad: f64,
        order: RotationOrder,
    ) -> Result<Self, HoaRotationSpecError> {
        if !yaw_rad.is_finite() || !pitch_rad.is_finite() || !roll_rad.is_finite() {
            return Err(HoaRotationSpecError::NonFiniteEulerAngles {
                yaw_rad,
                pitch_rad,
                roll_rad,
            });
        }
        Ok(Self {
            yaw_rad,
            pitch_rad,
            roll_rad,
            order,
        })
    }

    pub fn to_rotation_matrix_3x3(self) -> Result<[[f64; 3]; 3], HoaRotationSpecError> {
        let validated = Self::new(self.yaw_rad, self.pitch_rad, self.roll_rad, self.order)?;
        let rz = rotation_z(validated.yaw_rad);
        let ry = rotation_y(validated.pitch_rad);
        let rx = rotation_x(validated.roll_rad);
        let combined = match validated.order {
            RotationOrder::Zyx => mul_3x3(mul_3x3(rz, ry), rx),
            RotationOrder::Zxy => mul_3x3(mul_3x3(rz, rx), ry),
            RotationOrder::Yxz => mul_3x3(mul_3x3(ry, rx), rz),
            RotationOrder::Yzx => mul_3x3(mul_3x3(ry, rz), rx),
            RotationOrder::Xyz => mul_3x3(mul_3x3(rx, ry), rz),
            RotationOrder::Xzy => mul_3x3(mul_3x3(rx, rz), ry),
        };
        Ok(combined)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoaRotationMatrix {
    order: AmbisonicsOrder,
    dimension: usize,
    data: Vec<f64>,
}

impl HoaRotationMatrix {
    pub fn identity(order: AmbisonicsOrder) -> Self {
        let dim = order.channel_count();
        let mut data = vec![0.0; dim * dim];
        for i in 0..dim {
            data[i * dim + i] = 1.0;
        }
        Self {
            order,
            dimension: dim,
            data,
        }
    }

    pub fn from_raw(order: AmbisonicsOrder, data: Vec<f64>) -> Result<Self, HoaRotationSpecError> {
        let dim = order.channel_count();
        let expected = dim * dim;
        if data.len() != expected {
            return Err(HoaRotationSpecError::MatrixDimensionMismatch {
                expected,
                actual: data.len(),
            });
        }
        for (idx, &value) in data.iter().enumerate() {
            if !value.is_finite() {
                return Err(HoaRotationSpecError::NonFiniteMatrixElement {
                    row: idx / dim,
                    col: idx % dim,
                    value,
                });
            }
        }
        Ok(Self {
            order,
            dimension: dim,
            data,
        })
    }

    pub fn from_euler(
        order: AmbisonicsOrder,
        angles: EulerAngles,
    ) -> Result<Self, HoaRotationSpecError> {
        let r3 = angles.to_rotation_matrix_3x3()?;
        Self::from_rotation_matrix_3x3(order, r3)
    }

    pub fn from_rotation_matrix_3x3(
        order: AmbisonicsOrder,
        r3: [[f64; 3]; 3],
    ) -> Result<Self, HoaRotationSpecError> {
        for (row_idx, row) in r3.iter().enumerate() {
            for (col_idx, &value) in row.iter().enumerate() {
                if !value.is_finite() {
                    return Err(HoaRotationSpecError::NonFiniteMatrixElement {
                        row: row_idx,
                        col: col_idx,
                        value,
                    });
                }
            }
        }
        let max_degree = order.degree();
        let dim = order.channel_count();
        let mut data = vec![0.0; dim * dim];
        let mut blocks: Vec<Vec<f64>> = Vec::with_capacity(max_degree + 1);
        blocks.push(vec![1.0]);
        let r1 = permute_xyz_to_yzx(r3);
        blocks.push(r1);
        for degree in 2..=max_degree {
            let prev = &blocks[degree - 1];
            let block_r1 = &blocks[1];
            let next = compute_ivanic_ruedenberg_block(degree, block_r1, prev);
            blocks.push(next);
        }
        for (degree, block) in blocks.iter().enumerate() {
            let size = 2 * degree + 1;
            let offset = degree * degree;
            for r in 0..size {
                for c in 0..size {
                    data[(offset + r) * dim + (offset + c)] = block[r * size + c];
                }
            }
        }
        Ok(Self {
            order,
            dimension: dim,
            data,
        })
    }

    pub fn order(&self) -> AmbisonicsOrder {
        self.order
    }

    pub fn dimension(&self) -> usize {
        self.dimension
    }

    pub fn get(&self, row: usize, col: usize) -> Option<f64> {
        if row >= self.dimension || col >= self.dimension {
            return None;
        }
        Some(self.data[row * self.dimension + col])
    }

    pub fn transpose(&self) -> Self {
        let dim = self.dimension;
        let mut out = vec![0.0; dim * dim];
        for r in 0..dim {
            for c in 0..dim {
                out[c * dim + r] = self.data[r * dim + c];
            }
        }
        Self {
            order: self.order,
            dimension: dim,
            data: out,
        }
    }

    pub fn multiply(&self, other: &Self) -> Result<Self, HoaRotationSpecError> {
        if self.dimension != other.dimension {
            return Err(HoaRotationSpecError::MatrixDimensionMismatch {
                expected: self.dimension * self.dimension,
                actual: other.dimension * other.dimension,
            });
        }
        let dim = self.dimension;
        let mut out = vec![0.0; dim * dim];
        for r in 0..dim {
            for c in 0..dim {
                let mut sum = 0.0;
                for k in 0..dim {
                    sum += self.data[r * dim + k] * other.data[k * dim + c];
                }
                out[r * dim + c] = sum;
            }
        }
        Ok(Self {
            order: self.order,
            dimension: dim,
            data: out,
        })
    }

    pub fn rotate_vector(&self, input: &[f64]) -> Result<Vec<f64>, HoaRotationSpecError> {
        if input.len() != self.dimension {
            return Err(HoaRotationSpecError::ChannelCountMismatch {
                expected: self.dimension,
                actual: input.len(),
            });
        }
        validate_vector_finite(input)?;
        let dim = self.dimension;
        let mut output = vec![0.0; dim];
        for (r, out_val) in output.iter_mut().enumerate() {
            let mut sum = 0.0;
            for (c, &in_val) in input.iter().enumerate() {
                sum += self.data[r * dim + c] * in_val;
            }
            *out_val = sum;
        }
        Ok(output)
    }

    pub fn orthogonality_residual(&self) -> f64 {
        let dim = self.dimension;
        let mut max_err = 0.0_f64;
        for r in 0..dim {
            for c in 0..dim {
                let mut dot = 0.0;
                for k in 0..dim {
                    dot += self.data[r * dim + k] * self.data[c * dim + k];
                }
                let expected = if r == c { 1.0 } else { 0.0 };
                let err = (dot - expected).abs();
                if err > max_err {
                    max_err = err;
                }
            }
        }
        max_err
    }

    pub fn validate_orthogonality(&self, tolerance: f64) -> Result<f64, HoaRotationSpecError> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return Err(HoaRotationSpecError::NonOrthogonalMatrix {
                residual: f64::INFINITY,
                tolerance,
            });
        }
        let residual = self.orthogonality_residual();
        if residual > tolerance {
            return Err(HoaRotationSpecError::NonOrthogonalMatrix {
                residual,
                tolerance,
            });
        }
        Ok(residual)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum HoaRotationSpecError {
    NonFiniteDirection {
        azimuth_rad: f64,
        elevation_rad: f64,
    },
    ElevationOutOfRange {
        elevation_rad: f64,
    },
    NonFiniteEulerAngles {
        yaw_rad: f64,
        pitch_rad: f64,
        roll_rad: f64,
    },
    InvalidOrderValue {
        order: u8,
    },
    ChannelCountMismatch {
        expected: usize,
        actual: usize,
    },
    NonFiniteVectorElement {
        index: usize,
        value: f64,
    },
    MatrixDimensionMismatch {
        expected: usize,
        actual: usize,
    },
    NonFiniteMatrixElement {
        row: usize,
        col: usize,
        value: f64,
    },
    NonOrthogonalMatrix {
        residual: f64,
        tolerance: f64,
    },
    EnergyConservationViolated {
        error: f64,
        tolerance: f64,
    },
}

impl fmt::Display for HoaRotationSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteDirection {
                azimuth_rad,
                elevation_rad,
            } => write!(
                f,
                "球面方向角包含非有限数值：方位角={azimuth_rad}，仰角={elevation_rad}"
            ),
            Self::ElevationOutOfRange { elevation_rad } => {
                write!(f, "仰角超出合法范围 [-pi/2, pi/2]：{elevation_rad}")
            }
            Self::NonFiniteEulerAngles {
                yaw_rad,
                pitch_rad,
                roll_rad,
            } => write!(
                f,
                "欧拉角包含非有限数值：偏航={yaw_rad}，俯仰={pitch_rad}，横滚={roll_rad}"
            ),
            Self::InvalidOrderValue { order } => {
                write!(f, "不支持的 Ambisonics 阶数：{order}（仅支持 1 至 3 阶）")
            }
            Self::ChannelCountMismatch { expected, actual } => {
                write!(f, "ACN 通道数量不匹配：期望 {expected}，实际 {actual}")
            }
            Self::NonFiniteVectorElement { index, value } => {
                write!(f, "球谐向量第 {index} 通道包含非有限数值：{value}")
            }
            Self::MatrixDimensionMismatch { expected, actual } => {
                write!(f, "旋转矩阵元素数量不匹配：期望 {expected}，实际 {actual}")
            }
            Self::NonFiniteMatrixElement { row, col, value } => {
                write!(f, "旋转矩阵第 ({row}, {col}) 项包含非有限数值：{value}")
            }
            Self::NonOrthogonalMatrix {
                residual,
                tolerance,
            } => write!(
                f,
                "旋转矩阵正交性残差超出容差：残差={residual:.3e}，容差={tolerance:.3e}"
            ),
            Self::EnergyConservationViolated { error, tolerance } => write!(
                f,
                "旋转后能量守恒误差超出容差：误差={error:.3e}，容差={tolerance:.3e}"
            ),
        }
    }
}

impl std::error::Error for HoaRotationSpecError {}

pub fn encode_acn_sn3d(
    order: AmbisonicsOrder,
    direction: SphericalDirection,
) -> Result<Vec<f64>, HoaRotationSpecError> {
    let validated = SphericalDirection::new(direction.azimuth_rad, direction.elevation_rad)?;
    let max_degree = order.degree();
    let count = order.channel_count();
    let mut weights = vec![0.0; count];
    let sin_el = validated.elevation_rad.sin();
    let cos_el = validated.elevation_rad.cos();
    for degree in 0..=max_degree {
        for harmonic in -(degree as isize)..=(degree as isize) {
            let abs_m = harmonic.unsigned_abs();
            let norm = sn3d_normalization(degree, abs_m);
            let leg = associated_legendre_no_cs(degree, abs_m, sin_el, cos_el);
            let az_term = if harmonic == 0 {
                1.0
            } else if harmonic > 0 {
                (abs_m as f64 * validated.azimuth_rad).cos()
            } else {
                (abs_m as f64 * validated.azimuth_rad).sin()
            };
            let idx = degree * degree + degree + (harmonic + degree as isize) as usize;
            let acn = idx - degree;
            weights[acn] = norm * leg * az_term;
        }
    }
    Ok(weights)
}

pub fn total_energy_norm(weights: &[f64]) -> Result<f64, HoaRotationSpecError> {
    validate_vector_finite(weights)?;
    let sum_sq: f64 = weights.iter().map(|v| v * v).sum();
    Ok(sum_sq.sqrt())
}

pub fn energy_conservation_error(
    before: &[f64],
    after: &[f64],
) -> Result<f64, HoaRotationSpecError> {
    if before.len() != after.len() {
        return Err(HoaRotationSpecError::ChannelCountMismatch {
            expected: before.len(),
            actual: after.len(),
        });
    }
    let norm_before = total_energy_norm(before)?;
    let norm_after = total_energy_norm(after)?;
    Ok((norm_after - norm_before).abs())
}

pub fn validate_energy_conservation(
    before: &[f64],
    after: &[f64],
    tolerance: f64,
) -> Result<f64, HoaRotationSpecError> {
    let err = energy_conservation_error(before, after)?;
    if !tolerance.is_finite() || tolerance < 0.0 || err > tolerance {
        return Err(HoaRotationSpecError::EnergyConservationViolated {
            error: err,
            tolerance,
        });
    }
    Ok(err)
}

fn validate_vector_finite(values: &[f64]) -> Result<(), HoaRotationSpecError> {
    for (index, &value) in values.iter().enumerate() {
        if !value.is_finite() {
            return Err(HoaRotationSpecError::NonFiniteVectorElement { index, value });
        }
    }
    Ok(())
}

fn factorial(n: usize) -> f64 {
    let mut acc = 1.0;
    for i in 2..=n {
        acc *= i as f64;
    }
    acc
}

fn sn3d_normalization(degree: usize, abs_m: usize) -> f64 {
    let delta = if abs_m == 0 { 1.0 } else { 0.0 };
    let num = (2.0 - delta) * factorial(degree - abs_m);
    let den = factorial(degree + abs_m);
    (num / den).sqrt()
}

fn associated_legendre_no_cs(degree: usize, abs_m: usize, sin_el: f64, cos_el: f64) -> f64 {
    let mut p_mm = 1.0;
    if abs_m > 0 {
        let mut factor = 1.0;
        for _ in 1..=abs_m {
            p_mm *= factor * cos_el;
            factor += 2.0;
        }
    }
    if degree == abs_m {
        return p_mm;
    }
    let mut p_mmp1 = sin_el * (2 * abs_m + 1) as f64 * p_mm;
    if degree == abs_m + 1 {
        return p_mmp1;
    }
    let mut p_ll = 0.0;
    for l in (abs_m + 2)..=degree {
        p_ll = ((2 * l - 1) as f64 * sin_el * p_mmp1 - (l + abs_m - 1) as f64 * p_mm)
            / (l - abs_m) as f64;
        p_mm = p_mmp1;
        p_mmp1 = p_ll;
    }
    p_ll
}

fn rotation_x(angle: f64) -> [[f64; 3]; 3] {
    let (s, c) = angle.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

fn rotation_y(angle: f64) -> [[f64; 3]; 3] {
    let (s, c) = angle.sin_cos();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

fn rotation_z(angle: f64) -> [[f64; 3]; 3] {
    let (s, c) = angle.sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

fn mul_3x3(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
        }
    }
    out
}

fn permute_xyz_to_yzx(r3: [[f64; 3]; 3]) -> Vec<f64> {
    let perm = [1_usize, 2, 0];
    let mut r1 = vec![0.0; 9];
    for r in 0..3 {
        for c in 0..3 {
            r1[r * 3 + c] = r3[perm[r]][perm[c]];
        }
    }
    r1
}

fn centered_index(degree: usize, m: isize) -> usize {
    (m + degree as isize) as usize
}

fn get_block(block: &[f64], degree: usize, m: isize, n: isize) -> f64 {
    let l = degree as isize;
    if m < -l || m > l || n < -l || n > l {
        return 0.0;
    }
    let size = 2 * degree + 1;
    let r = centered_index(degree, m);
    let c = centered_index(degree, n);
    block[r * size + c]
}

fn p_coeff(i: isize, l: usize, a: isize, b: isize, r1: &[f64], prev: &[f64]) -> f64 {
    let li = l as isize;
    if b == li {
        get_block(r1, 1, i, 1) * get_block(prev, l - 1, a, li - 1)
            - get_block(r1, 1, i, -1) * get_block(prev, l - 1, a, -(li - 1))
    } else if b == -li {
        get_block(r1, 1, i, 1) * get_block(prev, l - 1, a, -(li - 1))
            + get_block(r1, 1, i, -1) * get_block(prev, l - 1, a, li - 1)
    } else {
        get_block(r1, 1, i, 0) * get_block(prev, l - 1, a, b)
    }
}

fn u_func(l: usize, m: isize, n: isize, r1: &[f64], prev: &[f64]) -> f64 {
    p_coeff(0, l, m, n, r1, prev)
}

fn v_func(l: usize, m: isize, n: isize, r1: &[f64], prev: &[f64]) -> f64 {
    if m == 0 {
        p_coeff(1, l, 1, n, r1, prev) + p_coeff(-1, l, -1, n, r1, prev)
    } else if m > 0 {
        let d: f64 = if m == 1 { 1.0 } else { 0.0 };
        p_coeff(1, l, m - 1, n, r1, prev) * (1.0 + d).sqrt()
            - p_coeff(-1, l, -(m - 1), n, r1, prev) * (1.0 - d)
    } else {
        let d: f64 = if m == -1 { 1.0 } else { 0.0 };
        p_coeff(1, l, m + 1, n, r1, prev) * (1.0 - d)
            + p_coeff(-1, l, -(m + 1), n, r1, prev) * (1.0 + d).sqrt()
    }
}

fn w_func(l: usize, m: isize, n: isize, r1: &[f64], prev: &[f64]) -> f64 {
    if m == 0 {
        0.0
    } else if m > 0 {
        p_coeff(1, l, m + 1, n, r1, prev) + p_coeff(-1, l, -(m + 1), n, r1, prev)
    } else {
        p_coeff(1, l, m - 1, n, r1, prev) - p_coeff(-1, l, -(m - 1), n, r1, prev)
    }
}

fn compute_ivanic_ruedenberg_block(degree: usize, r1: &[f64], prev: &[f64]) -> Vec<f64> {
    let size = 2 * degree + 1;
    let l = degree as isize;
    let mut out = vec![0.0; size * size];
    for m in -l..=l {
        for n in -l..=l {
            let denom = if n.abs() == l {
                ((2 * l) * (2 * l - 1)) as f64
            } else {
                ((l + n) * (l - n)) as f64
            };
            let delta = if m == 0 { 1.0 } else { 0.0 };
            let abs_m = m.abs();
            let u = (((l + m) * (l - m)) as f64 / denom).sqrt();
            let v = 0.5
                * (((1.0 + delta) * ((l + abs_m - 1) * (l + abs_m)) as f64) / denom).sqrt()
                * (1.0 - 2.0 * delta);
            let w =
                -0.5 * ((((l - abs_m - 1) * (l - abs_m)) as f64) / denom).sqrt() * (1.0 - delta);
            let mut val = 0.0;
            if u != 0.0 {
                val += u * u_func(degree, m, n, r1, prev);
            }
            if v != 0.0 {
                val += v * v_func(degree, m, n, r1, prev);
            }
            if w != 0.0 {
                val += w * w_func(degree, m, n, r1, prev);
            }
            let r = centered_index(degree, m);
            let c = centered_index(degree, n);
            out[r * size + c] = val;
        }
    }
    out
}

#[cfg(test)]
mod tests;
