use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};
use std::fmt;

const MAX_SUPPORTED_ORDER: u8 = 3;
const MAX_ACN_INDEX: usize = 15;
const ORTHOGONALITY_TOLERANCE: f64 = 1e-6;
const DETERMINANT_TOLERANCE: f64 = 1e-6;
const VECTOR_NORM_EPSILON: f64 = 1e-12;
const ENERGY_FLOOR: f64 = 1e-15;

const FUMA_ORDER_BY_ACN: [usize; 16] = [0, 2, 3, 1, 8, 6, 4, 5, 7, 15, 13, 11, 9, 10, 12, 14];
const ACN_ORDER_BY_FUMA: [usize; 16] = [0, 3, 1, 2, 6, 7, 5, 8, 4, 12, 13, 11, 14, 10, 15, 9];
const FUMA_SYMBOLS_BY_ACN: [&str; 16] = [
    "W", "Y", "Z", "X", "V", "T", "R", "S", "U", "Q", "O", "M", "K", "L", "N", "P",
];
const ACN_LABELS_ZH: [&str; 16] = [
    "零阶全向分量（W）",
    "一阶左右分量（Y）",
    "一阶上下分量（Z）",
    "一阶前后分量（X）",
    "二阶水平斜向偶极分量（V）",
    "二阶侧垂偶极分量（T）",
    "二阶垂直环向分量（R）",
    "二阶前垂偶极分量（S）",
    "二阶水平轴向偶极分量（U）",
    "三阶水平正弦三瓣分量（Q）",
    "三阶垂向斜双瓣分量（O）",
    "三阶左右高阶分量（M）",
    "三阶垂直对称分量（K）",
    "三阶前后高阶分量（L）",
    "三阶垂向轴双瓣分量（N）",
    "三阶水平余弦三瓣分量（P）",
];

#[derive(Debug, Clone, PartialEq)]
pub enum AmbisonicsSpecError {
    UnsupportedOrder {
        order: u8,
    },
    InvalidAcnIndex {
        acn: usize,
        max_acn: usize,
    },
    InvalidOrderDegree {
        order: u8,
        degree: i8,
    },
    InvalidFumaIndex {
        fuma_index: usize,
        max_index: usize,
    },
    ChannelCountMismatch {
        expected: usize,
        actual: usize,
    },
    NonFiniteScalar {
        field: &'static str,
    },
    ZeroDirectionVector,
    InvalidElevationDegrees {
        elevation_deg: f64,
    },
    NonOrthogonalRotationMatrix {
        max_error: f64,
    },
    ImproperRotationDeterminant {
        determinant: f64,
    },
    OrderMismatch {
        expected: HoaOrder,
        actual: HoaOrder,
    },
    InsufficientSpeakers {
        minimum: usize,
        actual: usize,
    },
    DuplicateSpeakerId {
        speaker_id: u32,
    },
    InvalidAuditThreshold {
        field: &'static str,
    },
    EmptyAuditGrid,
}

impl fmt::Display for AmbisonicsSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedOrder { order } => {
                write!(f, "不支持的高阶立体声场阶数：{}（仅支持 1 至 3 阶）", order)
            }
            Self::InvalidAcnIndex { acn, max_acn } => {
                write!(f, "ACN 声道索引 {} 越界，允许范围为 0..={}", acn, max_acn)
            }
            Self::InvalidOrderDegree { order, degree } => {
                write!(
                    f,
                    "球谐阶数 {} 对应的次数 {} 非法（要求阶数在 0..={} 且 |m| <= l）",
                    order, degree, MAX_SUPPORTED_ORDER
                )
            }
            Self::InvalidFumaIndex {
                fuma_index,
                max_index,
            } => {
                write!(
                    f,
                    "FuMa 声道索引 {} 越界，允许范围为 0..={}",
                    fuma_index, max_index
                )
            }
            Self::ChannelCountMismatch { expected, actual } => {
                write!(
                    f,
                    "声道数不匹配：期望 {} 路声道，实际收到 {} 路",
                    expected, actual
                )
            }
            Self::NonFiniteScalar { field } => {
                write!(f, "参数 {} 包含非有限数值（NaN 或无穷大）", field)
            }
            Self::ZeroDirectionVector => {
                write!(f, "方向向量模长接近零，无法归一化为单位球面方向")
            }
            Self::InvalidElevationDegrees { elevation_deg } => {
                write!(f, "仰角 {:.4} 度超出合法范围 [-90.0, 90.0]", elevation_deg)
            }
            Self::NonOrthogonalRotationMatrix { max_error } => {
                write!(
                    f,
                    "三维旋转矩阵不满足正交约束，最大误差 {:.3e} 超出容差 {:.3e}",
                    max_error, ORTHOGONALITY_TOLERANCE
                )
            }
            Self::ImproperRotationDeterminant { determinant } => {
                write!(
                    f,
                    "三维旋转矩阵行列式为 {:.6}，不符合右手坐标系正旋转要求（期望 +1.0）",
                    determinant
                )
            }
            Self::OrderMismatch { expected, actual } => {
                write!(
                    f,
                    "声场阶数不一致：期望 {}，实际为 {}",
                    expected.label_zh(),
                    actual.label_zh()
                )
            }
            Self::InsufficientSpeakers { minimum, actual } => {
                write!(
                    f,
                    "扬声器数量不足：当前阶数至少需要 {} 只扬声器，实际仅提供 {} 只",
                    minimum, actual
                )
            }
            Self::DuplicateSpeakerId { speaker_id } => {
                write!(f, "扬声器编号 {} 重复，阵列节点编号必须唯一", speaker_id)
            }
            Self::InvalidAuditThreshold { field } => {
                write!(f, "球面能量审计阈值参数 {} 数值非法", field)
            }
            Self::EmptyAuditGrid => {
                write!(f, "球面能量审计采样网格不能为空")
            }
        }
    }
}

impl Error for AmbisonicsSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HoaOrder {
    First,
    Second,
    Third,
}

impl HoaOrder {
    pub fn from_order(order: u8) -> Result<Self, AmbisonicsSpecError> {
        match order {
            1 => Ok(Self::First),
            2 => Ok(Self::Second),
            3 => Ok(Self::Third),
            _ => Err(AmbisonicsSpecError::UnsupportedOrder { order }),
        }
    }

    pub fn order_number(self) -> u8 {
        match self {
            Self::First => 1,
            Self::Second => 2,
            Self::Third => 3,
        }
    }

    pub fn channel_count(self) -> usize {
        let n = usize::from(self.order_number()) + 1;
        n * n
    }

    pub fn max_acn(self) -> usize {
        self.channel_count() - 1
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::First => "一阶高阶立体声场（4声道）",
            Self::Second => "二阶高阶立体声场（9声道）",
            Self::Third => "三阶高阶立体声场（16声道）",
        }
    }

    pub fn order_channel_range(order: u8) -> Result<(usize, usize), AmbisonicsSpecError> {
        if order > MAX_SUPPORTED_ORDER {
            return Err(AmbisonicsSpecError::UnsupportedOrder { order });
        }
        let l = usize::from(order);
        let start = l * l;
        let end = (l + 1) * (l + 1) - 1;
        Ok((start, end))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NormalizationScheme {
    Sn3d,
    N3d,
    FuMa,
}

impl NormalizationScheme {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sn3d => "SN3D 施密特半归一化",
            Self::N3d => "N3D 三维正交归一化",
            Self::FuMa => "FuMa 峰值归一化",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelOrdering {
    Acn,
    FuMa,
}

impl ChannelOrdering {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Acn => "ACN 顺序声道编号",
            Self::FuMa => "FuMa 传统声道顺序",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoaFormat {
    pub order: HoaOrder,
    pub ordering: ChannelOrdering,
    pub normalization: NormalizationScheme,
}

impl HoaFormat {
    pub fn ambix(order: HoaOrder) -> Self {
        Self {
            order,
            ordering: ChannelOrdering::Acn,
            normalization: NormalizationScheme::Sn3d,
        }
    }

    pub fn acn_n3d(order: HoaOrder) -> Self {
        Self {
            order,
            ordering: ChannelOrdering::Acn,
            normalization: NormalizationScheme::N3d,
        }
    }

    pub fn fuma(order: HoaOrder) -> Self {
        Self {
            order,
            ordering: ChannelOrdering::FuMa,
            normalization: NormalizationScheme::FuMa,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcnChannelDescriptor {
    pub acn: usize,
    pub order: u8,
    pub degree: i8,
    pub fuma_index: usize,
    pub fuma_symbol: &'static str,
    pub label_zh: &'static str,
}

pub fn acn_from_order_degree(order: u8, degree: i8) -> Result<usize, AmbisonicsSpecError> {
    if order > MAX_SUPPORTED_ORDER {
        return Err(AmbisonicsSpecError::InvalidOrderDegree { order, degree });
    }
    let order_i8 = i8::try_from(order)
        .map_err(|_| AmbisonicsSpecError::InvalidOrderDegree { order, degree })?;
    if degree < -order_i8 || degree > order_i8 {
        return Err(AmbisonicsSpecError::InvalidOrderDegree { order, degree });
    }
    let l = isize::from(order);
    let m = isize::from(degree);
    let acn_isize = l * (l + 1) + m;
    usize::try_from(acn_isize)
        .map_err(|_| AmbisonicsSpecError::InvalidOrderDegree { order, degree })
}

pub fn order_degree_from_acn(acn: usize) -> Result<(u8, i8), AmbisonicsSpecError> {
    if acn > MAX_ACN_INDEX {
        return Err(AmbisonicsSpecError::InvalidAcnIndex {
            acn,
            max_acn: MAX_ACN_INDEX,
        });
    }
    let mut order: u8 = 0;
    while order <= MAX_SUPPORTED_ORDER {
        let l = usize::from(order);
        let next_start = (l + 1) * (l + 1);
        if acn < next_start {
            let center = l * (l + 1);
            let degree_isize = acn as isize - center as isize;
            let degree =
                i8::try_from(degree_isize).map_err(|_| AmbisonicsSpecError::InvalidAcnIndex {
                    acn,
                    max_acn: MAX_ACN_INDEX,
                })?;
            return Ok((order, degree));
        }
        order += 1;
    }
    Err(AmbisonicsSpecError::InvalidAcnIndex {
        acn,
        max_acn: MAX_ACN_INDEX,
    })
}

pub fn fuma_index_from_acn(acn: usize) -> Result<usize, AmbisonicsSpecError> {
    FUMA_ORDER_BY_ACN
        .get(acn)
        .copied()
        .ok_or(AmbisonicsSpecError::InvalidAcnIndex {
            acn,
            max_acn: MAX_ACN_INDEX,
        })
}

pub fn acn_from_fuma_index(fuma_index: usize) -> Result<usize, AmbisonicsSpecError> {
    ACN_ORDER_BY_FUMA
        .get(fuma_index)
        .copied()
        .ok_or(AmbisonicsSpecError::InvalidFumaIndex {
            fuma_index,
            max_index: MAX_ACN_INDEX,
        })
}

pub fn describe_acn_channel(acn: usize) -> Result<AcnChannelDescriptor, AmbisonicsSpecError> {
    let (order, degree) = order_degree_from_acn(acn)?;
    let fuma_index = fuma_index_from_acn(acn)?;
    let fuma_symbol =
        FUMA_SYMBOLS_BY_ACN
            .get(acn)
            .copied()
            .ok_or(AmbisonicsSpecError::InvalidAcnIndex {
                acn,
                max_acn: MAX_ACN_INDEX,
            })?;
    let label_zh = ACN_LABELS_ZH
        .get(acn)
        .copied()
        .ok_or(AmbisonicsSpecError::InvalidAcnIndex {
            acn,
            max_acn: MAX_ACN_INDEX,
        })?;
    Ok(AcnChannelDescriptor {
        acn,
        order,
        degree,
        fuma_index,
        fuma_symbol,
        label_zh,
    })
}

pub fn build_acn_catalog(order: HoaOrder) -> BTreeMap<usize, AcnChannelDescriptor> {
    let mut catalog = BTreeMap::new();
    for acn in 0..order.channel_count() {
        if let Ok(desc) = describe_acn_channel(acn) {
            catalog.insert(acn, desc);
        }
    }
    catalog
}

pub fn build_acn_to_fuma_map(order: HoaOrder) -> BTreeMap<usize, usize> {
    let mut mapping = BTreeMap::new();
    for acn in 0..order.channel_count() {
        if let Ok(fuma_idx) = fuma_index_from_acn(acn) {
            mapping.insert(acn, fuma_idx);
        }
    }
    mapping
}

pub fn build_fuma_to_acn_map(order: HoaOrder) -> BTreeMap<usize, usize> {
    let mut mapping = BTreeMap::new();
    for fuma_idx in 0..order.channel_count() {
        if let Ok(acn) = acn_from_fuma_index(fuma_idx) {
            mapping.insert(fuma_idx, acn);
        }
    }
    mapping
}

pub fn sn3d_to_n3d_factor(acn: usize) -> Result<f64, AmbisonicsSpecError> {
    let (order, _) = order_degree_from_acn(acn)?;
    Ok((2.0 * f64::from(order) + 1.0).sqrt())
}

pub fn fuma_to_sn3d_factor_by_acn(acn: usize) -> Result<f64, AmbisonicsSpecError> {
    let (order, degree) = order_degree_from_acn(acn)?;
    let abs_m = degree.unsigned_abs();
    let factor = match (order, abs_m) {
        (0, 0) => SQRT_2,
        (1, 0 | 1) => 1.0,
        (2, 0) => 1.0,
        (2, 1 | 2) => 3.0_f64.sqrt() * 0.5,
        (3, 0) => 1.0,
        (3, 1) => (32.0_f64 / 45.0_f64).sqrt(),
        (3, 2) => 5.0_f64.sqrt() / 3.0_f64,
        (3, 3) => (5.0_f64 / 8.0_f64).sqrt(),
        _ => {
            return Err(AmbisonicsSpecError::InvalidAcnIndex {
                acn,
                max_acn: MAX_ACN_INDEX,
            });
        }
    };
    Ok(factor)
}

pub fn normalization_factor(
    acn: usize,
    from: NormalizationScheme,
    to: NormalizationScheme,
) -> Result<f64, AmbisonicsSpecError> {
    if from == to {
        let _ = order_degree_from_acn(acn)?;
        return Ok(1.0);
    }
    let to_sn3d = match from {
        NormalizationScheme::Sn3d => 1.0,
        NormalizationScheme::N3d => 1.0 / sn3d_to_n3d_factor(acn)?,
        NormalizationScheme::FuMa => fuma_to_sn3d_factor_by_acn(acn)?,
    };
    let from_sn3d = match to {
        NormalizationScheme::Sn3d => 1.0,
        NormalizationScheme::N3d => sn3d_to_n3d_factor(acn)?,
        NormalizationScheme::FuMa => 1.0 / fuma_to_sn3d_factor_by_acn(acn)?,
    };
    Ok(to_sn3d * from_sn3d)
}

pub fn convert_hoa_frame(
    input: &[f64],
    source_format: HoaFormat,
    target_format: HoaFormat,
) -> Result<Vec<f64>, AmbisonicsSpecError> {
    if source_format.order != target_format.order {
        return Err(AmbisonicsSpecError::OrderMismatch {
            expected: source_format.order,
            actual: target_format.order,
        });
    }
    let channel_count = source_format.order.channel_count();
    if input.len() != channel_count {
        return Err(AmbisonicsSpecError::ChannelCountMismatch {
            expected: channel_count,
            actual: input.len(),
        });
    }
    for &sample in input {
        if !sample.is_finite() {
            return Err(AmbisonicsSpecError::NonFiniteScalar {
                field: "声场帧样本",
            });
        }
    }
    let mut acn_values = vec![0.0_f64; channel_count];
    match source_format.ordering {
        ChannelOrdering::Acn => {
            acn_values.copy_from_slice(input);
        }
        ChannelOrdering::FuMa => {
            for (fuma_idx, &val) in input.iter().enumerate() {
                let acn = acn_from_fuma_index(fuma_idx)?;
                if let Some(slot) = acn_values.get_mut(acn) {
                    *slot = val;
                }
            }
        }
    }
    for (acn, val) in acn_values.iter_mut().enumerate() {
        let scale = normalization_factor(
            acn,
            source_format.normalization,
            target_format.normalization,
        )?;
        *val *= scale;
    }
    match target_format.ordering {
        ChannelOrdering::Acn => Ok(acn_values),
        ChannelOrdering::FuMa => {
            let mut fuma_values = vec![0.0_f64; channel_count];
            for (acn, &val) in acn_values.iter().enumerate() {
                let fuma_idx = fuma_index_from_acn(acn)?;
                if let Some(slot) = fuma_values.get_mut(fuma_idx) {
                    *slot = val;
                }
            }
            Ok(fuma_values)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalDirection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SphericalDirection {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, AmbisonicsSpecError> {
        if !azimuth_deg.is_finite() {
            return Err(AmbisonicsSpecError::NonFiniteScalar { field: "方位角" });
        }
        if !elevation_deg.is_finite() {
            return Err(AmbisonicsSpecError::NonFiniteScalar { field: "仰角" });
        }
        if !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(AmbisonicsSpecError::InvalidElevationDegrees { elevation_deg });
        }
        Ok(Self {
            azimuth_deg: wrap_angle_deg_180(azimuth_deg),
            elevation_deg,
        })
    }

    pub fn to_unit_vec3(self) -> UnitVec3 {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        UnitVec3 {
            x: cos_el * az.cos(),
            y: cos_el * az.sin(),
            z: el.sin(),
        }
    }

    pub fn from_unit_vec3(vec: UnitVec3) -> Self {
        let z_clamped = vec.z.clamp(-1.0, 1.0);
        let elevation_deg = z_clamped.asin().to_degrees();
        let azimuth_deg = vec.y.atan2(vec.x).to_degrees();
        Self {
            azimuth_deg: wrap_angle_deg_180(azimuth_deg),
            elevation_deg,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitVec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl UnitVec3 {
    pub fn from_xyz(x: f64, y: f64, z: f64) -> Result<Self, AmbisonicsSpecError> {
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err(AmbisonicsSpecError::NonFiniteScalar {
                field: "三维方向向量",
            });
        }
        let norm = (x * x + y * y + z * z).sqrt();
        if norm <= VECTOR_NORM_EPSILON {
            return Err(AmbisonicsSpecError::ZeroDirectionVector);
        }
        Ok(Self {
            x: x / norm,
            y: y / norm,
            z: z / norm,
        })
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Self) -> [f64; 3] {
        [
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        ]
    }

    pub fn angular_distance_deg(self, other: Self) -> f64 {
        let c = self.cross(other);
        let sin_norm = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
        sin_norm.atan2(self.dot(other)).to_degrees()
    }

    pub fn apply_matrix_3x3(self, matrix: [[f64; 3]; 3]) -> Result<Self, AmbisonicsSpecError> {
        let nx = matrix[0][0] * self.x + matrix[0][1] * self.y + matrix[0][2] * self.z;
        let ny = matrix[1][0] * self.x + matrix[1][1] * self.y + matrix[1][2] * self.z;
        let nz = matrix[2][0] * self.x + matrix[2][1] * self.y + matrix[2][2] * self.z;
        Self::from_xyz(nx, ny, nz)
    }
}

pub fn encode_point_source_sn3d(direction: UnitVec3, order: HoaOrder) -> Vec<f64> {
    let x = direction.x;
    let y = direction.y;
    let z = direction.z;
    let x2 = x * x;
    let y2 = y * y;
    let z2 = z * z;
    let sqrt3 = 3.0_f64.sqrt();
    let sqrt15 = 15.0_f64.sqrt();
    let sqrt_3_8 = (3.0_f64 / 8.0_f64).sqrt();
    let sqrt_5_8 = (5.0_f64 / 8.0_f64).sqrt();

    let mut coeffs = Vec::with_capacity(order.channel_count());
    coeffs.push(1.0);
    coeffs.push(y);
    coeffs.push(z);
    coeffs.push(x);

    if order.order_number() >= 2 {
        coeffs.push(sqrt3 * x * y);
        coeffs.push(sqrt3 * y * z);
        coeffs.push(0.5 * (3.0 * z2 - 1.0));
        coeffs.push(sqrt3 * x * z);
        coeffs.push(0.5 * sqrt3 * (x2 - y2));
    }

    if order.order_number() >= 3 {
        coeffs.push(sqrt_5_8 * y * (3.0 * x2 - y2));
        coeffs.push(sqrt15 * x * y * z);
        coeffs.push(sqrt_3_8 * y * (5.0 * z2 - 1.0));
        coeffs.push(0.5 * z * (5.0 * z2 - 3.0));
        coeffs.push(sqrt_3_8 * x * (5.0 * z2 - 1.0));
        coeffs.push(0.5 * sqrt15 * z * (x2 - y2));
        coeffs.push(sqrt_5_8 * x * (x2 - 3.0 * y2));
    }

    coeffs
}

pub fn encode_point_source(
    direction: SphericalDirection,
    format: HoaFormat,
    gain: f64,
) -> Result<Vec<f64>, AmbisonicsSpecError> {
    if !gain.is_finite() {
        return Err(AmbisonicsSpecError::NonFiniteScalar {
            field: "声源增益"
        });
    }
    let validated_dir = SphericalDirection::new(direction.azimuth_deg, direction.elevation_deg)?;
    let mut sn3d = encode_point_source_sn3d(validated_dir.to_unit_vec3(), format.order);
    for sample in &mut sn3d {
        *sample *= gain;
    }
    convert_hoa_frame(&sn3d, HoaFormat::ambix(format.order), format)
}

pub fn mix_point_sources(
    sources: &[(SphericalDirection, f64)],
    format: HoaFormat,
) -> Result<Vec<f64>, AmbisonicsSpecError> {
    let mut sum = vec![0.0_f64; format.order.channel_count()];
    for &(dir, gain) in sources {
        let encoded = encode_point_source(dir, format, gain)?;
        for (acc, val) in sum.iter_mut().zip(encoded.iter()) {
            *acc += *val;
        }
    }
    Ok(sum)
}

pub fn compute_per_order_energy(
    sn3d_frame: &[f64],
    order: HoaOrder,
) -> Result<BTreeMap<u8, f64>, AmbisonicsSpecError> {
    let expected = order.channel_count();
    if sn3d_frame.len() != expected {
        return Err(AmbisonicsSpecError::ChannelCountMismatch {
            expected,
            actual: sn3d_frame.len(),
        });
    }
    for &sample in sn3d_frame {
        if !sample.is_finite() {
            return Err(AmbisonicsSpecError::NonFiniteScalar {
                field: "声场能量输入样本",
            });
        }
    }
    let mut energy_map = BTreeMap::new();
    for l in 0..=order.order_number() {
        let (start, end) = HoaOrder::order_channel_range(l)?;
        let mut order_energy = 0.0_f64;
        for acn in start..=end {
            if let Some(&val) = sn3d_frame.get(acn) {
                order_energy += val * val;
            }
        }
        energy_map.insert(l, order_energy);
    }
    Ok(energy_map)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EulerRotationOrder {
    ZyxYawPitchRoll,
    XyzRollPitchYaw,
    ZxyYawRollPitch,
}

impl EulerRotationOrder {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ZyxYawPitchRoll => "ZYX 偏航-俯仰-横滚顺序",
            Self::XyzRollPitchYaw => "XYZ 横滚-俯仰-偏航顺序",
            Self::ZxyYawRollPitch => "ZXY 偏航-横滚-俯仰顺序",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundfieldRotationAngles {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
    pub euler_order: EulerRotationOrder,
}

impl SoundfieldRotationAngles {
    pub fn new(yaw_deg: f64, pitch_deg: f64, roll_deg: f64) -> Result<Self, AmbisonicsSpecError> {
        if !yaw_deg.is_finite() {
            return Err(AmbisonicsSpecError::NonFiniteScalar { field: "偏航角" });
        }
        if !pitch_deg.is_finite() {
            return Err(AmbisonicsSpecError::NonFiniteScalar { field: "俯仰角" });
        }
        if !roll_deg.is_finite() {
            return Err(AmbisonicsSpecError::NonFiniteScalar { field: "横滚角" });
        }
        Ok(Self {
            yaw_deg,
            pitch_deg,
            roll_deg,
            euler_order: EulerRotationOrder::ZyxYawPitchRoll,
        })
    }

    pub fn with_euler_order(mut self, euler_order: EulerRotationOrder) -> Self {
        self.euler_order = euler_order;
        self
    }

    pub fn to_spatial_matrix_3x3(self) -> [[f64; 3]; 3] {
        let rz = rotation_z_3x3(self.yaw_deg.to_radians());
        let ry = rotation_y_3x3(self.pitch_deg.to_radians());
        let rx = rotation_x_3x3(self.roll_deg.to_radians());
        match self.euler_order {
            EulerRotationOrder::ZyxYawPitchRoll => mul_3x3(mul_3x3(rz, ry), rx),
            EulerRotationOrder::XyzRollPitchYaw => mul_3x3(mul_3x3(rx, ry), rz),
            EulerRotationOrder::ZxyYawRollPitch => mul_3x3(mul_3x3(rz, rx), ry),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RotationOrthogonalityReport {
    pub order: HoaOrder,
    pub max_identity_error: f64,
    pub per_order_max_error: BTreeMap<u8, f64>,
    pub spatial_determinant: f64,
    pub is_orthogonal: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RotationEnergyAuditReport {
    pub order: HoaOrder,
    pub input_total_energy: f64,
    pub output_total_energy: f64,
    pub total_energy_delta: f64,
    pub max_per_order_energy_delta: f64,
    pub per_order_deltas: BTreeMap<u8, f64>,
    pub energy_conserved: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoaRotationMatrix {
    order: HoaOrder,
    spatial_matrix: [[f64; 3]; 3],
    blocks: BTreeMap<u8, Vec<Vec<f64>>>,
}

impl HoaRotationMatrix {
    pub fn from_angles(
        order: HoaOrder,
        angles: SoundfieldRotationAngles,
    ) -> Result<Self, AmbisonicsSpecError> {
        let validated =
            SoundfieldRotationAngles::new(angles.yaw_deg, angles.pitch_deg, angles.roll_deg)?
                .with_euler_order(angles.euler_order);
        Self::from_spatial_matrix(order, validated.to_spatial_matrix_3x3())
    }

    pub fn from_spatial_matrix(
        order: HoaOrder,
        matrix: [[f64; 3]; 3],
    ) -> Result<Self, AmbisonicsSpecError> {
        validate_spatial_rotation_matrix(matrix)?;
        let mut blocks: BTreeMap<u8, Vec<Vec<f64>>> = BTreeMap::new();
        blocks.insert(0, vec![vec![1.0]]);

        let r1 = build_order1_rotation_block(matrix);
        blocks.insert(1, r1.clone());

        if order.order_number() >= 2 {
            let r2 = build_ivanic_ruedenberg_block(2, &r1, &r1);
            if order.order_number() >= 3 {
                let r3 = build_ivanic_ruedenberg_block(3, &r1, &r2);
                blocks.insert(3, r3);
            }
            blocks.insert(2, r2);
        }

        Ok(Self {
            order,
            spatial_matrix: matrix,
            blocks,
        })
    }

    pub fn order(&self) -> HoaOrder {
        self.order
    }

    pub fn spatial_matrix(&self) -> [[f64; 3]; 3] {
        self.spatial_matrix
    }

    pub fn block(&self, order: u8) -> Option<&[Vec<f64>]> {
        self.blocks.get(&order).map(Vec::as_slice)
    }

    pub fn transpose(&self) -> Self {
        let mut transposed_blocks = BTreeMap::new();
        for (&l, block) in &self.blocks {
            let dim = block.len();
            let mut t = vec![vec![0.0_f64; dim]; dim];
            for (r, row) in block.iter().enumerate() {
                for (c, &val) in row.iter().enumerate() {
                    t[c][r] = val;
                }
            }
            transposed_blocks.insert(l, t);
        }
        Self {
            order: self.order,
            spatial_matrix: transpose_3x3(self.spatial_matrix),
            blocks: transposed_blocks,
        }
    }

    pub fn compose(&self, rhs: &Self) -> Result<Self, AmbisonicsSpecError> {
        if self.order != rhs.order {
            return Err(AmbisonicsSpecError::OrderMismatch {
                expected: self.order,
                actual: rhs.order,
            });
        }
        let combined_spatial = mul_3x3(self.spatial_matrix, rhs.spatial_matrix);
        let mut combined_blocks = BTreeMap::new();
        for l in 0..=self.order.order_number() {
            let lhs_block = self.blocks.get(&l);
            let rhs_block = rhs.blocks.get(&l);
            if let (Some(a), Some(b)) = (lhs_block, rhs_block) {
                combined_blocks.insert(l, mul_square_matrices(a, b));
            }
        }
        Ok(Self {
            order: self.order,
            spatial_matrix: combined_spatial,
            blocks: combined_blocks,
        })
    }

    pub fn apply_sn3d_or_n3d(&self, frame: &[f64]) -> Result<Vec<f64>, AmbisonicsSpecError> {
        let expected = self.order.channel_count();
        if frame.len() != expected {
            return Err(AmbisonicsSpecError::ChannelCountMismatch {
                expected,
                actual: frame.len(),
            });
        }
        for &val in frame {
            if !val.is_finite() {
                return Err(AmbisonicsSpecError::NonFiniteScalar {
                    field: "待旋转声场帧",
                });
            }
        }
        let mut out = vec![0.0_f64; expected];
        for l in 0..=self.order.order_number() {
            let (start, end) = HoaOrder::order_channel_range(l)?;
            if let Some(block) = self.blocks.get(&l) {
                let dim = end - start + 1;
                for r in 0..dim {
                    let mut acc = 0.0_f64;
                    for c in 0..dim {
                        acc += block[r][c] * frame[start + c];
                    }
                    out[start + r] = acc;
                }
            }
        }
        Ok(out)
    }

    pub fn to_dense_matrix(&self) -> Vec<Vec<f64>> {
        let dim = self.order.channel_count();
        let mut dense = vec![vec![0.0_f64; dim]; dim];
        for l in 0..=self.order.order_number() {
            if let (Ok((start, _)), Some(block)) =
                (HoaOrder::order_channel_range(l), self.blocks.get(&l))
            {
                for (r, row) in block.iter().enumerate() {
                    for (c, &val) in row.iter().enumerate() {
                        dense[start + r][start + c] = val;
                    }
                }
            }
        }
        dense
    }

    pub fn audit_orthogonality(&self) -> RotationOrthogonalityReport {
        let mut per_order_max_error = BTreeMap::new();
        let mut max_identity_error = 0.0_f64;
        for (&l, block) in &self.blocks {
            let dim = block.len();
            let mut order_err = 0.0_f64;
            for i in 0..dim {
                for j in 0..dim {
                    let mut dot = 0.0_f64;
                    for row in block {
                        dot += row[i] * row[j];
                    }
                    let target = if i == j { 1.0 } else { 0.0 };
                    let err = (dot - target).abs();
                    if err > order_err {
                        order_err = err;
                    }
                }
            }
            if order_err > max_identity_error {
                max_identity_error = order_err;
            }
            per_order_max_error.insert(l, order_err);
        }
        let spatial_determinant = determinant_3x3(self.spatial_matrix);
        let is_orthogonal = max_identity_error <= ORTHOGONALITY_TOLERANCE
            && (spatial_determinant - 1.0).abs() <= DETERMINANT_TOLERANCE;
        let summary_zh = if is_orthogonal {
            format!(
                "{}旋转矩阵通过正交性校验（最大误差 {:.3e}，空间行列式 {:.6}）",
                self.order.label_zh(),
                max_identity_error,
                spatial_determinant
            )
        } else {
            format!(
                "{}旋转矩阵未通过正交性校验（最大误差 {:.3e}，空间行列式 {:.6}）",
                self.order.label_zh(),
                max_identity_error,
                spatial_determinant
            )
        };
        RotationOrthogonalityReport {
            order: self.order,
            max_identity_error,
            per_order_max_error,
            spatial_determinant,
            is_orthogonal,
            summary_zh,
        }
    }

    pub fn audit_energy_conservation(
        &self,
        frame: &[f64],
    ) -> Result<RotationEnergyAuditReport, AmbisonicsSpecError> {
        let rotated = self.apply_sn3d_or_n3d(frame)?;
        let input_orders = compute_per_order_energy(frame, self.order)?;
        let output_orders = compute_per_order_energy(&rotated, self.order)?;

        let input_total_energy: f64 = input_orders.values().copied().sum();
        let output_total_energy: f64 = output_orders.values().copied().sum();
        let total_energy_delta = (output_total_energy - input_total_energy).abs();

        let mut per_order_deltas = BTreeMap::new();
        let mut max_per_order_energy_delta = 0.0_f64;
        for l in 0..=self.order.order_number() {
            let e_in = input_orders.get(&l).copied().unwrap_or(0.0);
            let e_out = output_orders.get(&l).copied().unwrap_or(0.0);
            let delta = (e_out - e_in).abs();
            if delta > max_per_order_energy_delta {
                max_per_order_energy_delta = delta;
            }
            per_order_deltas.insert(l, delta);
        }

        let tolerance = ORTHOGONALITY_TOLERANCE * input_total_energy.max(1.0);
        let energy_conserved =
            total_energy_delta <= tolerance && max_per_order_energy_delta <= tolerance;
        let summary_zh = if energy_conserved {
            format!(
                "{}旋转前后声场能量守恒（总能量偏差 {:.3e}，单阶最大偏差 {:.3e}）",
                self.order.label_zh(),
                total_energy_delta,
                max_per_order_energy_delta
            )
        } else {
            format!(
                "{}旋转前后声场能量存在偏差（总能量偏差 {:.3e}，单阶最大偏差 {:.3e}）",
                self.order.label_zh(),
                total_energy_delta,
                max_per_order_energy_delta
            )
        };

        Ok(RotationEnergyAuditReport {
            order: self.order,
            input_total_energy,
            output_total_energy,
            total_energy_delta,
            max_per_order_energy_delta,
            per_order_deltas,
            energy_conserved,
            summary_zh,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodingWeightMode {
    Basic,
    MaxRe,
    InPhase,
}

impl DecodingWeightMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Basic => "基础等权解码（Basic）",
            Self::MaxRe => "最大能量向量解码（Max-rE）",
            Self::InPhase => "同相无负旁瓣解码（In-Phase）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeightNormalization {
    RawOrderZeroUnit,
    EnergyPreserving,
}

impl WeightNormalization {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RawOrderZeroUnit => "零阶单位归一化",
            Self::EnergyPreserving => "总能量守恒归一化",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecodingWeightCurve {
    pub order: HoaOrder,
    pub mode: DecodingWeightMode,
    pub normalization: WeightNormalization,
    pub per_order_weights: BTreeMap<u8, f64>,
    pub per_acn_weights: Vec<f64>,
    pub theoretical_max_re_norm: f64,
    pub energy_gain_factor: f64,
}

impl DecodingWeightCurve {
    pub fn apply_to_sn3d(&self, frame: &[f64]) -> Result<Vec<f64>, AmbisonicsSpecError> {
        let expected = self.order.channel_count();
        if frame.len() != expected {
            return Err(AmbisonicsSpecError::ChannelCountMismatch {
                expected,
                actual: frame.len(),
            });
        }
        for &val in frame {
            if !val.is_finite() {
                return Err(AmbisonicsSpecError::NonFiniteScalar {
                    field: "待加权声场帧",
                });
            }
        }
        let mut out = Vec::with_capacity(expected);
        for (&sample, &weight) in frame.iter().zip(self.per_acn_weights.iter()) {
            out.push(sample * weight);
        }
        Ok(out)
    }

    pub fn angular_panning_kernel(&self, angle_rad: f64) -> f64 {
        let cos_gamma = angle_rad.cos();
        let mut sum = 0.0_f64;
        for (&l, &weight) in &self.per_order_weights {
            let deg_weight = 2.0 * f64::from(l) + 1.0;
            sum += deg_weight * weight * legendre_p(l, cos_gamma);
        }
        sum
    }
}

pub fn compute_decoding_weight_curve(
    order: HoaOrder,
    mode: DecodingWeightMode,
    normalization: WeightNormalization,
) -> DecodingWeightCurve {
    let n = order.order_number();
    let max_re_root = match order {
        HoaOrder::First => 1.0_f64 / 3.0_f64.sqrt(),
        HoaOrder::Second => (3.0_f64 / 5.0_f64).sqrt(),
        HoaOrder::Third => ((30.0_f64 + 480.0_f64.sqrt()) / 70.0_f64).sqrt(),
    };

    let mut raw_weights = BTreeMap::new();
    for l in 0..=n {
        let w = match mode {
            DecodingWeightMode::Basic => 1.0,
            DecodingWeightMode::MaxRe => legendre_p(l, max_re_root),
            DecodingWeightMode::InPhase => in_phase_weight(n, l),
        };
        raw_weights.insert(l, w);
    }

    let weighted_energy_sum: f64 = raw_weights
        .iter()
        .map(|(&l, &w)| (2.0 * f64::from(l) + 1.0) * w * w)
        .sum();
    let basic_energy_sum = f64::from(n + 1) * f64::from(n + 1);
    let energy_gain_factor = match normalization {
        WeightNormalization::RawOrderZeroUnit => 1.0,
        WeightNormalization::EnergyPreserving => (basic_energy_sum / weighted_energy_sum).sqrt(),
    };

    let mut per_order_weights = BTreeMap::new();
    for (l, w) in raw_weights {
        per_order_weights.insert(l, w * energy_gain_factor);
    }

    let mut per_acn_weights = Vec::with_capacity(order.channel_count());
    for l in 0..=n {
        let w = per_order_weights.get(&l).copied().unwrap_or(0.0);
        let count = 2 * usize::from(l) + 1;
        for _ in 0..count {
            per_acn_weights.push(w);
        }
    }

    let theoretical_max_re_norm = match mode {
        DecodingWeightMode::MaxRe => max_re_root,
        DecodingWeightMode::Basic => compute_theoretical_re_norm(&per_order_weights),
        DecodingWeightMode::InPhase => compute_theoretical_re_norm(&per_order_weights),
    };

    DecodingWeightCurve {
        order,
        mode,
        normalization,
        per_order_weights,
        per_acn_weights,
        theoretical_max_re_norm,
        energy_gain_factor,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerNode {
    pub id: u32,
    pub label_zh: String,
    pub direction: SphericalDirection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeakerLayoutPreset {
    RegularTetrahedron4,
    RegularOctahedron6,
    Cube8,
    Icosahedron12,
    FibonacciSphere24,
}

impl SpeakerLayoutPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RegularTetrahedron4 => "正四面体 4 扬声器球面阵列",
            Self::RegularOctahedron6 => "正八面体 6 扬声器球面阵列",
            Self::Cube8 => "立方体 8 扬声器球面阵列",
            Self::Icosahedron12 => "正二十面体 12 扬声器球面阵列",
            Self::FibonacciSphere24 => "斐波那契 24 扬声器球面阵列",
        }
    }

    pub fn build_speakers(self) -> Vec<SpeakerNode> {
        match self {
            Self::RegularTetrahedron4 => {
                let coords = [
                    (1.0, 1.0, 1.0),
                    (1.0, -1.0, -1.0),
                    (-1.0, 1.0, -1.0),
                    (-1.0, -1.0, 1.0),
                ];
                build_nodes_from_xyz(&coords, "四面体节点")
            }
            Self::RegularOctahedron6 => {
                let coords = [
                    (1.0, 0.0, 0.0),
                    (-1.0, 0.0, 0.0),
                    (0.0, 1.0, 0.0),
                    (0.0, -1.0, 0.0),
                    (0.0, 0.0, 1.0),
                    (0.0, 0.0, -1.0),
                ];
                build_nodes_from_xyz(&coords, "八面体节点")
            }
            Self::Cube8 => {
                let coords = [
                    (1.0, 1.0, 1.0),
                    (1.0, -1.0, 1.0),
                    (-1.0, 1.0, 1.0),
                    (-1.0, -1.0, 1.0),
                    (1.0, 1.0, -1.0),
                    (1.0, -1.0, -1.0),
                    (-1.0, 1.0, -1.0),
                    (-1.0, -1.0, -1.0),
                ];
                build_nodes_from_xyz(&coords, "立方体节点")
            }
            Self::Icosahedron12 => {
                let phi = (1.0_f64 + 5.0_f64.sqrt()) * 0.5;
                let coords = [
                    (0.0, 1.0, phi),
                    (0.0, -1.0, phi),
                    (0.0, 1.0, -phi),
                    (0.0, -1.0, -phi),
                    (1.0, phi, 0.0),
                    (-1.0, phi, 0.0),
                    (1.0, -phi, 0.0),
                    (-1.0, -phi, 0.0),
                    (phi, 0.0, 1.0),
                    (-phi, 0.0, 1.0),
                    (phi, 0.0, -1.0),
                    (-phi, 0.0, -1.0),
                ];
                build_nodes_from_xyz(&coords, "二十面体节点")
            }
            Self::FibonacciSphere24 => {
                let dirs = build_fibonacci_probe_grid(24).unwrap_or_default();
                dirs.into_iter()
                    .enumerate()
                    .map(|(idx, direction)| SpeakerNode {
                        id: (idx + 1) as u32,
                        label_zh: format!("斐波那契扬声器 #{}", idx + 1),
                        direction,
                    })
                    .collect()
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SamplingDecoder {
    order: HoaOrder,
    weight_curve: DecodingWeightCurve,
    speakers: Vec<SpeakerNode>,
    decode_matrix: Vec<Vec<f64>>,
}

impl SamplingDecoder {
    pub fn new(
        order: HoaOrder,
        mode: DecodingWeightMode,
        normalization: WeightNormalization,
        speakers: Vec<SpeakerNode>,
    ) -> Result<Self, AmbisonicsSpecError> {
        let min_speakers = order.channel_count();
        if speakers.len() < min_speakers {
            return Err(AmbisonicsSpecError::InsufficientSpeakers {
                minimum: min_speakers,
                actual: speakers.len(),
            });
        }
        let mut seen_ids = BTreeSet::new();
        let mut validated_speakers = Vec::with_capacity(speakers.len());
        for speaker in speakers {
            if !seen_ids.insert(speaker.id) {
                return Err(AmbisonicsSpecError::DuplicateSpeakerId {
                    speaker_id: speaker.id,
                });
            }
            let dir = SphericalDirection::new(
                speaker.direction.azimuth_deg,
                speaker.direction.elevation_deg,
            )?;
            validated_speakers.push(SpeakerNode {
                id: speaker.id,
                label_zh: speaker.label_zh,
                direction: dir,
            });
        }

        let weight_curve = compute_decoding_weight_curve(order, mode, normalization);
        let speaker_count = validated_speakers.len() as f64;
        let channel_count = order.channel_count();
        let mut decode_matrix = Vec::with_capacity(validated_speakers.len());

        for speaker in &validated_speakers {
            let unit = speaker.direction.to_unit_vec3();
            let sn3d_vec = encode_point_source_sn3d(unit, order);
            let mut row = Vec::with_capacity(channel_count);
            for (acn, &y_sn3d) in sn3d_vec.iter().enumerate() {
                let (l, _) = order_degree_from_acn(acn)?;
                let n3d_scale = 2.0 * f64::from(l) + 1.0;
                let modal_weight = weight_curve.per_acn_weights[acn];
                row.push((n3d_scale * modal_weight / speaker_count) * y_sn3d);
            }
            decode_matrix.push(row);
        }

        Ok(Self {
            order,
            weight_curve,
            speakers: validated_speakers,
            decode_matrix,
        })
    }

    pub fn order(&self) -> HoaOrder {
        self.order
    }

    pub fn weight_curve(&self) -> &DecodingWeightCurve {
        &self.weight_curve
    }

    pub fn speakers(&self) -> &[SpeakerNode] {
        &self.speakers
    }

    pub fn decode_matrix(&self) -> &[Vec<f64>] {
        &self.decode_matrix
    }

    pub fn decode_sn3d(&self, frame: &[f64]) -> Result<Vec<f64>, AmbisonicsSpecError> {
        let expected = self.order.channel_count();
        if frame.len() != expected {
            return Err(AmbisonicsSpecError::ChannelCountMismatch {
                expected,
                actual: frame.len(),
            });
        }
        for &val in frame {
            if !val.is_finite() {
                return Err(AmbisonicsSpecError::NonFiniteScalar {
                    field: "待解码声场帧",
                });
            }
        }
        let mut gains = Vec::with_capacity(self.speakers.len());
        for row in &self.decode_matrix {
            let mut acc = 0.0_f64;
            for (&coeff, &sample) in row.iter().zip(frame.iter()) {
                acc += coeff * sample;
            }
            gains.push(acc);
        }
        Ok(gains)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SphericalAuditThresholds {
    pub max_energy_ripple_db: f64,
    pub max_re_angular_error_deg: f64,
    pub min_re_norm: f64,
    pub require_non_negative_gains: bool,
}

impl SphericalAuditThresholds {
    pub fn recommended(order: HoaOrder, mode: DecodingWeightMode) -> Self {
        let min_re = match (order, mode) {
            (HoaOrder::First, DecodingWeightMode::Basic) => 0.45,
            (HoaOrder::First, DecodingWeightMode::MaxRe) => 0.55,
            (HoaOrder::First, DecodingWeightMode::InPhase) => 0.48,
            (HoaOrder::Second, DecodingWeightMode::Basic) => 0.65,
            (HoaOrder::Second, DecodingWeightMode::MaxRe) => 0.72,
            (HoaOrder::Second, DecodingWeightMode::InPhase) => 0.60,
            (HoaOrder::Third, DecodingWeightMode::Basic) => 0.75,
            (HoaOrder::Third, DecodingWeightMode::MaxRe) => 0.80,
            (HoaOrder::Third, DecodingWeightMode::InPhase) => 0.68,
        };
        Self {
            max_energy_ripple_db: 1.5,
            max_re_angular_error_deg: 10.0,
            min_re_norm: min_re,
            require_non_negative_gains: matches!(mode, DecodingWeightMode::InPhase),
        }
    }

    pub fn validate(&self) -> Result<(), AmbisonicsSpecError> {
        if !self.max_energy_ripple_db.is_finite() || self.max_energy_ripple_db < 0.0 {
            return Err(AmbisonicsSpecError::InvalidAuditThreshold {
                field: "最大能量波动分贝",
            });
        }
        if !self.max_re_angular_error_deg.is_finite() || self.max_re_angular_error_deg < 0.0 {
            return Err(AmbisonicsSpecError::InvalidAuditThreshold {
                field: "最大能量向量角度误差",
            });
        }
        if !self.min_re_norm.is_finite() || !(0.0..=1.0).contains(&self.min_re_norm) {
            return Err(AmbisonicsSpecError::InvalidAuditThreshold {
                field: "最小能量向量模长",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectionEnergySample {
    pub direction: SphericalDirection,
    pub pressure_gain: f64,
    pub total_energy: f64,
    pub energy_db: f64,
    pub rv_norm: f64,
    pub re_norm: f64,
    pub rv_angular_error_deg: f64,
    pub re_angular_error_deg: f64,
    pub min_speaker_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SphericalEnergyAuditReport {
    pub order: HoaOrder,
    pub mode: DecodingWeightMode,
    pub speaker_count: usize,
    pub sample_count: usize,
    pub min_energy_db: f64,
    pub max_energy_db: f64,
    pub mean_energy_db: f64,
    pub energy_ripple_db: f64,
    pub mean_re_norm: f64,
    pub min_re_norm: f64,
    pub max_re_angular_error_deg: f64,
    pub min_speaker_gain: f64,
    pub passed: bool,
    pub summary_zh: String,
    pub diagnostics_zh: Vec<String>,
    pub samples: Vec<DirectionEnergySample>,
}

pub fn build_fibonacci_probe_grid(
    sample_count: usize,
) -> Result<Vec<SphericalDirection>, AmbisonicsSpecError> {
    if sample_count == 0 {
        return Err(AmbisonicsSpecError::EmptyAuditGrid);
    }
    let golden_angle = PI * (3.0 - 5.0_f64.sqrt());
    let mut grid = Vec::with_capacity(sample_count);
    for idx in 0..sample_count {
        let t = (idx as f64 + 0.5) / (sample_count as f64);
        let z = 1.0 - 2.0 * t;
        let radius = (1.0 - z * z).max(0.0).sqrt();
        let phi = golden_angle * (idx as f64);
        let unit = UnitVec3::from_xyz(radius * phi.cos(), radius * phi.sin(), z)?;
        grid.push(SphericalDirection::from_unit_vec3(unit));
    }
    Ok(grid)
}

pub fn evaluate_direction_energy(
    decoder: &SamplingDecoder,
    direction: SphericalDirection,
) -> Result<DirectionEnergySample, AmbisonicsSpecError> {
    let validated_dir = SphericalDirection::new(direction.azimuth_deg, direction.elevation_deg)?;
    let target_unit = validated_dir.to_unit_vec3();
    let sn3d = encode_point_source_sn3d(target_unit, decoder.order());
    let gains = decoder.decode_sn3d(&sn3d)?;

    let mut pressure_gain = 0.0_f64;
    let mut total_energy = 0.0_f64;
    let mut rv_vec = [0.0_f64; 3];
    let mut re_vec = [0.0_f64; 3];
    let mut min_speaker_gain = f64::INFINITY;

    for (speaker, &g) in decoder.speakers().iter().zip(gains.iter()) {
        let u = speaker.direction.to_unit_vec3();
        let g2 = g * g;
        pressure_gain += g;
        total_energy += g2;
        rv_vec[0] += g * u.x;
        rv_vec[1] += g * u.y;
        rv_vec[2] += g * u.z;
        re_vec[0] += g2 * u.x;
        re_vec[1] += g2 * u.y;
        re_vec[2] += g2 * u.z;
        if g < min_speaker_gain {
            min_speaker_gain = g;
        }
    }

    let pressure_denom = pressure_gain.abs().max(ENERGY_FLOOR);
    let rv_norm = (rv_vec[0] * rv_vec[0] + rv_vec[1] * rv_vec[1] + rv_vec[2] * rv_vec[2]).sqrt()
        / pressure_denom;

    let energy_denom = total_energy.max(ENERGY_FLOOR);
    let re_norm = (re_vec[0] * re_vec[0] + re_vec[1] * re_vec[1] + re_vec[2] * re_vec[2]).sqrt()
        / energy_denom;

    let rv_angular_error_deg = match UnitVec3::from_xyz(rv_vec[0], rv_vec[1], rv_vec[2]) {
        Ok(u) => target_unit.angular_distance_deg(u),
        Err(_) => 180.0,
    };
    let re_angular_error_deg = match UnitVec3::from_xyz(re_vec[0], re_vec[1], re_vec[2]) {
        Ok(u) => target_unit.angular_distance_deg(u),
        Err(_) => 180.0,
    };
    let energy_db = 10.0 * total_energy.max(ENERGY_FLOOR).log10();

    Ok(DirectionEnergySample {
        direction: validated_dir,
        pressure_gain,
        total_energy,
        energy_db,
        rv_norm,
        re_norm,
        rv_angular_error_deg,
        re_angular_error_deg,
        min_speaker_gain,
    })
}

pub fn audit_decoder_spherical_energy(
    decoder: &SamplingDecoder,
    probe_directions: &[SphericalDirection],
    thresholds: &SphericalAuditThresholds,
) -> Result<SphericalEnergyAuditReport, AmbisonicsSpecError> {
    if probe_directions.is_empty() {
        return Err(AmbisonicsSpecError::EmptyAuditGrid);
    }
    thresholds.validate()?;

    let mut samples = Vec::with_capacity(probe_directions.len());
    let mut min_energy_db = f64::INFINITY;
    let mut max_energy_db = f64::NEG_INFINITY;
    let mut energy_db_sum = 0.0_f64;
    let mut re_norm_sum = 0.0_f64;
    let mut min_re_norm = f64::INFINITY;
    let mut max_re_angular_error_deg = 0.0_f64;
    let mut min_speaker_gain = f64::INFINITY;

    for &dir in probe_directions {
        let sample = evaluate_direction_energy(decoder, dir)?;
        if sample.energy_db < min_energy_db {
            min_energy_db = sample.energy_db;
        }
        if sample.energy_db > max_energy_db {
            max_energy_db = sample.energy_db;
        }
        energy_db_sum += sample.energy_db;
        re_norm_sum += sample.re_norm;
        if sample.re_norm < min_re_norm {
            min_re_norm = sample.re_norm;
        }
        if sample.re_angular_error_deg > max_re_angular_error_deg {
            max_re_angular_error_deg = sample.re_angular_error_deg;
        }
        if sample.min_speaker_gain < min_speaker_gain {
            min_speaker_gain = sample.min_speaker_gain;
        }
        samples.push(sample);
    }

    let sample_count = samples.len();
    let mean_energy_db = energy_db_sum / (sample_count as f64);
    let energy_ripple_db = max_energy_db - min_energy_db;
    let mean_re_norm = re_norm_sum / (sample_count as f64);

    let mut diagnostics_zh = Vec::new();
    if energy_ripple_db > thresholds.max_energy_ripple_db {
        diagnostics_zh.push(format!(
            "球面能量波动 {:.3} dB 超出阈值 {:.3} dB",
            energy_ripple_db, thresholds.max_energy_ripple_db
        ));
    }
    if max_re_angular_error_deg > thresholds.max_re_angular_error_deg {
        diagnostics_zh.push(format!(
            "最大能量向量定位误差 {:.2} 度超出阈值 {:.2} 度",
            max_re_angular_error_deg, thresholds.max_re_angular_error_deg
        ));
    }
    if min_re_norm < thresholds.min_re_norm {
        diagnostics_zh.push(format!(
            "最小能量向量模长 {:.4} 低于阈值 {:.4}",
            min_re_norm, thresholds.min_re_norm
        ));
    }
    if thresholds.require_non_negative_gains && min_speaker_gain < -1e-6 {
        diagnostics_zh.push(format!(
            "同相模式检测到负旁瓣增益 {:.6}，不满足非负约束",
            min_speaker_gain
        ));
    }

    let passed = diagnostics_zh.is_empty();
    let summary_zh = if passed {
        format!(
            "{}（{}，{} 只扬声器）通过球面能量审计：波动 {:.3} dB，平均 rE {:.4}，最大角度误差 {:.2} 度",
            decoder.order().label_zh(),
            decoder.weight_curve().mode.label_zh(),
            decoder.speakers().len(),
            energy_ripple_db,
            mean_re_norm,
            max_re_angular_error_deg
        )
    } else {
        format!(
            "{}（{}，{} 只扬声器）未通过球面能量审计，共 {} 项告警",
            decoder.order().label_zh(),
            decoder.weight_curve().mode.label_zh(),
            decoder.speakers().len(),
            diagnostics_zh.len()
        )
    };

    Ok(SphericalEnergyAuditReport {
        order: decoder.order(),
        mode: decoder.weight_curve().mode,
        speaker_count: decoder.speakers().len(),
        sample_count,
        min_energy_db,
        max_energy_db,
        mean_energy_db,
        energy_ripple_db,
        mean_re_norm,
        min_re_norm,
        max_re_angular_error_deg,
        min_speaker_gain,
        passed,
        summary_zh,
        diagnostics_zh,
        samples,
    })
}

fn wrap_angle_deg_180(angle_deg: f64) -> f64 {
    let mut a = (angle_deg + 180.0).rem_euclid(360.0) - 180.0;
    if a <= -180.0 {
        a += 360.0;
    }
    if a == -0.0 { 0.0 } else { a }
}

fn rotation_x_3x3(rad: f64) -> [[f64; 3]; 3] {
    let (s, c) = rad.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

fn rotation_y_3x3(rad: f64) -> [[f64; 3]; 3] {
    let (s, c) = rad.sin_cos();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

fn rotation_z_3x3(rad: f64) -> [[f64; 3]; 3] {
    let (s, c) = rad.sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

fn mul_3x3(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0_f64; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
        }
    }
    out
}

fn transpose_3x3(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    [
        [m[0][0], m[1][0], m[2][0]],
        [m[0][1], m[1][1], m[2][1]],
        [m[0][2], m[1][2], m[2][2]],
    ]
}

fn determinant_3x3(m: [[f64; 3]; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

fn validate_spatial_rotation_matrix(matrix: [[f64; 3]; 3]) -> Result<(), AmbisonicsSpecError> {
    for row in &matrix {
        for &val in row {
            if !val.is_finite() {
                return Err(AmbisonicsSpecError::NonFiniteScalar {
                    field: "三维旋转矩阵元素",
                });
            }
        }
    }
    let mt = transpose_3x3(matrix);
    let prod = mul_3x3(mt, matrix);
    let mut max_error = 0.0_f64;
    for r in 0..3 {
        for c in 0..3 {
            let target = if r == c { 1.0 } else { 0.0 };
            let err = (prod[r][c] - target).abs();
            if err > max_error {
                max_error = err;
            }
        }
    }
    if max_error > ORTHOGONALITY_TOLERANCE {
        return Err(AmbisonicsSpecError::NonOrthogonalRotationMatrix { max_error });
    }
    let determinant = determinant_3x3(matrix);
    if (determinant - 1.0).abs() > DETERMINANT_TOLERANCE {
        return Err(AmbisonicsSpecError::ImproperRotationDeterminant { determinant });
    }
    Ok(())
}

fn build_order1_rotation_block(m: [[f64; 3]; 3]) -> Vec<Vec<f64>> {
    vec![
        vec![m[1][1], m[1][2], m[1][0]],
        vec![m[2][1], m[2][2], m[2][0]],
        vec![m[0][1], m[0][2], m[0][0]],
    ]
}

fn block_get(block: &[Vec<f64>], l: i32, m: i32, n: i32) -> f64 {
    let r = (m + l) as usize;
    let c = (n + l) as usize;
    block[r][c]
}

fn ir_p(i: i32, l: i32, a: i32, b: i32, r1: &[Vec<f64>], r_prev: &[Vec<f64>]) -> f64 {
    let prev_l = l - 1;
    if b == l {
        block_get(r1, 1, i, 1) * block_get(r_prev, prev_l, a, prev_l)
            - block_get(r1, 1, i, -1) * block_get(r_prev, prev_l, a, -prev_l)
    } else if b == -l {
        block_get(r1, 1, i, 1) * block_get(r_prev, prev_l, a, -prev_l)
            + block_get(r1, 1, i, -1) * block_get(r_prev, prev_l, a, prev_l)
    } else {
        block_get(r1, 1, i, 0) * block_get(r_prev, prev_l, a, b)
    }
}

fn ir_v(l: i32, m: i32, n: i32, r1: &[Vec<f64>], r_prev: &[Vec<f64>]) -> f64 {
    if m == 0 {
        ir_p(1, l, 1, n, r1, r_prev) + ir_p(-1, l, -1, n, r1, r_prev)
    } else if m > 0 {
        let d: f64 = if m == 1 { 1.0 } else { 0.0 };
        ir_p(1, l, m - 1, n, r1, r_prev) * (1.0 + d).sqrt()
            - ir_p(-1, l, -(m - 1), n, r1, r_prev) * (1.0 - d)
    } else {
        let d: f64 = if m == -1 { 1.0 } else { 0.0 };
        ir_p(1, l, m + 1, n, r1, r_prev) * (1.0 - d)
            + ir_p(-1, l, -(m + 1), n, r1, r_prev) * (1.0 + d).sqrt()
    }
}

fn ir_w(l: i32, m: i32, n: i32, r1: &[Vec<f64>], r_prev: &[Vec<f64>]) -> f64 {
    if m > 0 {
        ir_p(1, l, m + 1, n, r1, r_prev) + ir_p(-1, l, -(m + 1), n, r1, r_prev)
    } else {
        ir_p(1, l, m - 1, n, r1, r_prev) - ir_p(-1, l, -(m - 1), n, r1, r_prev)
    }
}

fn build_ivanic_ruedenberg_block(l: i32, r1: &[Vec<f64>], r_prev: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let dim = (2 * l + 1) as usize;
    let mut block = vec![vec![0.0_f64; dim]; dim];
    for m in -l..=l {
        for n in -l..=l {
            let denom = if n.abs() == l {
                f64::from(2 * l * (2 * l - 1))
            } else {
                f64::from((l + n) * (l - n))
            };
            let abs_m = m.abs();
            let d0 = if m == 0 { 1.0 } else { 0.0 };

            let u_coeff = (f64::from((l + m) * (l - m)) / denom).sqrt();
            let v_coeff = 0.5
                * (f64::from((l + abs_m - 1) * (l + abs_m)) * (1.0 + d0) / denom).sqrt()
                * (1.0 - 2.0 * d0);
            let w_coeff =
                -0.5 * (f64::from((l - abs_m - 1) * (l - abs_m)) / denom).sqrt() * (1.0 - d0);

            let mut val = 0.0_f64;
            if u_coeff.abs() > 0.0 {
                val += u_coeff * ir_p(0, l, m, n, r1, r_prev);
            }
            if v_coeff.abs() > 0.0 {
                val += v_coeff * ir_v(l, m, n, r1, r_prev);
            }
            if w_coeff.abs() > 0.0 {
                val += w_coeff * ir_w(l, m, n, r1, r_prev);
            }
            block[(m + l) as usize][(n + l) as usize] = val;
        }
    }
    block
}

fn mul_square_matrices(a: &[Vec<f64>], b: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let dim = a.len();
    let mut out = vec![vec![0.0_f64; dim]; dim];
    for r in 0..dim {
        for c in 0..dim {
            let mut acc = 0.0_f64;
            for k in 0..dim {
                acc += a[r][k] * b[k][c];
            }
            out[r][c] = acc;
        }
    }
    out
}

fn legendre_p(order: u8, x: f64) -> f64 {
    match order {
        0 => 1.0,
        1 => x,
        2 => 0.5 * (3.0 * x * x - 1.0),
        3 => 0.5 * x * (5.0 * x * x - 3.0),
        _ => 0.0,
    }
}

fn factorial_f64(n: u8) -> f64 {
    let mut acc = 1.0_f64;
    for k in 2..=n {
        acc *= f64::from(k);
    }
    acc
}

fn in_phase_weight(max_order: u8, l: u8) -> f64 {
    let num = factorial_f64(max_order) * factorial_f64(max_order + 1);
    let den = factorial_f64(max_order + l + 1) * factorial_f64(max_order - l);
    num / den
}

fn compute_theoretical_re_norm(weights: &BTreeMap<u8, f64>) -> f64 {
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    let max_l = weights.keys().copied().max().unwrap_or(0);
    for l in 0..=max_l {
        let al = weights.get(&l).copied().unwrap_or(0.0);
        den += (2.0 * f64::from(l) + 1.0) * al * al;
        if l < max_l {
            let al_next = weights.get(&(l + 1)).copied().unwrap_or(0.0);
            num += 2.0 * f64::from(l + 1) * al * al_next;
        }
    }
    if den <= ENERGY_FLOOR { 0.0 } else { num / den }
}

fn build_nodes_from_xyz(coords: &[(f64, f64, f64)], prefix: &str) -> Vec<SpeakerNode> {
    let mut nodes = Vec::with_capacity(coords.len());
    for (idx, &(x, y, z)) in coords.iter().enumerate() {
        if let Ok(unit) = UnitVec3::from_xyz(x, y, z) {
            nodes.push(SpeakerNode {
                id: (idx + 1) as u32,
                label_zh: format!("{} #{}", prefix, idx + 1),
                direction: SphericalDirection::from_unit_vec3(unit),
            });
        }
    }
    nodes
}

pub fn fuma_w_reference_gain() -> f64 {
    FRAC_1_SQRT_2
}

#[cfg(test)]
mod tests;
