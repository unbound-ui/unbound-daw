use std::error::Error;
use std::fmt;

const MAX_HOA_ORDER: usize = 3;
const MAX_HOA_CHANNELS: usize = 16;
const HOA1_CHANNELS: usize = 4;
const HOA2_CHANNELS: usize = 9;
const HOA3_CHANNELS: usize = 16;
const DENORMAL_THRESHOLD: f64 = 1e-20;
const ORTHO_TOLERANCE: f64 = 1e-4;
const DET_TOLERANCE: f64 = 1e-4;
const MIN_NORM_THRESHOLD: f64 = 1e-12;
const FUMA_W_SCALE: f64 = 0.707_106_781_186_547_6;
const SQRT_2: f64 = 1.414_213_562_373_095_1;

#[derive(Debug, Clone, PartialEq)]
pub enum HoaSpecError {
    UnsupportedOrder { order: usize },
    InvalidChannelCount { channels: usize },
    InvalidAcnIndex { acn: usize },
    DegreeOrderOutOfRange { degree: usize, order: isize },
    BufferLengthMismatch { expected: usize, actual: usize },
    NonFiniteValue { field: &'static str },
    ElevationOutOfRange { elevation_deg: f64 },
    ZeroDirectionVector,
    InvalidRotationMatrix { reason: &'static str },
    EnergyDriftExceeded { drift: f64, tolerance: f64 },
    FumaOrderUnsupported { order: usize },
    NegativeTolerance { tolerance: f64 },
}

impl HoaSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::UnsupportedOrder { .. } => "不支持的 Ambisonics 阶数，仅允许 1 至 3 阶",
            Self::InvalidChannelCount { .. } => "Ambisonics 通道数非法，1 至 3 阶必须为 4、9 或 16",
            Self::InvalidAcnIndex { .. } => "ACN 通道索引越界，3 阶 HOA 最大索引为 15",
            Self::DegreeOrderOutOfRange { .. } => {
                "球谐阶数或次序超出有效范围（需满足 |m| <= l 且 l <= 3）"
            }
            Self::BufferLengthMismatch { .. } => "Ambisonics 缓冲区长度与指定阶数不匹配",
            Self::NonFiniteValue { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::ElevationOutOfRange { .. } => "仰角超出 [-90, 90] 度有效范围",
            Self::ZeroDirectionVector => "方向向量长度为零，无法归一化",
            Self::InvalidRotationMatrix { .. } => "旋转矩阵不符合右手正交矩阵规范",
            Self::EnergyDriftExceeded { .. } => "旋转后球谐信号能量守恒误差超过允许阈值",
            Self::FumaOrderUnsupported { .. } => "FuMa 转换仅支持 1 阶 Ambisonics（4 通道）",
            Self::NegativeTolerance { .. } => "误差容限必须为非负有限数值",
        }
    }
}

impl fmt::Display for HoaSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedOrder { order } => {
                write!(f, "{}（实际阶数：{}）", self.message_zh(), order)
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "{}（实际通道数：{}）", self.message_zh(), channels)
            }
            Self::InvalidAcnIndex { acn } => {
                write!(f, "{}（实际索引：{}）", self.message_zh(), acn)
            }
            Self::DegreeOrderOutOfRange { degree, order } => {
                write!(f, "{}（实际 l={}，m={}）", self.message_zh(), degree, order)
            }
            Self::BufferLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "{}（期望：{}，实际：{}）",
                    self.message_zh(),
                    expected,
                    actual
                )
            }
            Self::NonFiniteValue { field } => {
                write!(f, "{}（字段：{}）", self.message_zh(), field)
            }
            Self::ElevationOutOfRange { elevation_deg } => {
                write!(f, "{}（实际仰角：{}）", self.message_zh(), elevation_deg)
            }
            Self::ZeroDirectionVector => f.write_str(self.message_zh()),
            Self::InvalidRotationMatrix { reason } => {
                write!(f, "{}（原因：{}）", self.message_zh(), reason)
            }
            Self::EnergyDriftExceeded { drift, tolerance } => {
                write!(
                    f,
                    "{}（误差：{}，阈值：{}）",
                    self.message_zh(),
                    drift,
                    tolerance
                )
            }
            Self::FumaOrderUnsupported { order } => {
                write!(f, "{}（实际阶数：{}）", self.message_zh(), order)
            }
            Self::NegativeTolerance { tolerance } => {
                write!(f, "{}（实际阈值：{}）", self.message_zh(), tolerance)
            }
        }
    }
}

impl Error for HoaSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HoaOrder {
    First,
    Second,
    Third,
}

impl HoaOrder {
    pub fn order_index(self) -> usize {
        match self {
            Self::First => 1,
            Self::Second => 2,
            Self::Third => 3,
        }
    }

    pub fn channel_count(self) -> usize {
        match self {
            Self::First => HOA1_CHANNELS,
            Self::Second => HOA2_CHANNELS,
            Self::Third => HOA3_CHANNELS,
        }
    }

    pub fn from_order_index(order: usize) -> Result<Self, HoaSpecError> {
        match order {
            1 => Ok(Self::First),
            2 => Ok(Self::Second),
            3 => Ok(Self::Third),
            _ => Err(HoaSpecError::UnsupportedOrder { order }),
        }
    }

    pub fn from_channel_count(channels: usize) -> Result<Self, HoaSpecError> {
        match channels {
            HOA1_CHANNELS => Ok(Self::First),
            HOA2_CHANNELS => Ok(Self::Second),
            HOA3_CHANNELS => Ok(Self::Third),
            _ => Err(HoaSpecError::InvalidChannelCount { channels }),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::First => "一阶 Ambisonics（FOA，4 声道）",
            Self::Second => "二阶 Ambisonics（HOA-2，9 声道）",
            Self::Third => "三阶 Ambisonics（HOA-3，16 声道）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HoaNormalization {
    Sn3d,
    N3d,
}

impl HoaNormalization {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sn3d => "SN3D 半归一化（AmbiX 标准）",
            Self::N3d => "N3D 全归一化",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HoaChannelOrdering {
    Acn,
    Fuma,
}

impl HoaChannelOrdering {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Acn => "ACN 通道排序（AmbiX 标准）",
            Self::Fuma => "FuMa 传统排序（仅 1 阶）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcnChannelDescriptor {
    pub acn: usize,
    pub degree: usize,
    pub order: isize,
    pub component_label: &'static str,
    pub sn3d_to_n3d_gain: f64,
}

pub fn max_hoa_order() -> usize {
    MAX_HOA_ORDER
}

pub fn max_hoa_channels() -> usize {
    MAX_HOA_CHANNELS
}

pub fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD || value == 0.0 {
        0.0
    } else {
        value
    }
}

pub fn sn3d_to_n3d_factor(degree: usize) -> Result<f64, HoaSpecError> {
    if degree > MAX_HOA_ORDER {
        return Err(HoaSpecError::UnsupportedOrder { order: degree });
    }
    Ok(((2 * degree + 1) as f64).sqrt())
}

pub fn n3d_to_sn3d_factor(degree: usize) -> Result<f64, HoaSpecError> {
    Ok(1.0 / sn3d_to_n3d_factor(degree)?)
}

pub fn acn_index(degree: usize, order: isize) -> Result<usize, HoaSpecError> {
    if degree > MAX_HOA_ORDER {
        return Err(HoaSpecError::DegreeOrderOutOfRange { degree, order });
    }
    let degree_signed = degree as isize;
    if order < -degree_signed || order > degree_signed {
        return Err(HoaSpecError::DegreeOrderOutOfRange { degree, order });
    }
    let base = degree * degree + degree;
    Ok((base as isize + order) as usize)
}

pub fn decode_acn(acn: usize) -> Result<(usize, isize), HoaSpecError> {
    if acn >= MAX_HOA_CHANNELS {
        return Err(HoaSpecError::InvalidAcnIndex { acn });
    }
    let degree = if acn == 0 {
        0
    } else if acn < HOA1_CHANNELS {
        1
    } else if acn < HOA2_CHANNELS {
        2
    } else {
        3
    };
    let center = (degree * degree + degree) as isize;
    let order = acn as isize - center;
    Ok((degree, order))
}

const fn component_label_for_acn(acn: usize) -> &'static str {
    match acn {
        0 => "W (l=0, m=0)",
        1 => "Y (l=1, m=-1)",
        2 => "Z (l=1, m=0)",
        3 => "X (l=1, m=+1)",
        4 => "V (l=2, m=-2)",
        5 => "T (l=2, m=-1)",
        6 => "R (l=2, m=0)",
        7 => "S (l=2, m=+1)",
        8 => "U (l=2, m=+2)",
        9 => "Q (l=3, m=-3)",
        10 => "O (l=3, m=-2)",
        11 => "M (l=3, m=-1)",
        12 => "K (l=3, m=0)",
        13 => "L (l=3, m=+1)",
        14 => "N (l=3, m=+2)",
        _ => "P (l=3, m=+3)",
    }
}

pub fn channel_descriptor(acn: usize) -> Result<AcnChannelDescriptor, HoaSpecError> {
    let (degree, order) = decode_acn(acn)?;
    Ok(AcnChannelDescriptor {
        acn,
        degree,
        order,
        component_label: component_label_for_acn(acn),
        sn3d_to_n3d_gain: sn3d_to_n3d_factor(degree)?,
    })
}

pub fn channel_layout(order: HoaOrder) -> Vec<AcnChannelDescriptor> {
    let count = order.channel_count();
    let mut layout = Vec::with_capacity(count);
    for acn in 0..count {
        if let Ok(desc) = channel_descriptor(acn) {
            layout.push(desc);
        }
    }
    layout
}

pub fn validate_buffer_len(order: HoaOrder, len: usize) -> Result<(), HoaSpecError> {
    let expected = order.channel_count();
    if len != expected {
        return Err(HoaSpecError::BufferLengthMismatch {
            expected,
            actual: len,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SphericalCoord {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, HoaSpecError> {
        if !azimuth_deg.is_finite() {
            return Err(HoaSpecError::NonFiniteValue {
                field: "azimuth_deg",
            });
        }
        if !elevation_deg.is_finite() {
            return Err(HoaSpecError::NonFiniteValue {
                field: "elevation_deg",
            });
        }
        if !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(HoaSpecError::ElevationOutOfRange { elevation_deg });
        }
        Ok(Self {
            azimuth_deg: flush_denormal(azimuth_deg),
            elevation_deg: flush_denormal(elevation_deg),
        })
    }

    pub fn to_unit_vector(self) -> [f64; 3] {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let (sin_az, cos_az) = az.sin_cos();
        let (sin_el, cos_el) = el.sin_cos();
        [
            flush_denormal(cos_el * cos_az),
            flush_denormal(cos_el * sin_az),
            flush_denormal(sin_el),
        ]
    }

    pub fn from_unit_vector(vec: [f64; 3]) -> Result<Self, HoaSpecError> {
        if !vec[0].is_finite() || !vec[1].is_finite() || !vec[2].is_finite() {
            return Err(HoaSpecError::NonFiniteValue { field: "vector" });
        }
        let norm = (vec[0] * vec[0] + vec[1] * vec[1] + vec[2] * vec[2]).sqrt();
        if !norm.is_finite() || norm < MIN_NORM_THRESHOLD {
            return Err(HoaSpecError::ZeroDirectionVector);
        }
        let x = vec[0] / norm;
        let y = vec[1] / norm;
        let z = (vec[2] / norm).clamp(-1.0, 1.0);
        let azimuth_deg = y.atan2(x).to_degrees();
        let elevation_deg = z.asin().to_degrees();
        Self::new(azimuth_deg, elevation_deg)
    }
}

pub fn evaluate_sn3d(order: HoaOrder, coord: SphericalCoord) -> [f64; MAX_HOA_CHANNELS] {
    let unit = coord.to_unit_vector();
    evaluate_sn3d_normalized(order, unit)
}

pub fn evaluate_sn3d_unit(
    order: HoaOrder,
    vec: [f64; 3],
) -> Result<[f64; MAX_HOA_CHANNELS], HoaSpecError> {
    if !vec[0].is_finite() || !vec[1].is_finite() || !vec[2].is_finite() {
        return Err(HoaSpecError::NonFiniteValue { field: "vector" });
    }
    let norm = (vec[0] * vec[0] + vec[1] * vec[1] + vec[2] * vec[2]).sqrt();
    if !norm.is_finite() || norm < MIN_NORM_THRESHOLD {
        return Err(HoaSpecError::ZeroDirectionVector);
    }
    let inv = 1.0 / norm;
    Ok(evaluate_sn3d_normalized(
        order,
        [vec[0] * inv, vec[1] * inv, vec[2] * inv],
    ))
}

fn evaluate_sn3d_normalized(order: HoaOrder, unit: [f64; 3]) -> [f64; MAX_HOA_CHANNELS] {
    let x = unit[0];
    let y = unit[1];
    let z = unit[2];
    let mut out = [0.0_f64; MAX_HOA_CHANNELS];
    out[0] = 1.0;
    out[1] = y;
    out[2] = z;
    out[3] = x;

    if order >= HoaOrder::Second {
        let x2 = x * x;
        let y2 = y * y;
        let z2 = z * z;
        let sqrt3 = 3.0_f64.sqrt();
        out[4] = sqrt3 * x * y;
        out[5] = sqrt3 * y * z;
        out[6] = 0.5 * (3.0 * z2 - 1.0);
        out[7] = sqrt3 * x * z;
        out[8] = 0.5 * sqrt3 * (x2 - y2);

        if order == HoaOrder::Third {
            let sqrt15 = 15.0_f64.sqrt();
            let sqrt_3_8 = (3.0_f64 / 8.0_f64).sqrt();
            let sqrt_5_8 = (5.0_f64 / 8.0_f64).sqrt();
            out[9] = sqrt_5_8 * y * (3.0 * x2 - y2);
            out[10] = sqrt15 * x * y * z;
            out[11] = sqrt_3_8 * y * (5.0 * z2 - 1.0);
            out[12] = 0.5 * z * (5.0 * z2 - 3.0);
            out[13] = sqrt_3_8 * x * (5.0 * z2 - 1.0);
            out[14] = 0.5 * sqrt15 * z * (x2 - y2);
            out[15] = sqrt_5_8 * x * (x2 - 3.0 * y2);
        }
    }

    for value in &mut out {
        *value = flush_denormal(*value);
    }
    out
}

pub fn convert_normalization(
    order: HoaOrder,
    from: HoaNormalization,
    to: HoaNormalization,
    coeffs: &mut [f64],
) -> Result<(), HoaSpecError> {
    validate_buffer_len(order, coeffs.len())?;
    for (idx, value) in coeffs.iter().enumerate() {
        if !value.is_finite() {
            let field = if idx == 0 { "coeff_w" } else { "coeff" };
            return Err(HoaSpecError::NonFiniteValue { field });
        }
    }
    if from == to {
        return Ok(());
    }
    for (acn, value) in coeffs.iter_mut().enumerate() {
        let (degree, _) = decode_acn(acn)?;
        let scale = match (from, to) {
            (HoaNormalization::Sn3d, HoaNormalization::N3d) => sn3d_to_n3d_factor(degree)?,
            (HoaNormalization::N3d, HoaNormalization::Sn3d) => n3d_to_sn3d_factor(degree)?,
            _ => 1.0,
        };
        *value = flush_denormal(*value * scale);
    }
    Ok(())
}

pub fn convert_fuma_to_acn_sn3d_foa(
    fuma: [f64; HOA1_CHANNELS],
) -> Result<[f64; HOA1_CHANNELS], HoaSpecError> {
    for value in fuma {
        if !value.is_finite() {
            return Err(HoaSpecError::NonFiniteValue { field: "fuma" });
        }
    }
    Ok([
        flush_denormal(fuma[0] * SQRT_2),
        flush_denormal(fuma[2]),
        flush_denormal(fuma[3]),
        flush_denormal(fuma[1]),
    ])
}

pub fn convert_acn_sn3d_to_fuma_foa(
    acn: [f64; HOA1_CHANNELS],
) -> Result<[f64; HOA1_CHANNELS], HoaSpecError> {
    for value in acn {
        if !value.is_finite() {
            return Err(HoaSpecError::NonFiniteValue { field: "acn" });
        }
    }
    Ok([
        flush_denormal(acn[0] * FUMA_W_SCALE),
        flush_denormal(acn[3]),
        flush_denormal(acn[1]),
        flush_denormal(acn[2]),
    ])
}

pub fn convert_fuma_to_acn_sn3d(
    order: HoaOrder,
    input: &[f64],
) -> Result<[f64; HOA1_CHANNELS], HoaSpecError> {
    if order != HoaOrder::First {
        return Err(HoaSpecError::FumaOrderUnsupported {
            order: order.order_index(),
        });
    }
    validate_buffer_len(order, input.len())?;
    convert_fuma_to_acn_sn3d_foa([input[0], input[1], input[2], input[3]])
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerRotationZyx {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
}

impl Default for EulerRotationZyx {
    fn default() -> Self {
        Self::identity()
    }
}

impl EulerRotationZyx {
    pub fn identity() -> Self {
        Self {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
        }
    }

    pub fn new(yaw_deg: f64, pitch_deg: f64, roll_deg: f64) -> Result<Self, HoaSpecError> {
        if !yaw_deg.is_finite() {
            return Err(HoaSpecError::NonFiniteValue { field: "yaw_deg" });
        }
        if !pitch_deg.is_finite() {
            return Err(HoaSpecError::NonFiniteValue { field: "pitch_deg" });
        }
        if !roll_deg.is_finite() {
            return Err(HoaSpecError::NonFiniteValue { field: "roll_deg" });
        }
        Ok(Self {
            yaw_deg: flush_denormal(yaw_deg),
            pitch_deg: flush_denormal(pitch_deg),
            roll_deg: flush_denormal(roll_deg),
        })
    }

    pub fn to_cartesian_matrix(self) -> [[f64; 3]; 3] {
        let (sy, cy) = self.yaw_deg.to_radians().sin_cos();
        let (sp, cp) = self.pitch_deg.to_radians().sin_cos();
        let (sr, cr) = self.roll_deg.to_radians().sin_cos();
        [
            [cy * cp, cy * sp * sr - sy * cr, cy * sp * cr + sy * sr],
            [sy * cp, sy * sp * sr + cy * cr, sy * sp * cr - cy * sr],
            [-sp, cp * sr, cp * cr],
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoaRotationMatrix {
    pub order1: [[f64; 3]; 3],
    pub order2: [[f64; 5]; 5],
    pub order3: [[f64; 7]; 7],
}

impl Default for HoaRotationMatrix {
    fn default() -> Self {
        Self::identity()
    }
}

impl HoaRotationMatrix {
    pub fn identity() -> Self {
        Self {
            order1: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            order2: [
                [1.0, 0.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 0.0, 1.0],
            ],
            order3: [
                [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    pub fn from_zyx_euler(angles: EulerRotationZyx) -> Self {
        let m = angles.to_cartesian_matrix();
        Self::build_unchecked(m)
    }

    pub fn from_cartesian(m: [[f64; 3]; 3]) -> Result<Self, HoaSpecError> {
        for row in m {
            for cell in row {
                if !cell.is_finite() {
                    return Err(HoaSpecError::NonFiniteValue { field: "matrix" });
                }
            }
        }
        let ortho_err = max_ortho_err_3(m);
        if ortho_err > ORTHO_TOLERANCE {
            return Err(HoaSpecError::InvalidRotationMatrix {
                reason: "非正交矩阵（R^T * R != I）",
            });
        }
        let det = det_3x3(m);
        if (det - 1.0).abs() > DET_TOLERANCE {
            return Err(HoaSpecError::InvalidRotationMatrix {
                reason: "行列式不等于 +1（存在反射或缩放）",
            });
        }
        Ok(Self::build_unchecked(m))
    }

    fn build_unchecked(m: [[f64; 3]; 3]) -> Self {
        let order1 = [
            [
                flush_denormal(m[1][1]),
                flush_denormal(m[1][2]),
                flush_denormal(m[1][0]),
            ],
            [
                flush_denormal(m[2][1]),
                flush_denormal(m[2][2]),
                flush_denormal(m[2][0]),
            ],
            [
                flush_denormal(m[0][1]),
                flush_denormal(m[0][2]),
                flush_denormal(m[0][0]),
            ],
        ];

        let mut order2 = [[0.0_f64; 5]; 5];
        for (mi, row) in order2.iter_mut().enumerate() {
            let m_val = mi as isize - 2;
            for (ni, cell) in row.iter_mut().enumerate() {
                let n_val = ni as isize - 2;
                *cell =
                    flush_denormal(ivanic_ruedenberg_entry(2, m_val, n_val, &order1, |a, b| {
                        order1[(a + 1) as usize][(b + 1) as usize]
                    }));
            }
        }

        let mut order3 = [[0.0_f64; 7]; 7];
        for (mi, row) in order3.iter_mut().enumerate() {
            let m_val = mi as isize - 3;
            for (ni, cell) in row.iter_mut().enumerate() {
                let n_val = ni as isize - 3;
                *cell =
                    flush_denormal(ivanic_ruedenberg_entry(3, m_val, n_val, &order1, |a, b| {
                        order2[(a + 2) as usize][(b + 2) as usize]
                    }));
            }
        }

        Self {
            order1,
            order2,
            order3,
        }
    }

    pub fn apply(
        self,
        order: HoaOrder,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), HoaSpecError> {
        validate_buffer_len(order, input.len())?;
        validate_buffer_len(order, output.len())?;
        for value in input {
            if !value.is_finite() {
                return Err(HoaSpecError::NonFiniteValue { field: "input" });
            }
        }

        output[0] = flush_denormal(input[0]);

        for row_idx in 0..3 {
            let mut acc = 0.0_f64;
            for col_idx in 0..3 {
                acc += self.order1[row_idx][col_idx] * input[1 + col_idx];
            }
            output[1 + row_idx] = flush_denormal(acc);
        }

        if order >= HoaOrder::Second {
            for row_idx in 0..5 {
                let mut acc = 0.0_f64;
                for col_idx in 0..5 {
                    acc += self.order2[row_idx][col_idx] * input[4 + col_idx];
                }
                output[4 + row_idx] = flush_denormal(acc);
            }
        }

        if order == HoaOrder::Third {
            for row_idx in 0..7 {
                let mut acc = 0.0_f64;
                for col_idx in 0..7 {
                    acc += self.order3[row_idx][col_idx] * input[9 + col_idx];
                }
                output[9 + row_idx] = flush_denormal(acc);
            }
        }

        Ok(())
    }

    pub fn apply_in_place(self, order: HoaOrder, coeffs: &mut [f64]) -> Result<(), HoaSpecError> {
        validate_buffer_len(order, coeffs.len())?;
        let count = order.channel_count();
        let mut temp = [0.0_f64; MAX_HOA_CHANNELS];
        temp[..count].copy_from_slice(coeffs);
        self.apply(order, &temp[..count], coeffs)
    }

    pub fn max_orthogonality_error(self) -> f64 {
        let e1 = max_ortho_err_3(self.order1);
        let e2 = max_ortho_err_5(self.order2);
        let e3 = max_ortho_err_7(self.order3);
        e1.max(e2).max(e3)
    }
}

pub fn hoa_energy(order: HoaOrder, coeffs: &[f64]) -> Result<f64, HoaSpecError> {
    validate_buffer_len(order, coeffs.len())?;
    let mut sum = 0.0_f64;
    for value in coeffs {
        if !value.is_finite() {
            return Err(HoaSpecError::NonFiniteValue { field: "coeffs" });
        }
        sum += value * value;
    }
    Ok(flush_denormal(sum))
}

pub fn verify_rotation_energy_preservation(
    order: HoaOrder,
    coeffs: &[f64],
    rotation: HoaRotationMatrix,
    tolerance: f64,
) -> Result<f64, HoaSpecError> {
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(HoaSpecError::NegativeTolerance { tolerance });
    }
    let before = hoa_energy(order, coeffs)?;
    let count = order.channel_count();
    let mut rotated = [0.0_f64; MAX_HOA_CHANNELS];
    rotation.apply(order, coeffs, &mut rotated[..count])?;
    let after = hoa_energy(order, &rotated[..count])?;
    let drift = (after - before).abs();
    if drift > tolerance {
        return Err(HoaSpecError::EnergyDriftExceeded { drift, tolerance });
    }
    Ok(flush_denormal(drift))
}

fn det_3x3(m: [[f64; 3]; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

fn max_ortho_err_3(m: [[f64; 3]; 3]) -> f64 {
    let mut max_err = 0.0_f64;
    for i in 0..3 {
        for j in 0..3 {
            let mut dot = 0.0_f64;
            for row in m {
                dot += row[i] * row[j];
            }
            let target = if i == j { 1.0 } else { 0.0 };
            max_err = max_err.max((dot - target).abs());
        }
    }
    max_err
}

fn max_ortho_err_5(m: [[f64; 5]; 5]) -> f64 {
    let mut max_err = 0.0_f64;
    for i in 0..5 {
        for j in 0..5 {
            let mut dot = 0.0_f64;
            for row in m {
                dot += row[i] * row[j];
            }
            let target = if i == j { 1.0 } else { 0.0 };
            max_err = max_err.max((dot - target).abs());
        }
    }
    max_err
}

fn max_ortho_err_7(m: [[f64; 7]; 7]) -> f64 {
    let mut max_err = 0.0_f64;
    for i in 0..7 {
        for j in 0..7 {
            let mut dot = 0.0_f64;
            for row in m {
                dot += row[i] * row[j];
            }
            let target = if i == j { 1.0 } else { 0.0 };
            max_err = max_err.max((dot - target).abs());
        }
    }
    max_err
}

fn r1_entry(r1: &[[f64; 3]; 3], m: isize, n: isize) -> f64 {
    r1[(m + 1) as usize][(n + 1) as usize]
}

fn ivanic_ruedenberg_entry<F>(l: isize, m: isize, n: isize, r1: &[[f64; 3]; 3], prev: F) -> f64
where
    F: Fn(isize, isize) -> f64 + Copy,
{
    let d_m0 = if m == 0 { 1.0 } else { 0.0 };
    let abs_m = m.abs();
    let abs_n = n.abs();
    let denom = if abs_n == l {
        (2 * l * (2 * l - 1)) as f64
    } else {
        ((l + n) * (l - n)) as f64
    };

    let u = (((l + m) * (l - m)) as f64 / denom).sqrt();
    let v_num = (1.0 + d_m0) * ((l + abs_m - 1) * (l + abs_m)) as f64;
    let v = 0.5 * (v_num / denom).sqrt() * (1.0 - 2.0 * d_m0);
    let w_num = ((l - abs_m - 1) * (l - abs_m)) as f64;
    let w = -0.5 * (w_num / denom).sqrt() * (1.0 - d_m0);

    let p = |i: isize, a: isize, b: isize| -> f64 {
        if b == l {
            r1_entry(r1, i, 1) * prev(a, l - 1) - r1_entry(r1, i, -1) * prev(a, 1 - l)
        } else if b == -l {
            r1_entry(r1, i, 1) * prev(a, 1 - l) + r1_entry(r1, i, -1) * prev(a, l - 1)
        } else {
            r1_entry(r1, i, 0) * prev(a, b)
        }
    };

    let big_u = if u.abs() > 0.0 { p(0, m, n) } else { 0.0 };

    let big_v = if v.abs() > 0.0 {
        if m == 0 {
            p(1, 1, n) + p(-1, -1, n)
        } else if m > 0 {
            if m == 1 {
                SQRT_2 * p(1, 0, n)
            } else {
                p(1, m - 1, n) - p(-1, 1 - m, n)
            }
        } else if m == -1 {
            SQRT_2 * p(-1, 0, n)
        } else {
            p(1, m + 1, n) + p(-1, -m - 1, n)
        }
    } else {
        0.0
    };

    let big_w = if w.abs() > 0.0 {
        if m > 0 {
            p(1, m + 1, n) + p(-1, -m - 1, n)
        } else {
            p(1, m - 1, n) - p(-1, 1 - m, n)
        }
    } else {
        0.0
    };

    u * big_u + v * big_v + w * big_w
}

#[cfg(test)]
mod tests;
