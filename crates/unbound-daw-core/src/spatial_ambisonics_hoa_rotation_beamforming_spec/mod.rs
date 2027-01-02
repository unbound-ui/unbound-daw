use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};
use std::fmt;

const MAX_SUPPORTED_ORDER: usize = 5;
const MIN_SUPPORTED_ORDER: usize = 1;
const ORTHOGONALITY_TOLERANCE: f64 = 1.0e-5;
const SINGULAR_PIVOT_EPSILON: f64 = 1.0e-12;
const DEFAULT_REGULARIZATION_LAMBDA: f64 = 1.0e-4;
const CACHE_QUANTIZATION_SCALE: f64 = 10000.0;

#[derive(Debug, Clone, PartialEq)]
pub enum HoaSpecError {
    InvalidOrder {
        order: usize,
    },
    DegreeOutOfRange {
        degree: usize,
        max_order: usize,
    },
    OrderIndexOutOfRange {
        degree: usize,
        index_m: isize,
    },
    AcnIndexOutOfRange {
        acn: usize,
        max_channels: usize,
    },
    ChannelCountMismatch {
        required: usize,
        actual: usize,
    },
    FuMaOrderUnsupported {
        order: usize,
    },
    InvalidChannelPermutation {
        reason: String,
    },
    NonFiniteParameter {
        field: String,
    },
    MatrixNotOrthogonal {
        frobenius_error: f64,
        tolerance: f64,
    },
    ImproperRotationDeterminant {
        determinant: f64,
    },
    InvalidInterpolationSteps {
        steps: usize,
    },
    InvalidCacheCapacity {
        capacity: usize,
    },
    InvalidBeamWeights {
        reason: String,
    },
    EmptyBeamArray,
    EmptySpeakerLayout,
    DuplicateSpeakerPosition {
        first_index: usize,
        second_index: usize,
    },
    InvalidRegularization {
        lambda: f64,
    },
    SingularLinearSystem,
    FrameLengthMismatch {
        required: usize,
        actual: usize,
    },
}

impl fmt::Display for HoaSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOrder { order } => write!(
                f,
                "高阶声场阶数非法：收到 {} 阶，仅支持 {} 至 {} 阶",
                order, MIN_SUPPORTED_ORDER, MAX_SUPPORTED_ORDER
            ),
            Self::DegreeOutOfRange { degree, max_order } => write!(
                f,
                "球谐阶次越界：收到阶次 {}，超出当前最大阶数 {}",
                degree, max_order
            ),
            Self::OrderIndexOutOfRange { degree, index_m } => write!(
                f,
                "球谐次数越界：阶次 {} 仅允许次数位于 -{} 至 {} 之间，实际收到 {}",
                degree, degree, degree, index_m
            ),
            Self::AcnIndexOutOfRange { acn, max_channels } => write!(
                f,
                "通道序号越界：收到序号 {}，当前阶数总通道数为 {}",
                acn, max_channels
            ),
            Self::ChannelCountMismatch { required, actual } => write!(
                f,
                "通道数量不匹配：预期 {} 通道，实际收到 {} 通道",
                required, actual
            ),
            Self::FuMaOrderUnsupported { order } => write!(
                f,
                "不支持的传统一阶格式转换：收到 {} 阶，仅一阶四通道支持兼容换算",
                order
            ),
            Self::InvalidChannelPermutation { reason } => {
                write!(f, "通道重排映射校验失败：{}", reason)
            }
            Self::NonFiniteParameter { field } => {
                write!(f, "参数包含非有限浮点数值：{}", field)
            }
            Self::MatrixNotOrthogonal {
                frobenius_error,
                tolerance,
            } => write!(
                f,
                "旋转矩阵不满足正交性约束：误差为 {:.8}，超过允许阈值 {:.8}",
                frobenius_error, tolerance
            ),
            Self::ImproperRotationDeterminant { determinant } => write!(
                f,
                "旋转矩阵行列式非法：计算值为 {:.8}，右手正交旋转矩阵要求行列式接近正一",
                determinant
            ),
            Self::InvalidInterpolationSteps { steps } => {
                write!(f, "平滑旋转插值步数非法：收到 {}，必须至少为 1 步", steps)
            }
            Self::InvalidCacheCapacity { capacity } => {
                write!(f, "旋转矩阵缓存容量非法：收到 {}，必须至少为 1", capacity)
            }
            Self::InvalidBeamWeights { reason } => {
                write!(f, "波束成形阶数权重非法：{}", reason)
            }
            Self::EmptyBeamArray => write!(f, "多波束阵列不能为空，至少需要配置一个虚拟麦克风指向"),
            Self::EmptySpeakerLayout => {
                write!(f, "扬声器阵列布局不能为空，至少需要配置一个扬声器位置")
            }
            Self::DuplicateSpeakerPosition {
                first_index,
                second_index,
            } => write!(
                f,
                "扬声器阵列存在重合位置：索引 {} 与索引 {} 方向过于接近",
                first_index, second_index
            ),
            Self::InvalidRegularization { lambda } => {
                write!(f, "正则化系数非法：收到 {}，必须为有限非负数", lambda)
            }
            Self::SingularLinearSystem => {
                write!(f, "解码矩阵求逆失败：线性方程组奇异或数值病态")
            }
            Self::FrameLengthMismatch { required, actual } => write!(
                f,
                "音频帧通道长度不匹配：预期 {}，实际收到 {}",
                required, actual
            ),
        }
    }
}

impl std::error::Error for HoaSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HoaOrder {
    Order1 = 1,
    Order2 = 2,
    Order3 = 3,
    Order4 = 4,
    Order5 = 5,
}

impl HoaOrder {
    pub fn from_usize(order: usize) -> Result<Self, HoaSpecError> {
        match order {
            1 => Ok(Self::Order1),
            2 => Ok(Self::Order2),
            3 => Ok(Self::Order3),
            4 => Ok(Self::Order4),
            5 => Ok(Self::Order5),
            other => Err(HoaSpecError::InvalidOrder { order: other }),
        }
    }

    pub fn as_usize(self) -> usize {
        self as usize
    }

    pub fn channel_count(self) -> usize {
        let l = self.as_usize();
        (l + 1) * (l + 1)
    }

    pub fn all_orders() -> [Self; 5] {
        [
            Self::Order1,
            Self::Order2,
            Self::Order3,
            Self::Order4,
            Self::Order5,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalizationConvention {
    Sn3d,
    N3d,
    FuMa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelOrdering {
    Acn,
    FuMa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SphericalHarmonicIndex {
    pub degree: usize,
    pub order_m: isize,
    pub acn: usize,
}

pub fn acn_from_degree_order(
    degree: usize,
    order_m: isize,
    max_order: HoaOrder,
) -> Result<usize, HoaSpecError> {
    if degree > max_order.as_usize() {
        return Err(HoaSpecError::DegreeOutOfRange {
            degree,
            max_order: max_order.as_usize(),
        });
    }
    let deg_i = degree as isize;
    if order_m < -deg_i || order_m > deg_i {
        return Err(HoaSpecError::OrderIndexOutOfRange {
            degree,
            index_m: order_m,
        });
    }
    let acn_i = deg_i * deg_i + deg_i + order_m;
    Ok(acn_i as usize)
}

pub fn degree_order_from_acn(
    acn: usize,
    max_order: HoaOrder,
) -> Result<SphericalHarmonicIndex, HoaSpecError> {
    let max_channels = max_order.channel_count();
    if acn >= max_channels {
        return Err(HoaSpecError::AcnIndexOutOfRange { acn, max_channels });
    }
    let mut degree = (acn as f64).sqrt().floor() as usize;
    while (degree + 1) * (degree + 1) <= acn {
        degree += 1;
    }
    while degree * degree > acn {
        degree -= 1;
    }
    let order_m = acn as isize - (degree * degree + degree) as isize;
    Ok(SphericalHarmonicIndex {
        degree,
        order_m,
        acn,
    })
}

pub fn sn3d_to_n3d_scale(degree: usize) -> f64 {
    ((2 * degree + 1) as f64).sqrt()
}

pub fn n3d_to_sn3d_scale(degree: usize) -> f64 {
    1.0 / sn3d_to_n3d_scale(degree)
}

pub fn normalization_conversion_gains(
    order: HoaOrder,
    from: NormalizationConvention,
    to: NormalizationConvention,
) -> Result<Vec<f64>, HoaSpecError> {
    if (from == NormalizationConvention::FuMa || to == NormalizationConvention::FuMa)
        && order != HoaOrder::Order1
    {
        return Err(HoaSpecError::FuMaOrderUnsupported {
            order: order.as_usize(),
        });
    }
    let channels = order.channel_count();
    let mut gains = vec![1.0; channels];
    if from == to {
        return Ok(gains);
    }
    for (acn, slot) in gains.iter_mut().enumerate() {
        let idx = degree_order_from_acn(acn, order)?;
        let to_sn3d = match from {
            NormalizationConvention::Sn3d => 1.0,
            NormalizationConvention::N3d => n3d_to_sn3d_scale(idx.degree),
            NormalizationConvention::FuMa => {
                if acn == 0 {
                    SQRT_2
                } else {
                    1.0
                }
            }
        };
        let from_sn3d = match to {
            NormalizationConvention::Sn3d => 1.0,
            NormalizationConvention::N3d => sn3d_to_n3d_scale(idx.degree),
            NormalizationConvention::FuMa => {
                if acn == 0 {
                    FRAC_1_SQRT_2
                } else {
                    1.0
                }
            }
        };
        *slot = to_sn3d * from_sn3d;
    }
    Ok(gains)
}

pub fn convert_channel_format(
    order: HoaOrder,
    from_ordering: ChannelOrdering,
    from_norm: NormalizationConvention,
    to_ordering: ChannelOrdering,
    to_norm: NormalizationConvention,
    input: &[f64],
) -> Result<Vec<f64>, HoaSpecError> {
    let required = order.channel_count();
    if input.len() != required {
        return Err(HoaSpecError::ChannelCountMismatch {
            required,
            actual: input.len(),
        });
    }
    for &value in input {
        if !value.is_finite() {
            return Err(HoaSpecError::NonFiniteParameter {
                field: "输入通道样本".to_string(),
            });
        }
    }
    if (from_ordering == ChannelOrdering::FuMa
        || to_ordering == ChannelOrdering::FuMa
        || from_norm == NormalizationConvention::FuMa
        || to_norm == NormalizationConvention::FuMa)
        && order != HoaOrder::Order1
    {
        return Err(HoaSpecError::FuMaOrderUnsupported {
            order: order.as_usize(),
        });
    }

    let acn_in = match from_ordering {
        ChannelOrdering::Acn => input.to_vec(),
        ChannelOrdering::FuMa => vec![input[0], input[2], input[3], input[1]],
    };

    let gains = normalization_conversion_gains(order, from_norm, to_norm)?;
    let mut acn_out = vec![0.0; required];
    for i in 0..required {
        acn_out[i] = acn_in[i] * gains[i];
    }

    let final_out = match to_ordering {
        ChannelOrdering::Acn => acn_out,
        ChannelOrdering::FuMa => vec![acn_out[0], acn_out[3], acn_out[1], acn_out[2]],
    };
    Ok(final_out)
}

pub fn validate_channel_reordering(
    order: HoaOrder,
    permutation: &[usize],
) -> Result<(), HoaSpecError> {
    let required = order.channel_count();
    if permutation.len() != required {
        return Err(HoaSpecError::InvalidChannelPermutation {
            reason: format!("映射长度应为 {}，实际收到 {}", required, permutation.len()),
        });
    }
    let mut seen = BTreeSet::new();
    for &target in permutation {
        if target >= required {
            return Err(HoaSpecError::InvalidChannelPermutation {
                reason: format!("通道索引 {} 超出有效范围 0..{}", target, required),
            });
        }
        if !seen.insert(target) {
            return Err(HoaSpecError::InvalidChannelPermutation {
                reason: format!("通道索引 {} 重复出现", target),
            });
        }
    }
    Ok(())
}

pub fn reorder_channels(
    order: HoaOrder,
    input: &[f64],
    permutation: &[usize],
) -> Result<Vec<f64>, HoaSpecError> {
    let required = order.channel_count();
    if input.len() != required {
        return Err(HoaSpecError::ChannelCountMismatch {
            required,
            actual: input.len(),
        });
    }
    validate_channel_reordering(order, permutation)?;
    let mut output = vec![0.0; required];
    for (dst, &src) in permutation.iter().enumerate() {
        output[dst] = input[src];
    }
    Ok(output)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalDirection {
    pub azimuth_rad: f64,
    pub elevation_rad: f64,
}

impl SphericalDirection {
    pub fn from_radians(azimuth_rad: f64, elevation_rad: f64) -> Result<Self, HoaSpecError> {
        if !azimuth_rad.is_finite() {
            return Err(HoaSpecError::NonFiniteParameter {
                field: "方位角弧度".to_string(),
            });
        }
        if !elevation_rad.is_finite() {
            return Err(HoaSpecError::NonFiniteParameter {
                field: "仰角弧度".to_string(),
            });
        }
        let half_pi = PI * 0.5;
        if elevation_rad < -half_pi - 1.0e-9 || elevation_rad > half_pi + 1.0e-9 {
            return Err(HoaSpecError::InvalidBeamWeights {
                reason: format!("仰角超出正负二分之派范围：收到 {:.6} 弧度", elevation_rad),
            });
        }
        Ok(Self {
            azimuth_rad,
            elevation_rad: elevation_rad.clamp(-half_pi, half_pi),
        })
    }

    pub fn from_degrees(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, HoaSpecError> {
        if !azimuth_deg.is_finite() {
            return Err(HoaSpecError::NonFiniteParameter {
                field: "方位角角度".to_string(),
            });
        }
        if !elevation_deg.is_finite() {
            return Err(HoaSpecError::NonFiniteParameter {
                field: "仰角角度".to_string(),
            });
        }
        Self::from_radians(azimuth_deg.to_radians(), elevation_deg.to_radians())
    }

    pub fn to_cartesian(self) -> [f64; 3] {
        let cos_el = self.elevation_rad.cos();
        [
            cos_el * self.azimuth_rad.cos(),
            cos_el * self.azimuth_rad.sin(),
            self.elevation_rad.sin(),
        ]
    }

    pub fn from_cartesian(vec: [f64; 3]) -> Result<Self, HoaSpecError> {
        for &c in &vec {
            if !c.is_finite() {
                return Err(HoaSpecError::NonFiniteParameter {
                    field: "三维方向向量".to_string(),
                });
            }
        }
        let norm = (vec[0] * vec[0] + vec[1] * vec[1] + vec[2] * vec[2]).sqrt();
        if norm <= SINGULAR_PIVOT_EPSILON {
            return Err(HoaSpecError::InvalidBeamWeights {
                reason: "三维方向向量长度不能为零".to_string(),
            });
        }
        let x = vec[0] / norm;
        let y = vec[1] / norm;
        let z = (vec[2] / norm).clamp(-1.0, 1.0);
        Self::from_radians(y.atan2(x), z.asin())
    }
}

fn factorial(n: usize) -> f64 {
    let mut acc = 1.0;
    for k in 2..=n {
        acc *= k as f64;
    }
    acc
}

fn double_factorial_odd(m: usize) -> f64 {
    let mut acc = 1.0;
    let mut k = 1;
    while k <= m {
        acc *= (2 * k - 1) as f64;
        k += 1;
    }
    acc
}

pub fn associated_legendre(degree: usize, abs_m: usize, x: f64) -> f64 {
    if abs_m > degree {
        return 0.0;
    }
    let clamped_x = x.clamp(-1.0, 1.0);
    let p_mm = if abs_m == 0 {
        1.0
    } else {
        let sin_theta = (1.0 - clamped_x * clamped_x).max(0.0).sqrt();
        double_factorial_odd(abs_m) * sin_theta.powi(abs_m as i32)
    };
    if degree == abs_m {
        return p_mm;
    }
    let p_m1_m = clamped_x * ((2 * abs_m + 1) as f64) * p_mm;
    if degree == abs_m + 1 {
        return p_m1_m;
    }
    let mut p_prev2 = p_mm;
    let mut p_prev1 = p_m1_m;
    for l in (abs_m + 2)..=degree {
        let l_f = l as f64;
        let m_f = abs_m as f64;
        let p_curr =
            ((2.0 * l_f - 1.0) * clamped_x * p_prev1 - (l_f + m_f - 1.0) * p_prev2) / (l_f - m_f);
        p_prev2 = p_prev1;
        p_prev1 = p_curr;
    }
    p_prev1
}

pub fn legendre_polynomial(degree: usize, x: f64) -> f64 {
    associated_legendre(degree, 0, x)
}

fn legendre_derivative(degree: usize, x: f64) -> f64 {
    if degree == 0 {
        return 0.0;
    }
    let clamped = x.clamp(-1.0, 1.0);
    let denom = 1.0 - clamped * clamped;
    if denom.abs() < 1.0e-14 {
        let sign = if clamped < 0.0 && degree % 2 == 0 {
            -1.0
        } else {
            1.0
        };
        return sign * (degree * (degree + 1)) as f64 * 0.5;
    }
    let p_l = legendre_polynomial(degree, clamped);
    let p_l_minus_1 = legendre_polynomial(degree - 1, clamped);
    (degree as f64) * (p_l_minus_1 - clamped * p_l) / denom
}

pub fn legendre_largest_root(degree: usize) -> f64 {
    if degree == 0 {
        return 0.0;
    }
    if degree == 1 {
        return 0.0;
    }
    let n_f = degree as f64;
    let mut x = (PI * (1.0 - 0.25) / (n_f + 0.5)).cos();
    for _ in 0..48 {
        let val = legendre_polynomial(degree, x);
        let deriv = legendre_derivative(degree, x);
        if deriv.abs() < 1.0e-15 {
            break;
        }
        let step = val / deriv;
        x -= step;
        if step.abs() < 1.0e-14 {
            break;
        }
    }
    x.clamp(-1.0, 1.0)
}

pub fn evaluate_spherical_harmonics(
    order: HoaOrder,
    direction: SphericalDirection,
    norm: NormalizationConvention,
) -> Result<Vec<f64>, HoaSpecError> {
    if norm == NormalizationConvention::FuMa && order != HoaOrder::Order1 {
        return Err(HoaSpecError::FuMaOrderUnsupported {
            order: order.as_usize(),
        });
    }
    let channels = order.channel_count();
    let mut coeffs = vec![0.0; channels];
    let sin_el = direction.elevation_rad.sin();
    let az = direction.azimuth_rad;
    for l in 0..=order.as_usize() {
        let n3d_factor = if norm == NormalizationConvention::N3d {
            sn3d_to_n3d_scale(l)
        } else {
            1.0
        };
        for m in -(l as isize)..=(l as isize) {
            let abs_m = m.unsigned_abs();
            let delta_m0 = if m == 0 { 1.0 } else { 0.0 };
            let sn3d_norm = ((2.0 - delta_m0) * factorial(l - abs_m) / factorial(l + abs_m)).sqrt();
            let p_lm = associated_legendre(l, abs_m, sin_el);
            let trig = if m > 0 {
                ((abs_m as f64) * az).cos()
            } else if m < 0 {
                ((abs_m as f64) * az).sin()
            } else {
                1.0
            };
            let acn = ((l * l + l) as isize + m) as usize;
            let mut val = sn3d_norm * p_lm * trig * n3d_factor;
            if norm == NormalizationConvention::FuMa && acn == 0 {
                val *= FRAC_1_SQRT_2;
            }
            coeffs[acn] = val;
        }
    }
    Ok(coeffs)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesYpr {
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
}

impl EulerAnglesYpr {
    pub fn from_radians(yaw_rad: f64, pitch_rad: f64, roll_rad: f64) -> Result<Self, HoaSpecError> {
        if !yaw_rad.is_finite() {
            return Err(HoaSpecError::NonFiniteParameter {
                field: "偏航角弧度".to_string(),
            });
        }
        if !pitch_rad.is_finite() {
            return Err(HoaSpecError::NonFiniteParameter {
                field: "俯仰角弧度".to_string(),
            });
        }
        if !roll_rad.is_finite() {
            return Err(HoaSpecError::NonFiniteParameter {
                field: "滚转角弧度".to_string(),
            });
        }
        Ok(Self {
            yaw_rad,
            pitch_rad,
            roll_rad,
        })
    }

    pub fn from_degrees(yaw_deg: f64, pitch_deg: f64, roll_deg: f64) -> Result<Self, HoaSpecError> {
        Self::from_radians(
            yaw_deg.to_radians(),
            pitch_deg.to_radians(),
            roll_deg.to_radians(),
        )
    }

    pub fn to_rotation_matrix(self) -> RotationMatrix3x3 {
        let (sy, cy) = self.yaw_rad.sin_cos();
        let (sp, cp) = self.pitch_rad.sin_cos();
        let (sr, cr) = self.roll_rad.sin_cos();
        RotationMatrix3x3 {
            rows: [
                [cy * cp, cy * sp * sr - sy * cr, cy * sp * cr + sy * sr],
                [sy * cp, sy * sp * sr + cy * cr, sy * sp * cr - cy * sr],
                [-sp, cp * sr, cp * cr],
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesZyz {
    pub alpha_rad: f64,
    pub beta_rad: f64,
    pub gamma_rad: f64,
}

impl EulerAnglesZyz {
    pub fn from_radians(
        alpha_rad: f64,
        beta_rad: f64,
        gamma_rad: f64,
    ) -> Result<Self, HoaSpecError> {
        if !alpha_rad.is_finite() || !beta_rad.is_finite() || !gamma_rad.is_finite() {
            return Err(HoaSpecError::NonFiniteParameter {
                field: "欧拉角参数".to_string(),
            });
        }
        Ok(Self {
            alpha_rad,
            beta_rad,
            gamma_rad,
        })
    }

    pub fn to_rotation_matrix(self) -> RotationMatrix3x3 {
        let (sa, ca) = self.alpha_rad.sin_cos();
        let (sb, cb) = self.beta_rad.sin_cos();
        let (sg, cg) = self.gamma_rad.sin_cos();
        RotationMatrix3x3 {
            rows: [
                [ca * cb * cg - sa * sg, -ca * cb * sg - sa * cg, ca * sb],
                [sa * cb * cg + ca * sg, -sa * cb * sg + ca * cg, sa * sb],
                [-sb * cg, sb * sg, cb],
            ],
        }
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

    pub fn from_rows(rows: [[f64; 3]; 3]) -> Result<Self, HoaSpecError> {
        for row in &rows {
            for &v in row {
                if !v.is_finite() {
                    return Err(HoaSpecError::NonFiniteParameter {
                        field: "三维旋转矩阵元素".to_string(),
                    });
                }
            }
        }
        let mat = Self { rows };
        mat.validate()?;
        Ok(mat)
    }

    pub fn determinant(&self) -> f64 {
        let m = &self.rows;
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    }

    pub fn orthogonality_error(&self) -> f64 {
        let m = &self.rows;
        let mut sum_sq = 0.0;
        for i in 0..3 {
            for j in 0..3 {
                let mut dot = 0.0;
                for k in 0..3 {
                    dot += m[k][i] * m[k][j];
                }
                let required = if i == j { 1.0 } else { 0.0 };
                let diff = dot - required;
                sum_sq += diff * diff;
            }
        }
        sum_sq.sqrt()
    }

    pub fn validate(&self) -> Result<(), HoaSpecError> {
        let err = self.orthogonality_error();
        if err > ORTHOGONALITY_TOLERANCE {
            return Err(HoaSpecError::MatrixNotOrthogonal {
                frobenius_error: err,
                tolerance: ORTHOGONALITY_TOLERANCE,
            });
        }
        let det = self.determinant();
        if (det - 1.0).abs() > ORTHOGONALITY_TOLERANCE {
            return Err(HoaSpecError::ImproperRotationDeterminant { determinant: det });
        }
        Ok(())
    }

    pub fn apply_vec(&self, v: [f64; 3]) -> [f64; 3] {
        let m = &self.rows;
        [
            m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
            m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
            m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
        ]
    }

    fn to_quaternion(&self) -> [f64; 4] {
        let m = &self.rows;
        let trace = m[0][0] + m[1][1] + m[2][2];
        let (w, x, y, z) = if trace > 0.0 {
            let s = (trace + 1.0).sqrt() * 2.0;
            (
                0.25 * s,
                (m[2][1] - m[1][2]) / s,
                (m[0][2] - m[2][0]) / s,
                (m[1][0] - m[0][1]) / s,
            )
        } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
            let s = (1.0 + m[0][0] - m[1][1] - m[2][2]).sqrt() * 2.0;
            (
                (m[2][1] - m[1][2]) / s,
                0.25 * s,
                (m[0][1] + m[1][0]) / s,
                (m[0][2] + m[2][0]) / s,
            )
        } else if m[1][1] > m[2][2] {
            let s = (1.0 + m[1][1] - m[0][0] - m[2][2]).sqrt() * 2.0;
            (
                (m[0][2] - m[2][0]) / s,
                (m[0][1] + m[1][0]) / s,
                0.25 * s,
                (m[1][2] + m[2][1]) / s,
            )
        } else {
            let s = (1.0 + m[2][2] - m[0][0] - m[1][1]).sqrt() * 2.0;
            (
                (m[1][0] - m[0][1]) / s,
                (m[0][2] + m[2][0]) / s,
                (m[1][2] + m[2][1]) / s,
                0.25 * s,
            )
        };
        let norm = (w * w + x * x + y * y + z * z).sqrt().max(1.0e-15);
        [w / norm, x / norm, y / norm, z / norm]
    }

    fn from_quaternion(q: [f64; 4]) -> Self {
        let norm = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3])
            .sqrt()
            .max(1.0e-15);
        let (w, x, y, z) = (q[0] / norm, q[1] / norm, q[2] / norm, q[3] / norm);
        Self {
            rows: [
                [
                    1.0 - 2.0 * (y * y + z * z),
                    2.0 * (x * y - z * w),
                    2.0 * (x * z + y * w),
                ],
                [
                    2.0 * (x * y + z * w),
                    1.0 - 2.0 * (x * x + z * z),
                    2.0 * (y * z - x * w),
                ],
                [
                    2.0 * (x * z - y * w),
                    2.0 * (y * z + x * w),
                    1.0 - 2.0 * (x * x + y * y),
                ],
            ],
        }
    }

    pub fn slerp(start: &Self, end: &Self, t: f64) -> Result<Self, HoaSpecError> {
        if !t.is_finite() {
            return Err(HoaSpecError::NonFiniteParameter {
                field: "插值比例参数".to_string(),
            });
        }
        start.validate()?;
        end.validate()?;
        let clamped_t = t.clamp(0.0, 1.0);
        let q0 = start.to_quaternion();
        let mut q1 = end.to_quaternion();
        let mut dot = q0[0] * q1[0] + q0[1] * q1[1] + q0[2] * q1[2] + q0[3] * q1[3];
        if dot < 0.0 {
            dot = -dot;
            q1 = [-q1[0], -q1[1], -q1[2], -q1[3]];
        }
        let q_out = if dot > 0.999995 {
            [
                q0[0] + clamped_t * (q1[0] - q0[0]),
                q0[1] + clamped_t * (q1[1] - q0[1]),
                q0[2] + clamped_t * (q1[2] - q0[2]),
                q0[3] + clamped_t * (q1[3] - q0[3]),
            ]
        } else {
            let theta = dot.clamp(-1.0, 1.0).acos();
            let sin_theta = theta.sin();
            let w0 = ((1.0 - clamped_t) * theta).sin() / sin_theta;
            let w1 = (clamped_t * theta).sin() / sin_theta;
            [
                w0 * q0[0] + w1 * q1[0],
                w0 * q0[1] + w1 * q1[1],
                w0 * q0[2] + w1 * q1[2],
                w0 * q0[3] + w1 * q1[3],
            ]
        };
        Ok(Self::from_quaternion(q_out))
    }

    fn quantization_key(&self) -> [i64; 9] {
        let m = &self.rows;
        let quant = |v: f64| (v * CACHE_QUANTIZATION_SCALE).round() as i64;
        [
            quant(m[0][0]),
            quant(m[0][1]),
            quant(m[0][2]),
            quant(m[1][0]),
            quant(m[1][1]),
            quant(m[1][2]),
            quant(m[2][0]),
            quant(m[2][1]),
            quant(m[2][2]),
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RotationBlock {
    pub degree: usize,
    pub dim: usize,
    pub elements: Vec<f64>,
}

impl RotationBlock {
    pub fn get(&self, m: isize, n: isize) -> f64 {
        let l = self.degree as isize;
        let r = (m + l) as usize;
        let c = (n + l) as usize;
        self.elements[r * self.dim + c]
    }

    pub fn orthogonality_error(&self) -> f64 {
        let mut sum_sq = 0.0;
        for i in 0..self.dim {
            for j in 0..self.dim {
                let mut dot = 0.0;
                for k in 0..self.dim {
                    dot += self.elements[k * self.dim + i] * self.elements[k * self.dim + j];
                }
                let target = if i == j { 1.0 } else { 0.0 };
                let diff = dot - target;
                sum_sq += diff * diff;
            }
        }
        sum_sq.sqrt()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoaRotationMatrix {
    pub order: HoaOrder,
    pub source_matrix: RotationMatrix3x3,
    pub blocks: Vec<RotationBlock>,
}

fn ir_p(i: isize, l: isize, a: isize, b: isize, r1: &RotationBlock, r_prev: &RotationBlock) -> f64 {
    if b == l {
        r1.get(i, 1) * r_prev.get(a, l - 1) - r1.get(i, -1) * r_prev.get(a, -(l - 1))
    } else if b == -l {
        r1.get(i, 1) * r_prev.get(a, -(l - 1)) + r1.get(i, -1) * r_prev.get(a, l - 1)
    } else {
        r1.get(i, 0) * r_prev.get(a, b)
    }
}

fn ir_u(l: isize, m: isize, n: isize, r1: &RotationBlock, r_prev: &RotationBlock) -> f64 {
    ir_p(0, l, m, n, r1, r_prev)
}

fn ir_v(l: isize, m: isize, n: isize, r1: &RotationBlock, r_prev: &RotationBlock) -> f64 {
    if m == 0 {
        ir_p(1, l, 1, n, r1, r_prev) + ir_p(-1, l, -1, n, r1, r_prev)
    } else if m > 0 {
        let delta = if m == 1 { 1.0 } else { 0.0 };
        let term1 = ir_p(1, l, m - 1, n, r1, r_prev) * (1.0_f64 + delta).sqrt();
        let term2 = if m == 1 {
            0.0
        } else {
            ir_p(-1, l, -(m - 1), n, r1, r_prev)
        };
        term1 - term2
    } else {
        let delta = if m == -1 { 1.0 } else { 0.0 };
        let term1 = if m == -1 {
            0.0
        } else {
            ir_p(1, l, m + 1, n, r1, r_prev)
        };
        let term2 = ir_p(-1, l, -(m + 1), n, r1, r_prev) * (1.0_f64 + delta).sqrt();
        term1 + term2
    }
}

fn ir_w(l: isize, m: isize, n: isize, r1: &RotationBlock, r_prev: &RotationBlock) -> f64 {
    if m > 0 {
        ir_p(1, l, m + 1, n, r1, r_prev) + ir_p(-1, l, -(m + 1), n, r1, r_prev)
    } else {
        ir_p(1, l, m - 1, n, r1, r_prev) - ir_p(-1, l, -(m - 1), n, r1, r_prev)
    }
}

impl HoaRotationMatrix {
    pub fn from_rotation_matrix(
        order: HoaOrder,
        matrix: RotationMatrix3x3,
    ) -> Result<Self, HoaSpecError> {
        matrix.validate()?;
        let max_l = order.as_usize();
        let mut blocks = Vec::with_capacity(max_l + 1);

        blocks.push(RotationBlock {
            degree: 0,
            dim: 1,
            elements: vec![1.0],
        });

        let m = &matrix.rows;
        let r1 = RotationBlock {
            degree: 1,
            dim: 3,
            elements: vec![
                m[1][1], m[1][2], m[1][0], m[2][1], m[2][2], m[2][0], m[0][1], m[0][2], m[0][0],
            ],
        };
        blocks.push(r1);

        for l in 2..=max_l {
            let dim = 2 * l + 1;
            let mut elements = vec![0.0; dim * dim];
            let l_i = l as isize;
            let r1_ref = &blocks[1];
            let r_prev = &blocks[l - 1];

            for m_idx in -l_i..=l_i {
                for n_idx in -l_i..=l_i {
                    let denom = if n_idx.abs() == l_i {
                        (2 * l * (2 * l - 1)) as f64
                    } else {
                        ((l_i + n_idx) * (l_i - n_idx)) as f64
                    };

                    let abs_m = m_idx.abs();
                    let delta_m0 = if m_idx == 0 { 1.0 } else { 0.0 };

                    let u_coeff = (((l_i + m_idx) * (l_i - m_idx)) as f64 / denom).sqrt();
                    let v_coeff = 0.5
                        * (((1.0 + delta_m0) * ((l_i + abs_m - 1) * (l_i + abs_m)) as f64) / denom)
                            .sqrt()
                        * (1.0 - 2.0 * delta_m0);
                    let w_coeff = if m_idx == 0 || l_i - abs_m < 2 {
                        0.0
                    } else {
                        -0.5 * ((((l_i - abs_m - 1) * (l_i - abs_m)) as f64) / denom).sqrt()
                    };

                    let mut val = 0.0;
                    if u_coeff.abs() > 0.0 {
                        val += u_coeff * ir_u(l_i, m_idx, n_idx, r1_ref, r_prev);
                    }
                    if v_coeff.abs() > 0.0 {
                        val += v_coeff * ir_v(l_i, m_idx, n_idx, r1_ref, r_prev);
                    }
                    if w_coeff.abs() > 0.0 {
                        val += w_coeff * ir_w(l_i, m_idx, n_idx, r1_ref, r_prev);
                    }

                    let row = (m_idx + l_i) as usize;
                    let col = (n_idx + l_i) as usize;
                    elements[row * dim + col] = val;
                }
            }

            blocks.push(RotationBlock {
                degree: l,
                dim,
                elements,
            });
        }

        Ok(Self {
            order,
            source_matrix: matrix,
            blocks,
        })
    }

    pub fn from_ypr(order: HoaOrder, ypr: EulerAnglesYpr) -> Result<Self, HoaSpecError> {
        Self::from_rotation_matrix(order, ypr.to_rotation_matrix())
    }

    pub fn from_zyz(order: HoaOrder, zyz: EulerAnglesZyz) -> Result<Self, HoaSpecError> {
        Self::from_rotation_matrix(order, zyz.to_rotation_matrix())
    }

    pub fn apply(&self, hoa_frame: &[f64]) -> Result<Vec<f64>, HoaSpecError> {
        let required = self.order.channel_count();
        if hoa_frame.len() != required {
            return Err(HoaSpecError::FrameLengthMismatch {
                required,
                actual: hoa_frame.len(),
            });
        }
        let mut out = vec![0.0; required];
        for block in &self.blocks {
            let offset = block.degree * block.degree;
            let dim = block.dim;
            for r in 0..dim {
                let mut acc = 0.0;
                for c in 0..dim {
                    acc += block.elements[r * dim + c] * hoa_frame[offset + c];
                }
                out[offset + r] = acc;
            }
        }
        Ok(out)
    }

    pub fn max_block_orthogonality_error(&self) -> f64 {
        self.blocks
            .iter()
            .map(RotationBlock::orthogonality_error)
            .fold(0.0, f64::max)
    }
}

pub fn build_smooth_rotation_trajectory(
    order: HoaOrder,
    start: RotationMatrix3x3,
    end: RotationMatrix3x3,
    steps: usize,
) -> Result<Vec<HoaRotationMatrix>, HoaSpecError> {
    if steps == 0 {
        return Err(HoaSpecError::InvalidInterpolationSteps { steps });
    }
    start.validate()?;
    end.validate()?;
    let mut trajectory = Vec::with_capacity(steps);
    for idx in 0..steps {
        let t = if steps == 1 {
            1.0
        } else {
            idx as f64 / (steps - 1) as f64
        };
        let step_mat = RotationMatrix3x3::slerp(&start, &end, t)?;
        trajectory.push(HoaRotationMatrix::from_rotation_matrix(order, step_mat)?);
    }
    Ok(trajectory)
}

pub fn apply_smooth_rotation_block(
    order: HoaOrder,
    start: RotationMatrix3x3,
    end: RotationMatrix3x3,
    frames: &[Vec<f64>],
) -> Result<Vec<Vec<f64>>, HoaSpecError> {
    if frames.is_empty() {
        return Err(HoaSpecError::InvalidInterpolationSteps { steps: 0 });
    }
    let trajectory = build_smooth_rotation_trajectory(order, start, end, frames.len())?;
    let mut rotated = Vec::with_capacity(frames.len());
    for (rot, frame) in trajectory.iter().zip(frames.iter()) {
        rotated.push(rot.apply(frame)?);
    }
    Ok(rotated)
}

#[derive(Debug, Clone, PartialEq)]
pub struct RotationCacheStats {
    pub hits: usize,
    pub misses: usize,
    pub entries: usize,
    pub capacity: usize,
}

#[derive(Debug, Clone)]
pub struct RotationMatrixCache {
    order: HoaOrder,
    capacity: usize,
    entries: BTreeMap<[i64; 9], HoaRotationMatrix>,
    hits: usize,
    misses: usize,
}

impl RotationMatrixCache {
    pub fn new(order: HoaOrder, capacity: usize) -> Result<Self, HoaSpecError> {
        if capacity == 0 {
            return Err(HoaSpecError::InvalidCacheCapacity { capacity });
        }
        Ok(Self {
            order,
            capacity,
            entries: BTreeMap::new(),
            hits: 0,
            misses: 0,
        })
    }

    pub fn get_or_compute(
        &mut self,
        matrix: RotationMatrix3x3,
    ) -> Result<HoaRotationMatrix, HoaSpecError> {
        matrix.validate()?;
        let key = matrix.quantization_key();
        if let Some(cached) = self.entries.get(&key) {
            self.hits += 1;
            return Ok(cached.clone());
        }
        self.misses += 1;
        let computed = HoaRotationMatrix::from_rotation_matrix(self.order, matrix)?;
        if self.entries.len() >= self.capacity
            && let Some(first_key) = self.entries.keys().next().copied()
        {
            self.entries.remove(&first_key);
        }
        self.entries.insert(key, computed.clone());
        Ok(computed)
    }

    pub fn stats(&self) -> RotationCacheStats {
        RotationCacheStats {
            hits: self.hits,
            misses: self.misses,
            entries: self.entries.len(),
            capacity: self.capacity,
        }
    }

    pub fn verify_all_cached_orthogonality(&self, tolerance: f64) -> Result<f64, HoaSpecError> {
        if !tolerance.is_finite() || tolerance <= 0.0 {
            return Err(HoaSpecError::NonFiniteParameter {
                field: "正交性校验容差".to_string(),
            });
        }
        let mut worst = 0.0_f64;
        for rot in self.entries.values() {
            let err = rot.max_block_orthogonality_error();
            worst = worst.max(err);
            if err > tolerance {
                return Err(HoaSpecError::MatrixNotOrthogonal {
                    frobenius_error: err,
                    tolerance,
                });
            }
        }
        Ok(worst)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BeamPatternKind {
    HypercardioidMaxDi,
    MaxRe,
    InPhaseCardioid,
    CustomAxisymmetric(Vec<f64>),
}

pub fn max_re_modal_weights(order: HoaOrder) -> Vec<f64> {
    let l_max = order.as_usize();
    let r_e = legendre_largest_root(l_max + 1);
    (0..=l_max).map(|l| legendre_polynomial(l, r_e)).collect()
}

pub fn max_re_approx_root(order: HoaOrder) -> f64 {
    let l_f = order.as_usize() as f64;
    (137.9_f64 / (l_f + 1.51)).to_radians().cos()
}

pub fn beam_order_weights(
    order: HoaOrder,
    pattern: &BeamPatternKind,
) -> Result<Vec<f64>, HoaSpecError> {
    let l_max = order.as_usize();
    let raw: Vec<f64> = match pattern {
        BeamPatternKind::HypercardioidMaxDi => (0..=l_max).map(|l| (2 * l + 1) as f64).collect(),
        BeamPatternKind::MaxRe => {
            let a_l = max_re_modal_weights(order);
            (0..=l_max).map(|l| ((2 * l + 1) as f64) * a_l[l]).collect()
        }
        BeamPatternKind::InPhaseCardioid => {
            let num = factorial(l_max) * factorial(l_max + 1);
            (0..=l_max)
                .map(|l| {
                    let denom = factorial(l_max + l + 1) * factorial(l_max - l);
                    ((2 * l + 1) as f64) * num / denom
                })
                .collect()
        }
        BeamPatternKind::CustomAxisymmetric(weights) => {
            if weights.len() != l_max + 1 {
                return Err(HoaSpecError::InvalidBeamWeights {
                    reason: format!(
                        "自定义阶数权重长度应为 {}，实际收到 {}",
                        l_max + 1,
                        weights.len()
                    ),
                });
            }
            for &w in weights {
                if !w.is_finite() {
                    return Err(HoaSpecError::NonFiniteParameter {
                        field: "自定义波束阶数权重".to_string(),
                    });
                }
            }
            weights.clone()
        }
    };

    let sum: f64 = raw.iter().sum();
    if !sum.is_finite() || sum.abs() <= SINGULAR_PIVOT_EPSILON {
        return Err(HoaSpecError::InvalidBeamWeights {
            reason: "波束阶数权重总和接近零，无法归一化主瓣增益".to_string(),
        });
    }
    Ok(raw.into_iter().map(|w| w / sum).collect())
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamformerVector {
    pub order: HoaOrder,
    pub steering: SphericalDirection,
    pub norm: NormalizationConvention,
    pub order_weights: Vec<f64>,
    pub channel_weights: Vec<f64>,
}

impl BeamformerVector {
    pub fn build(
        order: HoaOrder,
        steering: SphericalDirection,
        pattern: &BeamPatternKind,
        norm: NormalizationConvention,
    ) -> Result<Self, HoaSpecError> {
        if norm == NormalizationConvention::FuMa {
            return Err(HoaSpecError::FuMaOrderUnsupported {
                order: order.as_usize(),
            });
        }
        let g_l = beam_order_weights(order, pattern)?;
        let sh_sn3d = evaluate_spherical_harmonics(order, steering, NormalizationConvention::Sn3d)?;
        let channels = order.channel_count();
        let mut channel_weights = vec![0.0; channels];
        for acn in 0..channels {
            let idx = degree_order_from_acn(acn, order)?;
            let scale = if norm == NormalizationConvention::N3d {
                n3d_to_sn3d_scale(idx.degree)
            } else {
                1.0
            };
            channel_weights[acn] = g_l[idx.degree] * sh_sn3d[acn] * scale;
        }
        Ok(Self {
            order,
            steering,
            norm,
            order_weights: g_l,
            channel_weights,
        })
    }

    pub fn apply(&self, hoa_frame: &[f64]) -> Result<f64, HoaSpecError> {
        let required = self.order.channel_count();
        if hoa_frame.len() != required {
            return Err(HoaSpecError::FrameLengthMismatch {
                required,
                actual: hoa_frame.len(),
            });
        }
        let mut sum = 0.0;
        for (w, s) in self.channel_weights.iter().zip(hoa_frame.iter()) {
            sum += w * s;
        }
        Ok(sum)
    }

    pub fn response_at_angle(&self, off_axis_rad: f64) -> f64 {
        let cos_gamma = off_axis_rad.cos();
        self.order_weights
            .iter()
            .enumerate()
            .map(|(l, &g)| g * legendre_polynomial(l, cos_gamma))
            .sum()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamPatternMetrics {
    pub directivity_factor: f64,
    pub directivity_index_db: f64,
    pub sidelobe_suppression_db: f64,
    pub front_to_back_db: f64,
    pub half_power_beamwidth_deg: f64,
}

pub fn evaluate_beam_metrics(
    order: HoaOrder,
    pattern: &BeamPatternKind,
) -> Result<BeamPatternMetrics, HoaSpecError> {
    let g_l = beam_order_weights(order, pattern)?;
    let on_axis: f64 = g_l.iter().sum();
    let diffuse_power: f64 = g_l
        .iter()
        .enumerate()
        .map(|(l, &g)| (g * g) / ((2 * l + 1) as f64))
        .sum();
    let q = (on_axis * on_axis) / diffuse_power.max(SINGULAR_PIVOT_EPSILON);
    let di_db = 10.0 * q.log10();

    let eval_at = |angle_rad: f64| -> f64 {
        let c = angle_rad.cos();
        g_l.iter()
            .enumerate()
            .map(|(l, &g)| g * legendre_polynomial(l, c))
            .sum()
    };

    let sample_steps = 3600usize;
    let mut prev_mag = eval_at(0.0).abs();
    let mut left_main_lobe = false;
    let mut max_sidelobe = 0.0_f64;
    let mut hpbw_rad = PI;
    let mut found_hpbw = false;
    let half_power_amp = FRAC_1_SQRT_2 * on_axis.abs();

    for i in 1..=sample_steps {
        let angle = PI * (i as f64) / (sample_steps as f64);
        let val = eval_at(angle);
        let mag = val.abs();
        if !found_hpbw && mag <= half_power_amp {
            hpbw_rad = 2.0 * angle;
            found_hpbw = true;
        }
        if !left_main_lobe {
            if val <= 0.0 || mag > prev_mag + 1.0e-9 {
                left_main_lobe = true;
                max_sidelobe = max_sidelobe.max(mag);
            }
        } else {
            max_sidelobe = max_sidelobe.max(mag);
        }
        prev_mag = mag;
    }

    let slr_db = if max_sidelobe <= 1.0e-9 {
        120.0
    } else {
        20.0 * (on_axis.abs() / max_sidelobe).log10()
    };
    let back_mag = eval_at(PI).abs();
    let ftb_db = if back_mag <= 1.0e-9 {
        120.0
    } else {
        20.0 * (on_axis.abs() / back_mag).log10()
    };

    Ok(BeamPatternMetrics {
        directivity_factor: q,
        directivity_index_db: di_db,
        sidelobe_suppression_db: slr_db,
        front_to_back_db: ftb_db,
        half_power_beamwidth_deg: hpbw_rad.to_degrees(),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct VirtualMicrophoneSpec {
    pub label: String,
    pub direction: SphericalDirection,
    pub pattern: BeamPatternKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultiBeamArrayMatrix {
    pub order: HoaOrder,
    pub norm: NormalizationConvention,
    pub labels: Vec<String>,
    pub rows: Vec<Vec<f64>>,
}

impl MultiBeamArrayMatrix {
    pub fn build(
        order: HoaOrder,
        norm: NormalizationConvention,
        mics: &[VirtualMicrophoneSpec],
    ) -> Result<Self, HoaSpecError> {
        if mics.is_empty() {
            return Err(HoaSpecError::EmptyBeamArray);
        }
        let mut labels = Vec::with_capacity(mics.len());
        let mut rows = Vec::with_capacity(mics.len());
        for mic in mics {
            let bf = BeamformerVector::build(order, mic.direction, &mic.pattern, norm)?;
            labels.push(mic.label.clone());
            rows.push(bf.channel_weights);
        }
        Ok(Self {
            order,
            norm,
            labels,
            rows,
        })
    }

    pub fn virtual_stereo_pair(
        order: HoaOrder,
        half_angle_deg: f64,
        pattern: BeamPatternKind,
        norm: NormalizationConvention,
    ) -> Result<Self, HoaSpecError> {
        let left = VirtualMicrophoneSpec {
            label: "左虚拟话筒".to_string(),
            direction: SphericalDirection::from_degrees(half_angle_deg, 0.0)?,
            pattern: pattern.clone(),
        };
        let right = VirtualMicrophoneSpec {
            label: "右虚拟话筒".to_string(),
            direction: SphericalDirection::from_degrees(-half_angle_deg, 0.0)?,
            pattern,
        };
        Self::build(order, norm, &[left, right])
    }

    pub fn apply(&self, hoa_frame: &[f64]) -> Result<Vec<f64>, HoaSpecError> {
        let required = self.order.channel_count();
        if hoa_frame.len() != required {
            return Err(HoaSpecError::FrameLengthMismatch {
                required,
                actual: hoa_frame.len(),
            });
        }
        let mut out = Vec::with_capacity(self.rows.len());
        for row in &self.rows {
            let mut acc = 0.0;
            for (w, s) in row.iter().zip(hoa_frame.iter()) {
                acc += w * s;
            }
            out.push(acc);
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerPosition {
    pub label: String,
    pub direction: SphericalDirection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StandardSpeakerPreset {
    Stereo,
    Surround51,
    Atmos714,
    IcosahedronTDesign,
}

pub fn build_standard_speaker_layout(
    preset: StandardSpeakerPreset,
) -> Result<Vec<SpeakerPosition>, HoaSpecError> {
    match preset {
        StandardSpeakerPreset::Stereo => Ok(vec![
            SpeakerPosition {
                label: "L".to_string(),
                direction: SphericalDirection::from_degrees(30.0, 0.0)?,
            },
            SpeakerPosition {
                label: "R".to_string(),
                direction: SphericalDirection::from_degrees(-30.0, 0.0)?,
            },
        ]),
        StandardSpeakerPreset::Surround51 => {
            let specs = [
                ("L", 30.0, 0.0),
                ("R", -30.0, 0.0),
                ("C", 0.0, 0.0),
                ("LS", 110.0, 0.0),
                ("RS", -110.0, 0.0),
            ];
            let mut speakers = Vec::with_capacity(specs.len());
            for (name, az, el) in specs {
                speakers.push(SpeakerPosition {
                    label: name.to_string(),
                    direction: SphericalDirection::from_degrees(az, el)?,
                });
            }
            Ok(speakers)
        }
        StandardSpeakerPreset::Atmos714 => {
            let specs = [
                ("L", 30.0, 0.0),
                ("R", -30.0, 0.0),
                ("C", 0.0, 0.0),
                ("LSS", 90.0, 0.0),
                ("RSS", -90.0, 0.0),
                ("LRS", 135.0, 0.0),
                ("RRS", -135.0, 0.0),
                ("LTF", 35.0, 35.0),
                ("RTF", -35.0, 35.0),
                ("LTR", 135.0, 35.0),
                ("RTR", -135.0, 35.0),
            ];
            let mut speakers = Vec::with_capacity(specs.len());
            for (name, az, el) in specs {
                speakers.push(SpeakerPosition {
                    label: name.to_string(),
                    direction: SphericalDirection::from_degrees(az, el)?,
                });
            }
            Ok(speakers)
        }
        StandardSpeakerPreset::IcosahedronTDesign => {
            let phi = (1.0 + 5.0_f64.sqrt()) * 0.5;
            let raw_vertices = [
                [0.0, 1.0, phi],
                [0.0, -1.0, phi],
                [0.0, 1.0, -phi],
                [0.0, -1.0, -phi],
                [1.0, phi, 0.0],
                [-1.0, phi, 0.0],
                [1.0, -phi, 0.0],
                [-1.0, -phi, 0.0],
                [phi, 0.0, 1.0],
                [-phi, 0.0, 1.0],
                [phi, 0.0, -1.0],
                [-phi, 0.0, -1.0],
            ];
            let mut speakers = Vec::with_capacity(raw_vertices.len());
            for (idx, vertex) in raw_vertices.iter().enumerate() {
                speakers.push(SpeakerPosition {
                    label: format!("ICO_{}", idx + 1),
                    direction: SphericalDirection::from_cartesian(*vertex)?,
                });
            }
            Ok(speakers)
        }
    }
}

fn validate_speaker_layout(speakers: &[SpeakerPosition]) -> Result<(), HoaSpecError> {
    if speakers.is_empty() {
        return Err(HoaSpecError::EmptySpeakerLayout);
    }
    let vecs: Vec<[f64; 3]> = speakers
        .iter()
        .map(|s| s.direction.to_cartesian())
        .collect();
    for i in 0..vecs.len() {
        for j in (i + 1)..vecs.len() {
            let dot = vecs[i][0] * vecs[j][0] + vecs[i][1] * vecs[j][1] + vecs[i][2] * vecs[j][2];
            if dot > 0.9999 {
                return Err(HoaSpecError::DuplicateSpeakerPosition {
                    first_index: i,
                    second_index: j,
                });
            }
        }
    }
    Ok(())
}

fn invert_square_matrix(dim: usize, matrix: &[f64]) -> Result<Vec<f64>, HoaSpecError> {
    let mut aug = vec![0.0; dim * dim * 2];
    for r in 0..dim {
        for c in 0..dim {
            aug[r * (2 * dim) + c] = matrix[r * dim + c];
        }
        aug[r * (2 * dim) + dim + r] = 1.0;
    }

    for col in 0..dim {
        let mut pivot_row = col;
        let mut pivot_abs = aug[col * (2 * dim) + col].abs();
        for r in (col + 1)..dim {
            let cand = aug[r * (2 * dim) + col].abs();
            if cand > pivot_abs {
                pivot_abs = cand;
                pivot_row = r;
            }
        }
        if pivot_abs <= SINGULAR_PIVOT_EPSILON {
            return Err(HoaSpecError::SingularLinearSystem);
        }
        if pivot_row != col {
            for k in 0..(2 * dim) {
                aug.swap(col * (2 * dim) + k, pivot_row * (2 * dim) + k);
            }
        }
        let pivot_val = aug[col * (2 * dim) + col];
        for k in 0..(2 * dim) {
            aug[col * (2 * dim) + k] /= pivot_val;
        }
        for r in 0..dim {
            if r == col {
                continue;
            }
            let factor = aug[r * (2 * dim) + col];
            if factor.abs() > 0.0 {
                for k in 0..(2 * dim) {
                    aug[r * (2 * dim) + k] -= factor * aug[col * (2 * dim) + k];
                }
            }
        }
    }

    let mut inv = vec![0.0; dim * dim];
    for r in 0..dim {
        for c in 0..dim {
            inv[r * dim + c] = aug[r * (2 * dim) + dim + c];
        }
    }
    Ok(inv)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecoderAlgorithm {
    PseudoinverseMaxRe,
    AllRadMaxRe,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoaDecoderMatrix {
    pub order: HoaOrder,
    pub algorithm: DecoderAlgorithm,
    pub speakers: Vec<SpeakerPosition>,
    pub rows: Vec<Vec<f64>>,
}

fn fibonacci_sphere_directions(count: usize) -> Result<Vec<SphericalDirection>, HoaSpecError> {
    let golden_angle = PI * (3.0 - 5.0_f64.sqrt());
    let mut dirs = Vec::with_capacity(count);
    for i in 0..count {
        let z = 1.0 - 2.0 * (i as f64 + 0.5) / (count as f64);
        let radius = (1.0 - z * z).max(0.0).sqrt();
        let theta = golden_angle * (i as f64);
        let x = radius * theta.cos();
        let y = radius * theta.sin();
        dirs.push(SphericalDirection::from_cartesian([x, y, z])?);
    }
    Ok(dirs)
}

fn nearest_speaker_panning_gains(
    target: [f64; 3],
    speaker_vecs: &[[f64; 3]],
    is_horizontal_only: bool,
) -> Vec<f64> {
    let n = speaker_vecs.len();
    let mut gains = vec![0.0; n];
    if n == 1 {
        gains[0] = 1.0;
        return gains;
    }
    let proj_target = if is_horizontal_only {
        let xy = (target[0] * target[0] + target[1] * target[1]).sqrt();
        if xy > SINGULAR_PIVOT_EPSILON {
            [target[0] / xy, target[1] / xy, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        }
    } else {
        target
    };

    let mut ranked: Vec<(usize, f64)> = speaker_vecs
        .iter()
        .enumerate()
        .map(|(idx, v)| {
            let dot = v[0] * proj_target[0] + v[1] * proj_target[1] + v[2] * proj_target[2];
            (idx, dot)
        })
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));

    let k = if is_horizontal_only {
        n.min(2)
    } else {
        n.min(3)
    };
    let mut raw_energy = 0.0;
    for &(idx, dot) in ranked.iter().take(k) {
        let weight = ((dot + 1.0) * 0.5).powi(4);
        gains[idx] = weight;
        raw_energy += weight * weight;
    }
    let inv_norm = if raw_energy > SINGULAR_PIVOT_EPSILON {
        1.0 / raw_energy.sqrt()
    } else {
        1.0
    };
    for g in &mut gains {
        *g *= inv_norm;
    }
    gains
}

impl HoaDecoderMatrix {
    pub fn build(
        order: HoaOrder,
        speakers: Vec<SpeakerPosition>,
        algorithm: DecoderAlgorithm,
        regularization_lambda: Option<f64>,
    ) -> Result<Self, HoaSpecError> {
        validate_speaker_layout(&speakers)?;
        let lambda = match regularization_lambda {
            Some(v) => v,
            None => DEFAULT_REGULARIZATION_LAMBDA,
        };
        if !lambda.is_finite() || lambda < 0.0 {
            return Err(HoaSpecError::InvalidRegularization { lambda });
        }

        let n_spk = speakers.len();
        let n_ch = order.channel_count();
        let a_l = max_re_modal_weights(order);
        let mut ch_max_re = vec![1.0; n_ch];
        for (acn, slot) in ch_max_re.iter_mut().enumerate() {
            let idx = degree_order_from_acn(acn, order)?;
            *slot = a_l[idx.degree];
        }

        let mut rows = vec![vec![0.0; n_ch]; n_spk];

        match algorithm {
            DecoderAlgorithm::PseudoinverseMaxRe => {
                let mut y_mat = vec![0.0; n_spk * n_ch];
                for (s_idx, spk) in speakers.iter().enumerate() {
                    let sh = evaluate_spherical_harmonics(
                        order,
                        spk.direction,
                        NormalizationConvention::N3d,
                    )?;
                    for c in 0..n_ch {
                        y_mat[s_idx * n_ch + c] = sh[c];
                    }
                }

                if n_spk >= n_ch {
                    let mut yty = vec![0.0; n_ch * n_ch];
                    for i in 0..n_ch {
                        for j in 0..n_ch {
                            let mut sum = 0.0;
                            for s in 0..n_spk {
                                sum += y_mat[s * n_ch + i] * y_mat[s * n_ch + j];
                            }
                            if i == j {
                                sum += lambda;
                            }
                            yty[i * n_ch + j] = sum;
                        }
                    }
                    let inv = invert_square_matrix(n_ch, &yty)?;
                    for s in 0..n_spk {
                        for c in 0..n_ch {
                            let mut val = 0.0;
                            for k in 0..n_ch {
                                val += y_mat[s * n_ch + k] * inv[k * n_ch + c];
                            }
                            let idx = degree_order_from_acn(c, order)?;
                            rows[s][c] = val * ch_max_re[c] * sn3d_to_n3d_scale(idx.degree);
                        }
                    }
                } else {
                    let mut yyt = vec![0.0; n_spk * n_spk];
                    for i in 0..n_spk {
                        for j in 0..n_spk {
                            let mut sum = 0.0;
                            for c in 0..n_ch {
                                sum += y_mat[i * n_ch + c] * y_mat[j * n_ch + c];
                            }
                            if i == j {
                                sum += lambda;
                            }
                            yyt[i * n_spk + j] = sum;
                        }
                    }
                    let inv = invert_square_matrix(n_spk, &yyt)?;
                    for s in 0..n_spk {
                        for c in 0..n_ch {
                            let mut val = 0.0;
                            for k in 0..n_spk {
                                val += inv[s * n_spk + k] * y_mat[k * n_ch + c];
                            }
                            let idx = degree_order_from_acn(c, order)?;
                            rows[s][c] = val * ch_max_re[c] * sn3d_to_n3d_scale(idx.degree);
                        }
                    }
                }
            }
            DecoderAlgorithm::AllRadMaxRe => {
                let is_horizontal_only = speakers
                    .iter()
                    .all(|s| s.direction.elevation_rad.abs() < 1.0e-3);
                let spk_vecs: Vec<[f64; 3]> = speakers
                    .iter()
                    .map(|s| s.direction.to_cartesian())
                    .collect();
                let virtual_dirs = if is_horizontal_only {
                    let count = 72usize;
                    let mut ring = Vec::with_capacity(count);
                    for i in 0..count {
                        let az = -PI + 2.0 * PI * (i as f64) / (count as f64);
                        ring.push(SphericalDirection::from_radians(az, 0.0)?);
                    }
                    ring
                } else {
                    fibonacci_sphere_directions(180)?
                };
                let inv_j = 1.0 / (virtual_dirs.len() as f64);
                for dir in &virtual_dirs {
                    let gains = nearest_speaker_panning_gains(
                        dir.to_cartesian(),
                        &spk_vecs,
                        is_horizontal_only,
                    );
                    let sh_n3d =
                        evaluate_spherical_harmonics(order, *dir, NormalizationConvention::N3d)?;
                    for s in 0..n_spk {
                        if gains[s] == 0.0 {
                            continue;
                        }
                        for c in 0..n_ch {
                            let idx = degree_order_from_acn(c, order)?;
                            rows[s][c] += inv_j
                                * gains[s]
                                * sh_n3d[c]
                                * ch_max_re[c]
                                * sn3d_to_n3d_scale(idx.degree);
                        }
                    }
                }
            }
        }

        let mut decoder = Self {
            order,
            algorithm,
            speakers,
            rows,
        };
        decoder.normalize_energy()?;
        Ok(decoder)
    }

    fn normalize_energy(&mut self) -> Result<(), HoaSpecError> {
        let is_horizontal_only = self
            .speakers
            .iter()
            .all(|s| s.direction.elevation_rad.abs() < 1.0e-3);
        let probe_dirs = if is_horizontal_only {
            let mut ring = Vec::with_capacity(36);
            for i in 0..36 {
                let az = -PI + 2.0 * PI * (i as f64) / 36.0;
                ring.push(SphericalDirection::from_radians(az, 0.0)?);
            }
            ring
        } else {
            fibonacci_sphere_directions(64)?
        };
        let mut mean_energy = 0.0;
        for dir in &probe_dirs {
            let encoded =
                evaluate_spherical_harmonics(self.order, *dir, NormalizationConvention::Sn3d)?;
            let decoded = self.decode_frame(&encoded)?;
            let energy: f64 = decoded.iter().map(|g| g * g).sum();
            mean_energy += energy;
        }
        mean_energy /= probe_dirs.len() as f64;
        if mean_energy > SINGULAR_PIVOT_EPSILON {
            let scale = 1.0 / mean_energy.sqrt();
            for row in &mut self.rows {
                for v in row {
                    *v *= scale;
                }
            }
        }
        Ok(())
    }

    pub fn decode_frame(&self, sn3d_frame: &[f64]) -> Result<Vec<f64>, HoaSpecError> {
        let required = self.order.channel_count();
        if sn3d_frame.len() != required {
            return Err(HoaSpecError::FrameLengthMismatch {
                required,
                actual: sn3d_frame.len(),
            });
        }
        let mut out = Vec::with_capacity(self.rows.len());
        for row in &self.rows {
            let mut acc = 0.0;
            for (d, b) in row.iter().zip(sn3d_frame.iter()) {
                acc += d * b;
            }
            out.push(acc);
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecoderAuditReport {
    pub sample_count: usize,
    pub mean_energy: f64,
    pub min_energy: f64,
    pub max_energy: f64,
    pub energy_spread_db: f64,
    pub mean_re_length: f64,
    pub min_re_length: f64,
    pub max_re_length: f64,
    pub mean_direction_error_deg: f64,
    pub max_direction_error_deg: f64,
    pub energy_conservation_passed: bool,
}

pub fn audit_decoder(
    decoder: &HoaDecoderMatrix,
    probe_directions: &[SphericalDirection],
    max_energy_spread_db: f64,
) -> Result<DecoderAuditReport, HoaSpecError> {
    if probe_directions.is_empty() {
        return Err(HoaSpecError::EmptyBeamArray);
    }
    if !max_energy_spread_db.is_finite() || max_energy_spread_db <= 0.0 {
        return Err(HoaSpecError::NonFiniteParameter {
            field: "能量波动容差阈值".to_string(),
        });
    }
    let spk_vecs: Vec<[f64; 3]> = decoder
        .speakers
        .iter()
        .map(|s| s.direction.to_cartesian())
        .collect();

    let mut sum_energy = 0.0;
    let mut min_energy = f64::INFINITY;
    let mut max_energy = 0.0_f64;
    let mut sum_re = 0.0;
    let mut min_re = f64::INFINITY;
    let mut max_re = 0.0_f64;
    let mut sum_dir_err = 0.0;
    let mut max_dir_err = 0.0_f64;

    for dir in probe_directions {
        let encoded =
            evaluate_spherical_harmonics(decoder.order, *dir, NormalizationConvention::Sn3d)?;
        let gains = decoder.decode_frame(&encoded)?;
        let energy: f64 = gains.iter().map(|g| g * g).sum();
        sum_energy += energy;
        min_energy = min_energy.min(energy);
        max_energy = max_energy.max(energy);

        let mut re_vec = [0.0; 3];
        if energy > SINGULAR_PIVOT_EPSILON {
            for (g, sv) in gains.iter().zip(spk_vecs.iter()) {
                let e_i = g * g;
                re_vec[0] += e_i * sv[0];
                re_vec[1] += e_i * sv[1];
                re_vec[2] += e_i * sv[2];
            }
            re_vec[0] /= energy;
            re_vec[1] /= energy;
            re_vec[2] /= energy;
        }
        let re_len = (re_vec[0] * re_vec[0] + re_vec[1] * re_vec[1] + re_vec[2] * re_vec[2]).sqrt();
        sum_re += re_len;
        min_re = min_re.min(re_len);
        max_re = max_re.max(re_len);

        let target_vec = dir.to_cartesian();
        let dir_err_deg = if re_len > SINGULAR_PIVOT_EPSILON {
            let cos_err = ((re_vec[0] * target_vec[0]
                + re_vec[1] * target_vec[1]
                + re_vec[2] * target_vec[2])
                / re_len)
                .clamp(-1.0, 1.0);
            cos_err.acos().to_degrees()
        } else {
            180.0
        };
        sum_dir_err += dir_err_deg;
        max_dir_err = max_dir_err.max(dir_err_deg);
    }

    let count_f = probe_directions.len() as f64;
    let energy_spread_db = if min_energy > SINGULAR_PIVOT_EPSILON {
        10.0 * (max_energy / min_energy).log10()
    } else {
        120.0
    };
    let mean_energy = sum_energy / count_f;
    let energy_conservation_passed =
        energy_spread_db <= max_energy_spread_db && (mean_energy - 1.0).abs() <= 0.35;

    Ok(DecoderAuditReport {
        sample_count: probe_directions.len(),
        mean_energy,
        min_energy,
        max_energy,
        energy_spread_db,
        mean_re_length: sum_re / count_f,
        min_re_length: min_re,
        max_re_length: max_re,
        mean_direction_error_deg: sum_dir_err / count_f,
        max_direction_error_deg: max_dir_err,
        energy_conservation_passed,
    })
}

#[cfg(test)]
mod tests;
