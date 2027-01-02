use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AmbisonicsRotateError {
    不支持的阶次 {
        order: u8,
    },
    不支持的通道索引 {
        acn: usize,
        order: u8,
        max_channels: usize,
    },
    归一化制式不支持该阶次 {
        normalization: AmbisonicsNormalization,
        order: u8,
    },
    通道排序制式不支持该阶次 {
        ordering: AmbisonicsOrdering,
        order: u8,
    },
    非有限数值 {
        field: String,
        value: String,
    },
    容差无效 {
        tolerance: String,
    },
    帧通道长度不匹配 {
        expected: usize,
        actual: usize,
    },
    矩阵维度不匹配 {
        expected_rows: usize,
        expected_cols: usize,
        actual_len: usize,
    },
    不允许升阶截断 {
        source_order: u8,
        target_order: u8,
    },
    零向量无法归一化,
    旋转矩阵未通过正交性校验 {
        max_error: String,
        tolerance: String,
    },
    能量守恒校验失败 {
        relative_error: String,
        tolerance: String,
    },
    块索引越界 {
        degree: u8,
        m: i8,
        n: i8,
    },
    重复通道映射 {
        channel: usize,
    },
}

impl fmt::Display for AmbisonicsRotateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::不支持的阶次 { order } => {
                write!(f, "不支持的 Ambisonics 阶次 {order}，仅支持 1 至 3 阶")
            }
            Self::不支持的通道索引 {
                acn,
                order,
                max_channels,
            } => write!(
                f,
                "ACN 通道索引 {acn} 超出 {order} 阶允许范围 0..{max_channels}"
            ),
            Self::归一化制式不支持该阶次 {
                normalization,
                order,
            } => write!(
                f,
                "归一化制式 {} 不支持 {order} 阶声场",
                normalization.label()
            ),
            Self::通道排序制式不支持该阶次 { ordering, order } => {
                write!(f, "通道排序制式 {} 不支持 {order} 阶声场", ordering.label())
            }
            Self::非有限数值 { field, value } => {
                write!(f, "字段 {field} 包含非有限数值 {value}")
            }
            Self::容差无效 { tolerance } => {
                write!(f, "校验容差必须为大于零的有限值，当前为 {tolerance}")
            }
            Self::帧通道长度不匹配 { expected, actual } => {
                write!(f, "声场帧通道数不匹配，期望 {expected}，实际 {actual}")
            }
            Self::矩阵维度不匹配 {
                expected_rows,
                expected_cols,
                actual_len,
            } => write!(
                f,
                "旋转矩阵元素数量不匹配，期望 {expected_rows}x{expected_cols}，实际 {actual_len}"
            ),
            Self::不允许升阶截断 {
                source_order,
                target_order,
            } => write!(
                f,
                "严格降维规则不允许从 {source_order} 阶升阶到 {target_order} 阶"
            ),
            Self::零向量无法归一化 => write!(f, "零方向向量无法归一化"),
            Self::旋转矩阵未通过正交性校验 {
                max_error,
                tolerance,
            } => write!(
                f,
                "旋转矩阵未通过正交性校验，最大误差 {max_error}，容差 {tolerance}"
            ),
            Self::能量守恒校验失败 {
                relative_error,
                tolerance,
            } => write!(
                f,
                "声场旋转能量守恒校验失败，相对误差 {relative_error}，容差 {tolerance}"
            ),
            Self::块索引越界 { degree, m, n } => {
                write!(f, "阶次块索引越界，degree={degree}, m={m}, n={n}")
            }
            Self::重复通道映射 { channel } => {
                write!(f, "通道映射存在重复项，通道索引 {channel}")
            }
        }
    }
}

impl std::error::Error for AmbisonicsRotateError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmbisonicsOrder {
    First,
    Second,
    Third,
}

impl AmbisonicsOrder {
    pub fn from_u8(order: u8) -> Result<Self, AmbisonicsRotateError> {
        match order {
            1 => Ok(Self::First),
            2 => Ok(Self::Second),
            3 => Ok(Self::Third),
            _ => Err(AmbisonicsRotateError::不支持的阶次 { order }),
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::First => 1,
            Self::Second => 2,
            Self::Third => 3,
        }
    }

    pub fn channel_count(self) -> usize {
        let n = usize::from(self.as_u8()) + 1;
        n * n
    }

    pub fn degrees(self) -> Vec<u8> {
        (0..=self.as_u8()).collect()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::First => "FOA-1阶",
            Self::Second => "HOA-2阶",
            Self::Third => "HOA-3阶",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmbisonicsNormalization {
    Sn3d,
    N3d,
    FuMa,
}

impl AmbisonicsNormalization {
    pub fn label(self) -> &'static str {
        match self {
            Self::Sn3d => "SN3D",
            Self::N3d => "N3D",
            Self::FuMa => "FuMa",
        }
    }

    pub fn validate_order(self, order: AmbisonicsOrder) -> Result<(), AmbisonicsRotateError> {
        if matches!(self, Self::FuMa) && order != AmbisonicsOrder::First {
            return Err(AmbisonicsRotateError::归一化制式不支持该阶次 {
                normalization: self,
                order: order.as_u8(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmbisonicsOrdering {
    Acn,
    FuMa,
}

impl AmbisonicsOrdering {
    pub fn label(self) -> &'static str {
        match self {
            Self::Acn => "ACN",
            Self::FuMa => "FuMa",
        }
    }

    pub fn validate_order(self, order: AmbisonicsOrder) -> Result<(), AmbisonicsRotateError> {
        if matches!(self, Self::FuMa) && order != AmbisonicsOrder::First {
            return Err(AmbisonicsRotateError::通道排序制式不支持该阶次 {
                ordering: self,
                order: order.as_u8(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EulerRotationOrder {
    YawPitchRoll,
    RollPitchYaw,
    YawRollPitch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TruncationPolicy {
    StrictPrefix,
    AllowZeroPad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AcnChannel {
    pub acn: usize,
    pub degree: u8,
    pub order_m: i8,
}

impl AcnChannel {
    pub fn from_degree_order(degree: u8, order_m: i8) -> Result<Self, AmbisonicsRotateError> {
        if degree > 3 {
            return Err(AmbisonicsRotateError::不支持的阶次 { order: degree });
        }
        let d_i8 = i8::try_from(degree)
            .map_err(|_| AmbisonicsRotateError::不支持的阶次 { order: degree })?;
        if order_m < -d_i8 || order_m > d_i8 {
            return Err(AmbisonicsRotateError::块索引越界 {
                degree,
                m: order_m,
                n: 0,
            });
        }
        let l = i32::from(degree);
        let m = i32::from(order_m);
        let acn_i32 = l * l + l + m;
        let acn = usize::try_from(acn_i32).map_err(|_| {
            AmbisonicsRotateError::不支持的通道索引 {
                acn: 0,
                order: degree,
                max_channels: (usize::from(degree) + 1) * (usize::from(degree) + 1),
            }
        })?;
        Ok(Self {
            acn,
            degree,
            order_m,
        })
    }

    pub fn from_acn(acn: usize, max_order: AmbisonicsOrder) -> Result<Self, AmbisonicsRotateError> {
        let max_channels = max_order.channel_count();
        if acn >= max_channels {
            return Err(AmbisonicsRotateError::不支持的通道索引 {
                acn,
                order: max_order.as_u8(),
                max_channels,
            });
        }
        let mut degree: usize = 0;
        while (degree + 1) * (degree + 1) <= acn {
            degree += 1;
        }
        let base = degree * degree + degree;
        let m_isize = acn as isize - base as isize;
        let degree_u8 =
            u8::try_from(degree).map_err(|_| AmbisonicsRotateError::不支持的阶次 {
                order: max_order.as_u8(),
            })?;
        let order_m =
            i8::try_from(m_isize).map_err(|_| AmbisonicsRotateError::不支持的通道索引 {
                acn,
                order: max_order.as_u8(),
                max_channels,
            })?;
        Ok(Self {
            acn,
            degree: degree_u8,
            order_m,
        })
    }

    pub fn fuma_index(self) -> Result<usize, AmbisonicsRotateError> {
        match self.acn {
            0 => Ok(0),
            3 => Ok(1),
            1 => Ok(2),
            2 => Ok(3),
            _ => Err(AmbisonicsRotateError::通道排序制式不支持该阶次 {
                ordering: AmbisonicsOrdering::FuMa,
                order: self.degree,
            }),
        }
    }

    pub fn short_name(self) -> String {
        match self.acn {
            0 => String::from("W"),
            1 => String::from("Y"),
            2 => String::from("Z"),
            3 => String::from("X"),
            _ => format!("ACN{}(l={},m={})", self.acn, self.degree, self.order_m),
        }
    }
}

pub fn acn_channel_table(order: AmbisonicsOrder) -> Result<Vec<AcnChannel>, AmbisonicsRotateError> {
    let mut table = Vec::with_capacity(order.channel_count());
    let mut seen = BTreeSet::new();
    for acn in 0..order.channel_count() {
        let ch = AcnChannel::from_acn(acn, order)?;
        if !seen.insert(ch.acn) {
            return Err(AmbisonicsRotateError::重复通道映射 { channel: ch.acn });
        }
        table.push(ch);
    }
    Ok(table)
}

pub fn acn_to_fuma_index_map() -> Result<BTreeMap<usize, usize>, AmbisonicsRotateError> {
    let mut map = BTreeMap::new();
    let pairs = [(0usize, 0usize), (1, 2), (2, 3), (3, 1)];
    for (acn, fuma) in pairs {
        if map.insert(acn, fuma).is_some() {
            return Err(AmbisonicsRotateError::重复通道映射 { channel: acn });
        }
    }
    Ok(map)
}

pub fn fuma_to_acn_index_map() -> Result<BTreeMap<usize, usize>, AmbisonicsRotateError> {
    let mut map = BTreeMap::new();
    let pairs = [(0usize, 0usize), (1, 3), (2, 1), (3, 2)];
    for (fuma, acn) in pairs {
        if map.insert(fuma, acn).is_some() {
            return Err(AmbisonicsRotateError::重复通道映射 { channel: fuma });
        }
    }
    Ok(map)
}

pub fn sn3d_to_n3d_gain(degree: u8) -> Result<f64, AmbisonicsRotateError> {
    if degree > 3 {
        return Err(AmbisonicsRotateError::不支持的阶次 { order: degree });
    }
    Ok((2.0 * f64::from(degree) + 1.0).sqrt())
}

pub fn n3d_to_sn3d_gain(degree: u8) -> Result<f64, AmbisonicsRotateError> {
    Ok(1.0 / sn3d_to_n3d_gain(degree)?)
}

pub fn sn3d_to_fuma_gain(acn: usize) -> Result<f64, AmbisonicsRotateError> {
    match acn {
        0 => Ok(std::f64::consts::FRAC_1_SQRT_2),
        1..=3 => Ok(1.0),
        _ => Err(AmbisonicsRotateError::归一化制式不支持该阶次 {
            normalization: AmbisonicsNormalization::FuMa,
            order: if acn < 9 { 2 } else { 3 },
        }),
    }
}

pub fn fuma_to_sn3d_gain(acn: usize) -> Result<f64, AmbisonicsRotateError> {
    match acn {
        0 => Ok(std::f64::consts::SQRT_2),
        1..=3 => Ok(1.0),
        _ => Err(AmbisonicsRotateError::归一化制式不支持该阶次 {
            normalization: AmbisonicsNormalization::FuMa,
            order: if acn < 9 { 2 } else { 3 },
        }),
    }
}

pub fn conversion_gain(
    acn: usize,
    order: AmbisonicsOrder,
    from: AmbisonicsNormalization,
    to: AmbisonicsNormalization,
) -> Result<f64, AmbisonicsRotateError> {
    from.validate_order(order)?;
    to.validate_order(order)?;
    let ch = AcnChannel::from_acn(acn, order)?;
    if from == to {
        return Ok(1.0);
    }
    let to_sn3d = match from {
        AmbisonicsNormalization::Sn3d => 1.0,
        AmbisonicsNormalization::N3d => n3d_to_sn3d_gain(ch.degree)?,
        AmbisonicsNormalization::FuMa => fuma_to_sn3d_gain(ch.acn)?,
    };
    let from_sn3d = match to {
        AmbisonicsNormalization::Sn3d => 1.0,
        AmbisonicsNormalization::N3d => sn3d_to_n3d_gain(ch.degree)?,
        AmbisonicsNormalization::FuMa => sn3d_to_fuma_gain(ch.acn)?,
    };
    Ok(to_sn3d * from_sn3d)
}

pub fn normalization_gain_table(
    order: AmbisonicsOrder,
    from: AmbisonicsNormalization,
    to: AmbisonicsNormalization,
) -> Result<BTreeMap<usize, f64>, AmbisonicsRotateError> {
    from.validate_order(order)?;
    to.validate_order(order)?;
    let mut table = BTreeMap::new();
    for acn in 0..order.channel_count() {
        table.insert(acn, conversion_gain(acn, order, from, to)?);
    }
    Ok(table)
}

pub fn convert_frame(
    input: &[f64],
    order: AmbisonicsOrder,
    from_norm: AmbisonicsNormalization,
    from_ord: AmbisonicsOrdering,
    to_norm: AmbisonicsNormalization,
    to_ord: AmbisonicsOrdering,
) -> Result<Vec<f64>, AmbisonicsRotateError> {
    from_norm.validate_order(order)?;
    to_norm.validate_order(order)?;
    from_ord.validate_order(order)?;
    to_ord.validate_order(order)?;
    let expected = order.channel_count();
    if input.len() != expected {
        return Err(AmbisonicsRotateError::帧通道长度不匹配 {
            expected,
            actual: input.len(),
        });
    }
    for (idx, val) in input.iter().enumerate() {
        ensure_finite(&format!("input[{idx}]"), *val)?;
    }

    let mut acn_sn3d = vec![0.0; expected];
    let fuma_to_acn = fuma_to_acn_index_map()?;
    for (src_idx, sample) in input.iter().copied().enumerate() {
        let acn_idx = match from_ord {
            AmbisonicsOrdering::Acn => src_idx,
            AmbisonicsOrdering::FuMa => *fuma_to_acn.get(&src_idx).ok_or(
                AmbisonicsRotateError::不支持的通道索引 {
                    acn: src_idx,
                    order: order.as_u8(),
                    max_channels: expected,
                },
            )?,
        };
        let gain = conversion_gain(acn_idx, order, from_norm, AmbisonicsNormalization::Sn3d)?;
        acn_sn3d[acn_idx] = sample * gain;
    }

    let mut output = vec![0.0; expected];
    let acn_to_fuma = acn_to_fuma_index_map()?;
    for (acn_idx, sample) in acn_sn3d.iter().copied().enumerate() {
        let gain = conversion_gain(acn_idx, order, AmbisonicsNormalization::Sn3d, to_norm)?;
        let dst_idx = match to_ord {
            AmbisonicsOrdering::Acn => acn_idx,
            AmbisonicsOrdering::FuMa => *acn_to_fuma.get(&acn_idx).ok_or(
                AmbisonicsRotateError::不支持的通道索引 {
                    acn: acn_idx,
                    order: order.as_u8(),
                    max_channels: expected,
                },
            )?,
        };
        output[dst_idx] = sample * gain;
    }
    Ok(output)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EulerAnglesRad {
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
}

impl EulerAnglesRad {
    pub fn new(yaw: f64, pitch: f64, roll: f64) -> Result<Self, AmbisonicsRotateError> {
        ensure_finite("yaw", yaw)?;
        ensure_finite("pitch", pitch)?;
        ensure_finite("roll", roll)?;
        Ok(Self { yaw, pitch, roll })
    }

    pub fn from_degrees(
        yaw_deg: f64,
        pitch_deg: f64,
        roll_deg: f64,
    ) -> Result<Self, AmbisonicsRotateError> {
        ensure_finite("yaw_deg", yaw_deg)?;
        ensure_finite("pitch_deg", pitch_deg)?;
        ensure_finite("roll_deg", roll_deg)?;
        let k = std::f64::consts::PI / 180.0;
        Self::new(yaw_deg * k, pitch_deg * k, roll_deg * k)
    }

    pub fn to_cartesian_matrix(self, order: EulerRotationOrder) -> [[f64; 3]; 3] {
        let rz = rot_z(self.yaw);
        let ry = rot_y(self.pitch);
        let rx = rot_x(self.roll);
        match order {
            EulerRotationOrder::YawPitchRoll => mat3_mul(rz, mat3_mul(ry, rx)),
            EulerRotationOrder::RollPitchYaw => mat3_mul(rx, mat3_mul(ry, rz)),
            EulerRotationOrder::YawRollPitch => mat3_mul(rz, mat3_mul(rx, ry)),
        }
    }
}

fn ensure_finite(field: &str, value: f64) -> Result<(), AmbisonicsRotateError> {
    if !value.is_finite() {
        return Err(AmbisonicsRotateError::非有限数值 {
            field: field.to_string(),
            value: format!("{value}"),
        });
    }
    Ok(())
}

fn ensure_tolerance(tolerance: f64) -> Result<(), AmbisonicsRotateError> {
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(AmbisonicsRotateError::容差无效 {
            tolerance: format!("{tolerance}"),
        });
    }
    Ok(())
}

fn rot_z(angle: f64) -> [[f64; 3]; 3] {
    let (s, c) = angle.sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

fn rot_y(angle: f64) -> [[f64; 3]; 3] {
    let (s, c) = angle.sin_cos();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

fn rot_x(angle: f64) -> [[f64; 3]; 3] {
    let (s, c) = angle.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

pub fn mat3_mul(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
        }
    }
    out
}

pub fn mat3_transpose(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    [
        [m[0][0], m[1][0], m[2][0]],
        [m[0][1], m[1][1], m[2][1]],
        [m[0][2], m[1][2], m[2][2]],
    ]
}

pub fn mat3_det(m: [[f64; 3]; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

pub fn mat3_mul_vec(m: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

pub fn evaluate_sn3d_basis(
    order: AmbisonicsOrder,
    dir: [f64; 3],
) -> Result<Vec<f64>, AmbisonicsRotateError> {
    ensure_finite("dir[0]", dir[0])?;
    ensure_finite("dir[1]", dir[1])?;
    ensure_finite("dir[2]", dir[2])?;
    let norm = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    if norm <= 1e-15 {
        return Err(AmbisonicsRotateError::零向量无法归一化);
    }
    let x = dir[0] / norm;
    let y = dir[1] / norm;
    let z = dir[2] / norm;
    let mut ylm = vec![0.0; order.channel_count()];
    ylm[0] = 1.0;
    ylm[1] = y;
    ylm[2] = z;
    ylm[3] = x;

    let x2 = x * x;
    let y2 = y * y;
    let z2 = z * z;
    let s3_2 = 3.0_f64.sqrt() / 2.0;
    let s3 = 3.0_f64.sqrt();

    if order.as_u8() >= 2 {
        ylm[4] = s3 * x * y;
        ylm[5] = s3 * y * z;
        ylm[6] = 0.5 * (3.0 * z2 - 1.0);
        ylm[7] = s3 * x * z;
        ylm[8] = s3_2 * (x2 - y2);
    }

    if order.as_u8() >= 3 {
        let s10_4 = 10.0_f64.sqrt() / 4.0;
        let s15 = 15.0_f64.sqrt();
        let s6_4 = 6.0_f64.sqrt() / 4.0;
        let s15_2 = 15.0_f64.sqrt() / 2.0;
        ylm[9] = s10_4 * y * (3.0 * x2 - y2);
        ylm[10] = s15 * x * y * z;
        ylm[11] = s6_4 * y * (5.0 * z2 - 1.0);
        ylm[12] = 0.5 * z * (5.0 * z2 - 3.0);
        ylm[13] = s6_4 * x * (5.0 * z2 - 1.0);
        ylm[14] = s15_2 * z * (x2 - y2);
        ylm[15] = s10_4 * x * (x2 - 3.0 * y2);
    }
    Ok(ylm)
}

#[derive(Clone, Debug, PartialEq)]
pub struct DegreeBlock {
    pub degree: u8,
    pub dim: usize,
    pub data: Vec<f64>,
}

impl DegreeBlock {
    pub fn identity(degree: u8) -> Result<Self, AmbisonicsRotateError> {
        if degree > 3 {
            return Err(AmbisonicsRotateError::不支持的阶次 { order: degree });
        }
        let dim = 2 * usize::from(degree) + 1;
        let mut data = vec![0.0; dim * dim];
        for i in 0..dim {
            data[i * dim + i] = 1.0;
        }
        Ok(Self { degree, dim, data })
    }

    pub fn get_mn(&self, m: i8, n: i8) -> Result<f64, AmbisonicsRotateError> {
        let l = i8::try_from(self.degree)
            .map_err(|_| AmbisonicsRotateError::不支持的阶次 { order: self.degree })?;
        if m < -l || m > l || n < -l || n > l {
            return Err(AmbisonicsRotateError::块索引越界 {
                degree: self.degree,
                m,
                n,
            });
        }
        let row = usize::try_from(m + l).map_err(|_| AmbisonicsRotateError::块索引越界 {
            degree: self.degree,
            m,
            n,
        })?;
        let col = usize::try_from(n + l).map_err(|_| AmbisonicsRotateError::块索引越界 {
            degree: self.degree,
            m,
            n,
        })?;
        Ok(self.data[row * self.dim + col])
    }

    fn set_mn(&mut self, m: i8, n: i8, val: f64) -> Result<(), AmbisonicsRotateError> {
        let l = i8::try_from(self.degree)
            .map_err(|_| AmbisonicsRotateError::不支持的阶次 { order: self.degree })?;
        if m < -l || m > l || n < -l || n > l {
            return Err(AmbisonicsRotateError::块索引越界 {
                degree: self.degree,
                m,
                n,
            });
        }
        let row = usize::try_from(m + l).map_err(|_| AmbisonicsRotateError::块索引越界 {
            degree: self.degree,
            m,
            n,
        })?;
        let col = usize::try_from(n + l).map_err(|_| AmbisonicsRotateError::块索引越界 {
            degree: self.degree,
            m,
            n,
        })?;
        self.data[row * self.dim + col] = val;
        Ok(())
    }

    pub fn orthogonality_error(&self) -> (f64, f64) {
        let mut max_err = 0.0_f64;
        let mut frob_sq = 0.0_f64;
        for i in 0..self.dim {
            for j in 0..self.dim {
                let mut dot = 0.0_f64;
                for k in 0..self.dim {
                    dot += self.data[k * self.dim + i] * self.data[k * self.dim + j];
                }
                let expected = if i == j { 1.0 } else { 0.0 };
                let err = (dot - expected).abs();
                if err > max_err {
                    max_err = err;
                }
                frob_sq += err * err;
            }
        }
        (max_err, frob_sq.sqrt())
    }
}

fn eval_p(
    r1: &DegreeBlock,
    prev: &DegreeBlock,
    i: i8,
    l: i8,
    a: i8,
    b: i8,
) -> Result<f64, AmbisonicsRotateError> {
    if b == l {
        Ok(r1.get_mn(i, 1)? * prev.get_mn(a, l - 1)?
            - r1.get_mn(i, -1)? * prev.get_mn(a, -(l - 1))?)
    } else if b == -l {
        Ok(r1.get_mn(i, 1)? * prev.get_mn(a, -(l - 1))?
            + r1.get_mn(i, -1)? * prev.get_mn(a, l - 1)?)
    } else {
        Ok(r1.get_mn(i, 0)? * prev.get_mn(a, b)?)
    }
}

fn eval_u(
    r1: &DegreeBlock,
    prev: &DegreeBlock,
    l: i8,
    m: i8,
    n: i8,
) -> Result<f64, AmbisonicsRotateError> {
    eval_p(r1, prev, 0, l, m, n)
}

fn eval_v(
    r1: &DegreeBlock,
    prev: &DegreeBlock,
    l: i8,
    m: i8,
    n: i8,
) -> Result<f64, AmbisonicsRotateError> {
    if m == 0 {
        let p0 = eval_p(r1, prev, 1, l, 1, n)?;
        let p1 = eval_p(r1, prev, -1, l, -1, n)?;
        Ok(p0 + p1)
    } else if m > 0 {
        let delta_m1: f64 = if m == 1 { 1.0 } else { 0.0 };
        let p0 = eval_p(r1, prev, 1, l, m - 1, n)?;
        let p1 = if m == 1 {
            0.0
        } else {
            eval_p(r1, prev, -1, l, -(m - 1), n)?
        };
        Ok(p0 * (1.0 + delta_m1).sqrt() - p1 * (1.0 - delta_m1))
    } else {
        let delta_mm1: f64 = if m == -1 { 1.0 } else { 0.0 };
        let p0 = if m == -1 {
            0.0
        } else {
            eval_p(r1, prev, 1, l, m + 1, n)?
        };
        let p1 = eval_p(r1, prev, -1, l, -(m + 1), n)?;
        Ok(p0 * (1.0 - delta_mm1) + p1 * (1.0 + delta_mm1).sqrt())
    }
}

fn eval_w(
    r1: &DegreeBlock,
    prev: &DegreeBlock,
    l: i8,
    m: i8,
    n: i8,
) -> Result<f64, AmbisonicsRotateError> {
    if m == 0 {
        Ok(0.0)
    } else if m > 0 {
        Ok(eval_p(r1, prev, 1, l, m + 1, n)? + eval_p(r1, prev, -1, l, -(m + 1), n)?)
    } else {
        Ok(eval_p(r1, prev, 1, l, m - 1, n)? - eval_p(r1, prev, -1, l, -(m - 1), n)?)
    }
}

fn ivanic_ruedenberg_next_block(
    r1: &DegreeBlock,
    prev: &DegreeBlock,
    degree: u8,
) -> Result<DegreeBlock, AmbisonicsRotateError> {
    let mut block = DegreeBlock::identity(degree)?;
    let l = i8::try_from(degree)
        .map_err(|_| AmbisonicsRotateError::不支持的阶次 { order: degree })?;
    let l_f = f64::from(l);
    for m in -l..=l {
        let delta: f64 = if m == 0 { 1.0 } else { 0.0 };
        let m_abs = f64::from(m.abs());
        for n in -l..=l {
            let d = if n.abs() < l {
                (l_f + f64::from(n)) * (l_f - f64::from(n))
            } else {
                2.0 * l_f * (2.0 * l_f - 1.0)
            };
            let u = ((l_f + f64::from(m)) * (l_f - f64::from(m)) / d).sqrt();
            let v_num = (1.0 + delta) * (l_f + m_abs - 1.0) * (l_f + m_abs);
            let v = 0.5 * (v_num / d).sqrt() * (1.0 - 2.0 * delta);
            let w_num = (l_f - m_abs - 1.0) * (l_f - m_abs);
            let w = if w_num > 0.0 {
                -0.5 * (w_num / d).sqrt() * (1.0 - delta)
            } else {
                0.0
            };

            let mut acc = 0.0;
            if u.abs() > 0.0 {
                acc += u * eval_u(r1, prev, l, m, n)?;
            }
            if v.abs() > 0.0 {
                acc += v * eval_v(r1, prev, l, m, n)?;
            }
            if w.abs() > 0.0 {
                acc += w * eval_w(r1, prev, l, m, n)?;
            }
            block.set_mn(m, n, acc)?;
        }
    }
    Ok(block)
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShRotationMatrix {
    pub order: AmbisonicsOrder,
    pub dim: usize,
    pub blocks: BTreeMap<u8, DegreeBlock>,
    pub dense: Vec<f64>,
}

impl ShRotationMatrix {
    pub fn from_euler(
        order: AmbisonicsOrder,
        angles: EulerAnglesRad,
        euler_order: EulerRotationOrder,
    ) -> Result<Self, AmbisonicsRotateError> {
        let r_xyz = angles.to_cartesian_matrix(euler_order);
        Self::from_cartesian_matrix(order, r_xyz)
    }

    pub fn from_cartesian_matrix(
        order: AmbisonicsOrder,
        r_xyz: [[f64; 3]; 3],
    ) -> Result<Self, AmbisonicsRotateError> {
        for r in 0..3 {
            for c in 0..3 {
                ensure_finite(&format!("r_xyz[{r}][{c}]"), r_xyz[r][c])?;
            }
        }
        let mut blocks = BTreeMap::new();
        blocks.insert(0, DegreeBlock::identity(0)?);

        let perm = [1usize, 2, 0];
        let mut r1 = DegreeBlock::identity(1)?;
        for i in 0..3 {
            for j in 0..3 {
                r1.data[i * 3 + j] = r_xyz[perm[i]][perm[j]];
            }
        }
        blocks.insert(1, r1.clone());

        for degree in 2..=order.as_u8() {
            let prev = blocks
                .get(&(degree - 1))
                .ok_or(AmbisonicsRotateError::不支持的阶次 { order: degree - 1 })?;
            let next = ivanic_ruedenberg_next_block(&r1, prev, degree)?;
            blocks.insert(degree, next);
        }

        let dim = order.channel_count();
        let mut dense = vec![0.0; dim * dim];
        for (&degree, block) in &blocks {
            let offset = usize::from(degree) * usize::from(degree);
            for r in 0..block.dim {
                for c in 0..block.dim {
                    dense[(offset + r) * dim + (offset + c)] = block.data[r * block.dim + c];
                }
            }
        }

        Ok(Self {
            order,
            dim,
            blocks,
            dense,
        })
    }

    pub fn identity(order: AmbisonicsOrder) -> Result<Self, AmbisonicsRotateError> {
        Self::from_cartesian_matrix(order, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])
    }

    pub fn apply(&self, input: &[f64]) -> Result<Vec<f64>, AmbisonicsRotateError> {
        if input.len() != self.dim {
            return Err(AmbisonicsRotateError::帧通道长度不匹配 {
                expected: self.dim,
                actual: input.len(),
            });
        }
        for (idx, val) in input.iter().enumerate() {
            ensure_finite(&format!("input[{idx}]"), *val)?;
        }
        let mut output = vec![0.0; self.dim];
        for r in 0..self.dim {
            let mut acc = 0.0;
            let row_start = r * self.dim;
            for c in 0..self.dim {
                acc += self.dense[row_start + c] * input[c];
            }
            output[r] = acc;
        }
        Ok(output)
    }

    pub fn transpose(&self) -> Self {
        let mut blocks = BTreeMap::new();
        for (&deg, block) in &self.blocks {
            let mut data = vec![0.0; block.dim * block.dim];
            for r in 0..block.dim {
                for c in 0..block.dim {
                    data[c * block.dim + r] = block.data[r * block.dim + c];
                }
            }
            blocks.insert(
                deg,
                DegreeBlock {
                    degree: deg,
                    dim: block.dim,
                    data,
                },
            );
        }
        let mut dense = vec![0.0; self.dim * self.dim];
        for r in 0..self.dim {
            for c in 0..self.dim {
                dense[c * self.dim + r] = self.dense[r * self.dim + c];
            }
        }
        Self {
            order: self.order,
            dim: self.dim,
            blocks,
            dense,
        }
    }

    pub fn multiply(&self, rhs: &Self) -> Result<Self, AmbisonicsRotateError> {
        if self.order != rhs.order {
            return Err(AmbisonicsRotateError::矩阵维度不匹配 {
                expected_rows: self.dim,
                expected_cols: self.dim,
                actual_len: rhs.dense.len(),
            });
        }
        let mut blocks = BTreeMap::new();
        for (&deg, a) in &self.blocks {
            let b = rhs
                .blocks
                .get(&deg)
                .ok_or(AmbisonicsRotateError::不支持的阶次 { order: deg })?;
            let mut data = vec![0.0; a.dim * a.dim];
            for r in 0..a.dim {
                for c in 0..a.dim {
                    let mut acc = 0.0;
                    for k in 0..a.dim {
                        acc += a.data[r * a.dim + k] * b.data[k * a.dim + c];
                    }
                    data[r * a.dim + c] = acc;
                }
            }
            blocks.insert(
                deg,
                DegreeBlock {
                    degree: deg,
                    dim: a.dim,
                    data,
                },
            );
        }
        let mut dense = vec![0.0; self.dim * self.dim];
        for r in 0..self.dim {
            for c in 0..self.dim {
                let mut acc = 0.0;
                for k in 0..self.dim {
                    acc += self.dense[r * self.dim + k] * rhs.dense[k * self.dim + c];
                }
                dense[r * self.dim + c] = acc;
            }
        }
        Ok(Self {
            order: self.order,
            dim: self.dim,
            blocks,
            dense,
        })
    }

    pub fn truncate(&self, target_order: AmbisonicsOrder) -> Result<Self, AmbisonicsRotateError> {
        if target_order.as_u8() > self.order.as_u8() {
            return Err(AmbisonicsRotateError::不允许升阶截断 {
                source_order: self.order.as_u8(),
                target_order: target_order.as_u8(),
            });
        }
        let mut blocks = BTreeMap::new();
        for degree in 0..=target_order.as_u8() {
            if let Some(block) = self.blocks.get(&degree) {
                blocks.insert(degree, block.clone());
            }
        }
        let dim = target_order.channel_count();
        let mut dense = vec![0.0; dim * dim];
        for r in 0..dim {
            for c in 0..dim {
                dense[r * dim + c] = self.dense[r * self.dim + c];
            }
        }
        Ok(Self {
            order: target_order,
            dim,
            blocks,
            dense,
        })
    }

    pub fn verify_orthogonality(
        &self,
        tolerance: f64,
    ) -> Result<OrthogonalityReport, AmbisonicsRotateError> {
        ensure_tolerance(tolerance)?;
        let expected_len = self.dim * self.dim;
        if self.dense.len() != expected_len {
            return Err(AmbisonicsRotateError::矩阵维度不匹配 {
                expected_rows: self.dim,
                expected_cols: self.dim,
                actual_len: self.dense.len(),
            });
        }
        let mut max_entry_error = 0.0_f64;
        let mut frob_sq = 0.0_f64;
        for i in 0..self.dim {
            for j in 0..self.dim {
                let mut dot = 0.0_f64;
                for k in 0..self.dim {
                    dot += self.dense[k * self.dim + i] * self.dense[k * self.dim + j];
                }
                let expected = if i == j { 1.0 } else { 0.0 };
                let err = (dot - expected).abs();
                if err > max_entry_error {
                    max_entry_error = err;
                }
                frob_sq += err * err;
            }
        }
        let mut block_errors = BTreeMap::new();
        for (&deg, block) in &self.blocks {
            let (b_max, _) = block.orthogonality_error();
            block_errors.insert(deg, b_max);
        }
        let is_orthogonal = max_entry_error <= tolerance;
        Ok(OrthogonalityReport {
            order: self.order,
            is_orthogonal,
            max_entry_error,
            frobenius_error: frob_sq.sqrt(),
            block_errors,
            tolerance,
        })
    }

    pub fn ensure_orthogonal(
        &self,
        tolerance: f64,
    ) -> Result<OrthogonalityReport, AmbisonicsRotateError> {
        let report = self.verify_orthogonality(tolerance)?;
        if !report.is_orthogonal {
            return Err(AmbisonicsRotateError::旋转矩阵未通过正交性校验 {
                max_error: format!("{:.3e}", report.max_entry_error),
                tolerance: format!("{tolerance:.3e}"),
            });
        }
        Ok(report)
    }

    pub fn deterministic_fingerprint(&self) -> String {
        let mut hash: u64 = 0xcbf29ce484222325;
        let prime: u64 = 0x100000001b3;
        let order_byte = self.order.as_u8();
        hash ^= u64::from(order_byte);
        hash = hash.wrapping_mul(prime);
        for &val in &self.dense {
            let quantized = if val.abs() < 1e-12 { 0.0 } else { val };
            let bits = (quantized * 1e9).round() as i64;
            for b in bits.to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(prime);
            }
        }
        format!("amb-rot-v1:{hash:016x}")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OrthogonalityReport {
    pub order: AmbisonicsOrder,
    pub is_orthogonal: bool,
    pub max_entry_error: f64,
    pub frobenius_error: f64,
    pub block_errors: BTreeMap<u8, f64>,
    pub tolerance: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnergyConservationReport {
    pub input_energy: f64,
    pub output_energy: f64,
    pub absolute_error: f64,
    pub relative_error: f64,
    pub is_conserved: bool,
    pub tolerance: f64,
}

pub fn frame_energy(frame: &[f64]) -> Result<f64, AmbisonicsRotateError> {
    let mut sum = 0.0_f64;
    for (idx, &val) in frame.iter().enumerate() {
        ensure_finite(&format!("frame[{idx}]"), val)?;
        sum += val * val;
    }
    Ok(sum)
}

pub fn energy_by_degree(
    frame: &[f64],
    order: AmbisonicsOrder,
) -> Result<BTreeMap<u8, f64>, AmbisonicsRotateError> {
    let expected = order.channel_count();
    if frame.len() != expected {
        return Err(AmbisonicsRotateError::帧通道长度不匹配 {
            expected,
            actual: frame.len(),
        });
    }
    let mut map = BTreeMap::new();
    for degree in 0..=order.as_u8() {
        let start = usize::from(degree) * usize::from(degree);
        let end = (usize::from(degree) + 1) * (usize::from(degree) + 1);
        let mut e = 0.0_f64;
        for (idx, &val) in frame[start..end].iter().enumerate() {
            ensure_finite(&format!("frame[{}]", start + idx), val)?;
            e += val * val;
        }
        map.insert(degree, e);
    }
    Ok(map)
}

pub fn verify_energy_conservation(
    input: &[f64],
    output: &[f64],
    tolerance: f64,
) -> Result<EnergyConservationReport, AmbisonicsRotateError> {
    ensure_tolerance(tolerance)?;
    if input.len() != output.len() {
        return Err(AmbisonicsRotateError::帧通道长度不匹配 {
            expected: input.len(),
            actual: output.len(),
        });
    }
    let input_energy = frame_energy(input)?;
    let output_energy = frame_energy(output)?;
    let absolute_error = (output_energy - input_energy).abs();
    let denom = if input_energy > 1e-15 {
        input_energy
    } else {
        1.0
    };
    let relative_error = absolute_error / denom;
    let is_conserved = relative_error <= tolerance;
    Ok(EnergyConservationReport {
        input_energy,
        output_energy,
        absolute_error,
        relative_error,
        is_conserved,
        tolerance,
    })
}

pub fn ensure_energy_conserved(
    input: &[f64],
    output: &[f64],
    tolerance: f64,
) -> Result<EnergyConservationReport, AmbisonicsRotateError> {
    let report = verify_energy_conservation(input, output, tolerance)?;
    if !report.is_conserved {
        return Err(AmbisonicsRotateError::能量守恒校验失败 {
            relative_error: format!("{:.3e}", report.relative_error),
            tolerance: format!("{tolerance:.3e}"),
        });
    }
    Ok(report)
}

#[derive(Clone, Debug, PartialEq)]
pub struct TruncationReport {
    pub source_order: AmbisonicsOrder,
    pub target_order: AmbisonicsOrder,
    pub policy: TruncationPolicy,
    pub retained_channels: usize,
    pub dropped_channels: usize,
    pub padded_channels: usize,
    pub source_energy: f64,
    pub retained_energy: f64,
    pub dropped_energy: f64,
    pub energy_retention_ratio: f64,
    pub order_energy_breakdown: BTreeMap<u8, f64>,
}

pub fn truncate_frame(
    input: &[f64],
    source_order: AmbisonicsOrder,
    target_order: AmbisonicsOrder,
    policy: TruncationPolicy,
) -> Result<(Vec<f64>, TruncationReport), AmbisonicsRotateError> {
    let src_len = source_order.channel_count();
    let dst_len = target_order.channel_count();
    if input.len() != src_len {
        return Err(AmbisonicsRotateError::帧通道长度不匹配 {
            expected: src_len,
            actual: input.len(),
        });
    }
    let breakdown = energy_by_degree(input, source_order)?;
    let source_energy = frame_energy(input)?;

    if target_order.as_u8() > source_order.as_u8()
        && matches!(policy, TruncationPolicy::StrictPrefix)
    {
        return Err(AmbisonicsRotateError::不允许升阶截断 {
            source_order: source_order.as_u8(),
            target_order: target_order.as_u8(),
        });
    }

    let mut output = vec![0.0; dst_len];
    let copy_len = src_len.min(dst_len);
    output[..copy_len].copy_from_slice(&input[..copy_len]);
    let retained_energy = frame_energy(&output)?;
    let dropped_energy = (source_energy - retained_energy).max(0.0);
    let dropped_channels = src_len.saturating_sub(dst_len);
    let padded_channels = dst_len.saturating_sub(src_len);
    let energy_retention_ratio = if source_energy > 1e-15 {
        (retained_energy / source_energy).clamp(0.0, 1.0)
    } else {
        1.0
    };

    let report = TruncationReport {
        source_order,
        target_order,
        policy,
        retained_channels: copy_len,
        dropped_channels,
        padded_channels,
        source_energy,
        retained_energy,
        dropped_energy,
        energy_retention_ratio,
        order_energy_breakdown: breakdown,
    };
    Ok((output, report))
}

#[cfg(test)]
mod tests;
