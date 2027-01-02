use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_HOA_ORDER: usize = 3;
const MAX_HOA_CHANNELS: usize = 16;
const DEFAULT_MAX_ORTHO_ERR: f64 = 1.0e-10;
const DEFAULT_MAX_ENERGY_DRIFT: f64 = 1.0e-10;

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn sanitize_finite(value: f64) -> Option<f64> {
    if value.is_finite() {
        Some(normalize_zero(value))
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HoaOrder {
    First,
    Second,
    Third,
}

impl HoaOrder {
    pub fn from_order(order: usize) -> Result<Self, HoaRotationError> {
        match order {
            1 => Ok(Self::First),
            2 => Ok(Self::Second),
            3 => Ok(Self::Third),
            other => Err(HoaRotationError::InvalidOrder { order: other }),
        }
    }

    pub fn order(self) -> usize {
        match self {
            Self::First => 1,
            Self::Second => 2,
            Self::Third => 3,
        }
    }

    pub fn channel_count(self) -> usize {
        let n = self.order() + 1;
        n * n
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AcnChannel {
    pub order: usize,
    pub degree_m: isize,
    pub acn_index: usize,
}

impl AcnChannel {
    pub fn from_acn(acn_index: usize, max_order: HoaOrder) -> Result<Self, HoaRotationError> {
        let limit = max_order.channel_count();
        if acn_index >= limit {
            return Err(HoaRotationError::ChannelCountMismatch {
                expected: limit,
                actual: acn_index + 1,
            });
        }
        let mut l = 0usize;
        while (l + 1) * (l + 1) <= acn_index {
            l += 1;
        }
        let center = l * l + l;
        let degree_m = acn_index as isize - center as isize;
        Ok(Self {
            order: l,
            degree_m,
            acn_index,
        })
    }

    pub fn from_lm(order: usize, degree_m: isize) -> Result<Self, HoaRotationError> {
        if order > MAX_HOA_ORDER {
            return Err(HoaRotationError::InvalidOrder { order });
        }
        let max_m = order as isize;
        if degree_m < -max_m || degree_m > max_m {
            return Err(HoaRotationError::ChannelCountMismatch {
                expected: (2 * order) + 1,
                actual: degree_m.unsigned_abs(),
            });
        }
        let acn_index = (order * order + order) as isize + degree_m;
        Ok(Self {
            order,
            degree_m,
            acn_index: acn_index as usize,
        })
    }

    pub fn all_for_order(order: HoaOrder) -> Vec<Self> {
        let count = order.channel_count();
        let mut out = Vec::with_capacity(count);
        for idx in 0..count {
            if let Ok(ch) = Self::from_acn(idx, order) {
                out.push(ch);
            }
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum HoaRotationError {
    InvalidOrder { order: usize },
    NonFiniteAngle { axis: &'static str },
    NonFiniteSample { channel: usize },
    ChannelCountMismatch { expected: usize, actual: usize },
    InvalidDirectionVector,
    InvalidTolerance { field: &'static str },
    OrderMismatch { left: usize, right: usize },
    InvalidRotationMatrix,
}

impl HoaRotationError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidOrder { .. } => "高阶 Ambisonics 阶数无效，仅支持 1 至 3 阶",
            Self::NonFiniteAngle { .. } => "旋转欧拉角包含非法数值（NaN 或无穷大）",
            Self::NonFiniteSample { .. } => "声场通道采样值包含非法数值（NaN 或无穷大）",
            Self::ChannelCountMismatch { .. } => "声场通道数与目标 HOA 阶数不匹配",
            Self::InvalidDirectionVector => "声源方向向量为零向量或包含非法数值",
            Self::InvalidTolerance { .. } => "校验容差必须为非负有限数值",
            Self::OrderMismatch { .. } => "两个旋转矩阵的 HOA 阶数不一致，无法相乘",
            Self::InvalidRotationMatrix => "输入的三维旋转矩阵包含非法数值或不正交",
        }
    }
}

impl fmt::Display for HoaRotationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for HoaRotationError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoaEulerAnglesRad {
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
}

impl HoaEulerAnglesRad {
    pub fn new(yaw_rad: f64, pitch_rad: f64, roll_rad: f64) -> Result<Self, HoaRotationError> {
        let yaw =
            sanitize_finite(yaw_rad).ok_or(HoaRotationError::NonFiniteAngle { axis: "偏航" })?;
        let pitch = sanitize_finite(pitch_rad)
            .ok_or(HoaRotationError::NonFiniteAngle { axis: "俯仰" })?;
        let roll =
            sanitize_finite(roll_rad).ok_or(HoaRotationError::NonFiniteAngle { axis: "滚转" })?;
        Ok(Self {
            yaw_rad: yaw,
            pitch_rad: pitch,
            roll_rad: roll,
        })
    }

    pub fn from_degrees(
        yaw_deg: f64,
        pitch_deg: f64,
        roll_deg: f64,
    ) -> Result<Self, HoaRotationError> {
        Self::new(
            yaw_deg.to_radians(),
            pitch_deg.to_radians(),
            roll_deg.to_radians(),
        )
    }

    pub fn zero() -> Self {
        Self {
            yaw_rad: 0.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
        }
    }

    pub fn rotation_matrix_3x3(&self) -> [[f64; 3]; 3] {
        let (sy, cy) = self.yaw_rad.sin_cos();
        let (sp, cp) = self.pitch_rad.sin_cos();
        let (sr, cr) = self.roll_rad.sin_cos();
        [
            [
                normalize_zero(cy * cp),
                normalize_zero(cy * sp * sr - sy * cr),
                normalize_zero(cy * sp * cr + sy * sr),
            ],
            [
                normalize_zero(sy * cp),
                normalize_zero(sy * sp * sr + cy * cr),
                normalize_zero(sy * sp * cr - cy * sr),
            ],
            [
                normalize_zero(-sp),
                normalize_zero(cp * sr),
                normalize_zero(cp * cr),
            ],
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoaRotationSpec {
    pub order: HoaOrder,
    pub euler: HoaEulerAnglesRad,
    pub max_orthogonality_error: f64,
    pub max_energy_drift_ratio: f64,
}

impl HoaRotationSpec {
    pub fn default_for_order(order: HoaOrder, euler: HoaEulerAnglesRad) -> Self {
        Self {
            order,
            euler,
            max_orthogonality_error: DEFAULT_MAX_ORTHO_ERR,
            max_energy_drift_ratio: DEFAULT_MAX_ENERGY_DRIFT,
        }
    }

    pub fn validate(&self) -> Result<(), HoaRotationError> {
        let _ = HoaEulerAnglesRad::new(
            self.euler.yaw_rad,
            self.euler.pitch_rad,
            self.euler.roll_rad,
        )?;
        match sanitize_finite(self.max_orthogonality_error) {
            Some(v) if v >= 0.0 => {}
            _ => {
                return Err(HoaRotationError::InvalidTolerance {
                    field: "正交性误差上限",
                });
            }
        }
        match sanitize_finite(self.max_energy_drift_ratio) {
            Some(v) if v >= 0.0 => {}
            _ => {
                return Err(HoaRotationError::InvalidTolerance {
                    field: "能量漂移比例上限",
                });
            }
        }
        Ok(())
    }
}

fn delta_i(a: isize, b: isize) -> f64 {
    if a == b { 1.0 } else { 0.0 }
}

fn m_get(block: &[[f64; 7]; 7], l: usize, a: isize, b: isize) -> f64 {
    let li = l as isize;
    block[(a + li) as usize][(b + li) as usize]
}

fn ir_p(r1: &[[f64; 3]; 3], prev: &[[f64; 7]; 7], l: usize, i: isize, a: isize, b: isize) -> f64 {
    let li = l as isize;
    let r = |x: isize, y: isize| r1[(x + 1) as usize][(y + 1) as usize];
    let prev_l = l - 1;
    if b == li {
        r(i, 1) * m_get(prev, prev_l, a, li - 1) - r(i, -1) * m_get(prev, prev_l, a, -(li - 1))
    } else if b == -li {
        r(i, 1) * m_get(prev, prev_l, a, -(li - 1)) + r(i, -1) * m_get(prev, prev_l, a, li - 1)
    } else {
        r(i, 0) * m_get(prev, prev_l, a, b)
    }
}

fn ir_u(r1: &[[f64; 3]; 3], prev: &[[f64; 7]; 7], l: usize, m: isize, n: isize) -> f64 {
    ir_p(r1, prev, l, 0, m, n)
}

fn ir_v(r1: &[[f64; 3]; 3], prev: &[[f64; 7]; 7], l: usize, m: isize, n: isize) -> f64 {
    if m == 0 {
        ir_p(r1, prev, l, 1, 1, n) + ir_p(r1, prev, l, -1, -1, n)
    } else if m > 0 {
        let d = delta_i(m, 1);
        ir_p(r1, prev, l, 1, m - 1, n) * (1.0 + d).sqrt()
            - ir_p(r1, prev, l, -1, -(m - 1), n) * (1.0 - d)
    } else {
        let d = delta_i(m, -1);
        ir_p(r1, prev, l, 1, m + 1, n) * (1.0 - d)
            + ir_p(r1, prev, l, -1, -(m + 1), n) * (1.0 + d).sqrt()
    }
}

fn ir_w(r1: &[[f64; 3]; 3], prev: &[[f64; 7]; 7], l: usize, m: isize, n: isize) -> f64 {
    if m == 0 {
        0.0
    } else if m > 0 {
        ir_p(r1, prev, l, 1, m + 1, n) + ir_p(r1, prev, l, -1, -(m + 1), n)
    } else {
        ir_p(r1, prev, l, 1, m - 1, n) - ir_p(r1, prev, l, -1, -(m - 1), n)
    }
}

fn compute_next_block(r1: &[[f64; 3]; 3], prev: &[[f64; 7]; 7], l: usize) -> [[f64; 7]; 7] {
    let mut out = [[0.0f64; 7]; 7];
    let li = l as isize;
    for m in -li..=li {
        let d = delta_i(m, 0);
        let am = m.abs();
        for n in -li..=li {
            let denom = if n.abs() == li {
                (2 * li * (2 * li - 1)) as f64
            } else {
                ((li + n) * (li - n)) as f64
            };
            let u = (((li + m) * (li - m)) as f64 / denom).sqrt();
            let v = 0.5
                * (((1.0 + d) * ((li + am - 1) * (li + am)) as f64) / denom).sqrt()
                * (1.0 - 2.0 * d);
            let w = -0.5 * ((((li - am - 1) * (li - am)) as f64) / denom).sqrt() * (1.0 - d);
            let mut val = 0.0;
            if u != 0.0 {
                val += u * ir_u(r1, prev, l, m, n);
            }
            if v != 0.0 {
                val += v * ir_v(r1, prev, l, m, n);
            }
            if w != 0.0 {
                val += w * ir_w(r1, prev, l, m, n);
            }
            out[(m + li) as usize][(n + li) as usize] = normalize_zero(val);
        }
    }
    out
}

fn validate_rotation_3x3(mat: &[[f64; 3]; 3]) -> Result<(), HoaRotationError> {
    for row in mat {
        for &entry in row {
            if !entry.is_finite() {
                return Err(HoaRotationError::InvalidRotationMatrix);
            }
        }
    }
    for i in 0..3 {
        for j in 0..3 {
            let mut dot = 0.0;
            for k in 0..3 {
                dot += mat[k][i] * mat[k][j];
            }
            let expected = if i == j { 1.0 } else { 0.0 };
            if (dot - expected).abs() > 1.0e-6 {
                return Err(HoaRotationError::InvalidRotationMatrix);
            }
        }
    }
    let det = determinant_3x3(mat);
    if (det - 1.0).abs() > 1.0e-6 {
        return Err(HoaRotationError::InvalidRotationMatrix);
    }
    Ok(())
}

fn determinant_3x3(m: &[[f64; 3]; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

fn block_determinant(
    mat: &[[f64; MAX_HOA_CHANNELS]; MAX_HOA_CHANNELS],
    offset: usize,
    size: usize,
) -> f64 {
    let mut a = [[0.0f64; 7]; 7];
    for r in 0..size {
        for c in 0..size {
            a[r][c] = mat[offset + r][offset + c];
        }
    }
    let mut det = 1.0;
    let mut sign = 1.0;
    for i in 0..size {
        let mut pivot_row = i;
        let mut max_val = a[i][i].abs();
        for r in (i + 1)..size {
            let cand = a[r][i].abs();
            if cand > max_val {
                max_val = cand;
                pivot_row = r;
            }
        }
        if max_val < 1.0e-15 {
            return 0.0;
        }
        if pivot_row != i {
            a.swap(i, pivot_row);
            sign = -sign;
        }
        let pivot = a[i][i];
        det *= pivot;
        for r in (i + 1)..size {
            let factor = a[r][i] / pivot;
            for c in i..size {
                a[r][c] -= factor * a[i][c];
            }
        }
    }
    normalize_zero(sign * det)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoaRotationMatrix {
    order: HoaOrder,
    entries: [[f64; MAX_HOA_CHANNELS]; MAX_HOA_CHANNELS],
}

impl HoaRotationMatrix {
    pub fn identity(order: HoaOrder) -> Self {
        let mut entries = [[0.0f64; MAX_HOA_CHANNELS]; MAX_HOA_CHANNELS];
        let count = order.channel_count();
        for (i, row) in entries.iter_mut().enumerate().take(count) {
            row[i] = 1.0;
        }
        Self { order, entries }
    }

    pub fn from_euler(order: HoaOrder, euler: HoaEulerAnglesRad) -> Result<Self, HoaRotationError> {
        let checked = HoaEulerAnglesRad::new(euler.yaw_rad, euler.pitch_rad, euler.roll_rad)?;
        let r = checked.rotation_matrix_3x3();
        Self::from_rotation_3x3(order, r)
    }

    pub fn from_rotation_3x3(
        order: HoaOrder,
        rot: [[f64; 3]; 3],
    ) -> Result<Self, HoaRotationError> {
        validate_rotation_3x3(&rot)?;
        let mut entries = [[0.0f64; MAX_HOA_CHANNELS]; MAX_HOA_CHANNELS];
        entries[0][0] = 1.0;

        let r1 = [
            [
                normalize_zero(rot[1][1]),
                normalize_zero(rot[1][2]),
                normalize_zero(rot[1][0]),
            ],
            [
                normalize_zero(rot[2][1]),
                normalize_zero(rot[2][2]),
                normalize_zero(rot[2][0]),
            ],
            [
                normalize_zero(rot[0][1]),
                normalize_zero(rot[0][2]),
                normalize_zero(rot[0][0]),
            ],
        ];

        for r in 0..3 {
            for c in 0..3 {
                entries[1 + r][1 + c] = r1[r][c];
            }
        }

        let mut prev = [[0.0f64; 7]; 7];
        for r in 0..3 {
            for c in 0..3 {
                prev[r][c] = r1[r][c];
            }
        }

        let target = order.order();
        for l in 2..=target {
            let block = compute_next_block(&r1, &prev, l);
            let offset = l * l;
            let size = 2 * l + 1;
            for r in 0..size {
                for c in 0..size {
                    entries[offset + r][offset + c] = block[r][c];
                }
            }
            prev = block;
        }

        Ok(Self { order, entries })
    }

    pub fn order(&self) -> HoaOrder {
        self.order
    }

    pub fn channel_count(&self) -> usize {
        self.order.channel_count()
    }

    pub fn get(&self, row: usize, col: usize) -> f64 {
        let count = self.channel_count();
        if row < count && col < count {
            self.entries[row][col]
        } else {
            0.0
        }
    }

    pub fn transpose(&self) -> Self {
        let mut entries = [[0.0f64; MAX_HOA_CHANNELS]; MAX_HOA_CHANNELS];
        let count = self.channel_count();
        for r in 0..count {
            for c in 0..count {
                entries[r][c] = normalize_zero(self.entries[c][r]);
            }
        }
        Self {
            order: self.order,
            entries,
        }
    }

    pub fn multiply(&self, rhs: &Self) -> Result<Self, HoaRotationError> {
        if self.order != rhs.order {
            return Err(HoaRotationError::OrderMismatch {
                left: self.order.order(),
                right: rhs.order.order(),
            });
        }
        let mut entries = [[0.0f64; MAX_HOA_CHANNELS]; MAX_HOA_CHANNELS];
        let count = self.channel_count();
        for (r, out_row) in entries.iter_mut().enumerate().take(count) {
            for (c, cell) in out_row.iter_mut().enumerate().take(count) {
                let mut sum = 0.0;
                for k in 0..count {
                    sum += self.entries[r][k] * rhs.entries[k][c];
                }
                *cell = normalize_zero(sum);
            }
        }
        Ok(Self {
            order: self.order,
            entries,
        })
    }

    pub fn rotate_frame(&self, input: &[f64], output: &mut [f64]) -> Result<(), HoaRotationError> {
        let count = self.channel_count();
        if input.len() != count {
            return Err(HoaRotationError::ChannelCountMismatch {
                expected: count,
                actual: input.len(),
            });
        }
        if output.len() != count {
            return Err(HoaRotationError::ChannelCountMismatch {
                expected: count,
                actual: output.len(),
            });
        }
        for (idx, &sample) in input.iter().enumerate() {
            if !sample.is_finite() {
                return Err(HoaRotationError::NonFiniteSample { channel: idx });
            }
        }
        for (r, out_cell) in output.iter_mut().enumerate().take(count) {
            let mut sum = 0.0;
            for (c, &in_cell) in input.iter().enumerate().take(count) {
                sum += self.entries[r][c] * in_cell;
            }
            *out_cell = normalize_zero(sum);
        }
        Ok(())
    }

    pub fn rotate_frame_in_place(&self, frame: &mut [f64]) -> Result<(), HoaRotationError> {
        let count = self.channel_count();
        if frame.len() != count {
            return Err(HoaRotationError::ChannelCountMismatch {
                expected: count,
                actual: frame.len(),
            });
        }
        let mut scratch = [0.0f64; MAX_HOA_CHANNELS];
        scratch[..count].copy_from_slice(frame);
        self.rotate_frame(&scratch[..count], frame)
    }

    pub fn max_orthogonality_error(&self) -> f64 {
        let count = self.channel_count();
        let mut max_err = 0.0f64;
        for r in 0..count {
            for c in 0..count {
                let mut dot = 0.0;
                for k in 0..count {
                    dot += self.entries[k][r] * self.entries[k][c];
                }
                let expected = if r == c { 1.0 } else { 0.0 };
                let err = (dot - expected).abs();
                if err > max_err {
                    max_err = err;
                }
            }
        }
        normalize_zero(max_err)
    }

    pub fn block_determinants(&self) -> [f64; 4] {
        let mut dets = [1.0f64; 4];
        let max_l = self.order.order();
        for (l, det) in dets.iter_mut().enumerate().take(max_l + 1) {
            let offset = l * l;
            let size = 2 * l + 1;
            *det = block_determinant(&self.entries, offset, size);
        }
        dets
    }
}

pub fn encode_direction_sn3d(
    order: HoaOrder,
    direction: [f64; 3],
    output: &mut [f64],
) -> Result<(), HoaRotationError> {
    let count = order.channel_count();
    if output.len() != count {
        return Err(HoaRotationError::ChannelCountMismatch {
            expected: count,
            actual: output.len(),
        });
    }
    if !direction[0].is_finite() || !direction[1].is_finite() || !direction[2].is_finite() {
        return Err(HoaRotationError::InvalidDirectionVector);
    }
    let norm_sq =
        direction[0] * direction[0] + direction[1] * direction[1] + direction[2] * direction[2];
    if norm_sq <= 1.0e-24 || !norm_sq.is_finite() {
        return Err(HoaRotationError::InvalidDirectionVector);
    }
    let inv_norm = 1.0 / norm_sq.sqrt();
    let x = direction[0] * inv_norm;
    let y = direction[1] * inv_norm;
    let z = direction[2] * inv_norm;

    let x2 = x * x;
    let y2 = y * y;
    let z2 = z * z;
    let s3_2 = 3.0f64.sqrt() * 0.5;

    output[0] = 1.0;
    output[1] = normalize_zero(y);
    output[2] = normalize_zero(z);
    output[3] = normalize_zero(x);

    if order.order() >= 2 {
        let s3 = 3.0f64.sqrt();
        output[4] = normalize_zero(s3 * x * y);
        output[5] = normalize_zero(s3 * y * z);
        output[6] = normalize_zero(0.5 * (3.0 * z2 - 1.0));
        output[7] = normalize_zero(s3 * x * z);
        output[8] = normalize_zero(s3_2 * (x2 - y2));
    }

    if order.order() >= 3 {
        let c3_neg3 = (5.0f64 / 8.0).sqrt();
        let c3_neg2 = (15.0f64).sqrt();
        let c3_neg1 = (3.0f64 / 8.0).sqrt();
        let c3_pos1 = (3.0f64 / 8.0).sqrt();
        let c3_pos2 = (15.0f64).sqrt() * 0.5;
        let c3_pos3 = (5.0f64 / 8.0).sqrt();

        output[9] = normalize_zero(c3_neg3 * y * (3.0 * x2 - y2));
        output[10] = normalize_zero(c3_neg2 * x * y * z);
        output[11] = normalize_zero(c3_neg1 * y * (5.0 * z2 - 1.0));
        output[12] = normalize_zero(0.5 * z * (5.0 * z2 - 3.0));
        output[13] = normalize_zero(c3_pos1 * x * (5.0 * z2 - 1.0));
        output[14] = normalize_zero(c3_pos2 * z * (x2 - y2));
        output[15] = normalize_zero(c3_pos3 * x * (x2 - 3.0 * y2));
    }

    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoaEnergyReport {
    pub order: HoaOrder,
    pub input_total_energy: f64,
    pub output_total_energy: f64,
    pub absolute_drift: f64,
    pub relative_drift: f64,
    pub per_order_input_energy: BTreeMap<usize, f64>,
    pub per_order_output_energy: BTreeMap<usize, f64>,
    pub per_order_drift: BTreeMap<usize, f64>,
    pub within_tolerance: bool,
}

pub fn evaluate_rotation_energy(
    matrix: &HoaRotationMatrix,
    input: &[f64],
    output: &[f64],
    tolerance_ratio: f64,
) -> Result<HoaEnergyReport, HoaRotationError> {
    let tol = match sanitize_finite(tolerance_ratio) {
        Some(v) if v >= 0.0 => v,
        _ => {
            return Err(HoaRotationError::InvalidTolerance {
                field: "能量漂移比例上限",
            });
        }
    };
    let order = matrix.order();
    let count = order.channel_count();
    if input.len() != count {
        return Err(HoaRotationError::ChannelCountMismatch {
            expected: count,
            actual: input.len(),
        });
    }
    if output.len() != count {
        return Err(HoaRotationError::ChannelCountMismatch {
            expected: count,
            actual: output.len(),
        });
    }
    for (idx, &v) in input.iter().enumerate() {
        if !v.is_finite() {
            return Err(HoaRotationError::NonFiniteSample { channel: idx });
        }
    }
    for (idx, &v) in output.iter().enumerate() {
        if !v.is_finite() {
            return Err(HoaRotationError::NonFiniteSample { channel: idx });
        }
    }

    let mut input_total = 0.0f64;
    let mut output_total = 0.0f64;
    let mut per_order_input_energy = BTreeMap::new();
    let mut per_order_output_energy = BTreeMap::new();
    let mut per_order_drift = BTreeMap::new();
    let mut within_tolerance = true;

    for l in 0..=order.order() {
        let start = l * l;
        let end = start + (2 * l + 1);
        let mut e_in = 0.0f64;
        let mut e_out = 0.0f64;
        for idx in start..end {
            e_in += input[idx] * input[idx];
            e_out += output[idx] * output[idx];
        }
        let e_in = normalize_zero(e_in);
        let e_out = normalize_zero(e_out);
        let drift = normalize_zero((e_out - e_in).abs());
        let denom = if e_in > 1.0e-18 { e_in } else { 1.0 };
        if drift / denom > tol {
            within_tolerance = false;
        }
        input_total += e_in;
        output_total += e_out;
        per_order_input_energy.insert(l, e_in);
        per_order_output_energy.insert(l, e_out);
        per_order_drift.insert(l, drift);
    }

    let input_total_energy = normalize_zero(input_total);
    let output_total_energy = normalize_zero(output_total);
    let absolute_drift = normalize_zero((output_total_energy - input_total_energy).abs());
    let relative_drift = if input_total_energy > 1.0e-18 {
        normalize_zero(absolute_drift / input_total_energy)
    } else {
        absolute_drift
    };
    if relative_drift > tol {
        within_tolerance = false;
    }

    Ok(HoaEnergyReport {
        order,
        input_total_energy,
        output_total_energy,
        absolute_drift,
        relative_drift,
        per_order_input_energy,
        per_order_output_energy,
        per_order_drift,
        within_tolerance,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoaRotationAudit {
    pub spec: HoaRotationSpec,
    pub orthogonality_error: f64,
    pub energy_report: HoaEnergyReport,
    pub passed: bool,
    pub failure_reasons_zh: BTreeSet<String>,
}

pub fn audit_rotation_spec(
    spec: &HoaRotationSpec,
    probe_frame: &[f64],
) -> Result<HoaRotationAudit, HoaRotationError> {
    spec.validate()?;
    let matrix = HoaRotationMatrix::from_euler(spec.order, spec.euler)?;
    let count = spec.order.channel_count();
    let mut rotated = vec![0.0f64; count];
    matrix.rotate_frame(probe_frame, &mut rotated)?;
    let orthogonality_error = matrix.max_orthogonality_error();
    let energy_report =
        evaluate_rotation_energy(&matrix, probe_frame, &rotated, spec.max_energy_drift_ratio)?;

    let mut failure_reasons_zh = BTreeSet::new();
    if orthogonality_error > spec.max_orthogonality_error {
        failure_reasons_zh.insert("旋转矩阵正交性误差超出容差上限".to_string());
    }
    if !energy_report.within_tolerance {
        failure_reasons_zh.insert("旋转前后声场总能量或分阶能量漂移超出容差上限".to_string());
    }
    let dets = matrix.block_determinants();
    for &det in dets.iter().take(spec.order.order() + 1) {
        if (det - 1.0).abs() > spec.max_orthogonality_error.max(1.0e-9) {
            failure_reasons_zh.insert("旋转矩阵分阶行列式偏离 +1，存在镜像翻转风险".to_string());
        }
    }

    let passed = failure_reasons_zh.is_empty();
    Ok(HoaRotationAudit {
        spec: *spec,
        orthogonality_error,
        energy_report,
        passed,
        failure_reasons_zh,
    })
}

#[cfg(test)]
mod tests;
