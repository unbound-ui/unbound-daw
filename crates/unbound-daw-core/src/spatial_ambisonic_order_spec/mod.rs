#[cfg(test)]
mod tests;

use std::fmt;

pub const MAX_AMBISONIC_ORDER: usize = 3;
pub const FOA_CHANNEL_COUNT: usize = 4;
pub const SOA_CHANNEL_COUNT: usize = 9;
pub const TOA_CHANNEL_COUNT: usize = 16;
pub const MAX_AMBISONIC_CHANNELS: usize = TOA_CHANNEL_COUNT;

pub const FUMA_W_TO_SN3D_GAIN: f64 = std::f64::consts::SQRT_2;
pub const SN3D_TO_FUMA_W_GAIN: f64 = std::f64::consts::FRAC_1_SQRT_2;

pub const FUMA_ORDER2_NON_AXI_TO_SN3D_SQ: f64 = 3.0 / 4.0;
pub const FUMA_ORDER3_LM_TO_SN3D_SQ: f64 = 32.0 / 45.0;
pub const FUMA_ORDER3_NO_TO_SN3D_SQ: f64 = 5.0 / 9.0;
pub const FUMA_ORDER3_PQ_TO_SN3D_SQ: f64 = 5.0 / 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmbisonicOrder {
    First = 1,
    Second = 2,
    Third = 3,
}

impl AmbisonicOrder {
    pub const ALL: [Self; 3] = [Self::First, Self::Second, Self::Third];

    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    pub const fn as_usize(self) -> usize {
        self as usize
    }

    pub const fn from_usize(order: usize) -> Result<Self, AmbisonicSpecError> {
        match order {
            1 => Ok(Self::First),
            2 => Ok(Self::Second),
            3 => Ok(Self::Third),
            _ => Err(AmbisonicSpecError::UnsupportedOrder { order }),
        }
    }

    pub const fn channel_count(self) -> usize {
        let n = self.as_usize() + 1;
        n * n
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::First => "FOA",
            Self::Second => "SOA",
            Self::Third => "TOA",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::First => "一阶球谐（FOA，4 声道）",
            Self::Second => "二阶球谐（SOA，9 声道）",
            Self::Third => "三阶球谐（TOA，16 声道）",
        }
    }

    pub fn channel_specs(self) -> &'static [AmbisonicChannelSpec] {
        match self {
            Self::First => &AMBISONIC_CHANNEL_SPECS[..FOA_CHANNEL_COUNT],
            Self::Second => &AMBISONIC_CHANNEL_SPECS[..SOA_CHANNEL_COUNT],
            Self::Third => &AMBISONIC_CHANNEL_SPECS[..TOA_CHANNEL_COUNT],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmbisonicNormalization {
    Sn3d,
    N3d,
    Fuma,
}

impl AmbisonicNormalization {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Sn3d => "SN3D 半归一化",
            Self::N3d => "N3D 全归一化",
            Self::Fuma => "FuMa 最大归一化",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmbisonicChannelOrdering {
    Acn,
    Fuma,
}

impl AmbisonicChannelOrdering {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Acn => "ACN 声道序",
            Self::Fuma => "FuMa 声道序",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmbisonicDecodeWeighting {
    Basic,
    MaxRe,
    InPhase,
}

impl AmbisonicDecodeWeighting {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Basic => "基础等权解码",
            Self::MaxRe => "最大能量向量（Max-rE）解码",
            Self::InPhase => "同相（In-Phase）解码",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmbisonicChannelSpec {
    pub acn: usize,
    pub fuma_index: usize,
    pub order_l: usize,
    pub degree_m: isize,
    pub fuma_name: &'static str,
    pub is_azimuth_cosine: bool,
}

pub const AMBISONIC_CHANNEL_SPECS: [AmbisonicChannelSpec; TOA_CHANNEL_COUNT] = [
    AmbisonicChannelSpec {
        acn: 0,
        fuma_index: 0,
        order_l: 0,
        degree_m: 0,
        fuma_name: "W",
        is_azimuth_cosine: true,
    },
    AmbisonicChannelSpec {
        acn: 1,
        fuma_index: 2,
        order_l: 1,
        degree_m: -1,
        fuma_name: "Y",
        is_azimuth_cosine: false,
    },
    AmbisonicChannelSpec {
        acn: 2,
        fuma_index: 3,
        order_l: 1,
        degree_m: 0,
        fuma_name: "Z",
        is_azimuth_cosine: true,
    },
    AmbisonicChannelSpec {
        acn: 3,
        fuma_index: 1,
        order_l: 1,
        degree_m: 1,
        fuma_name: "X",
        is_azimuth_cosine: true,
    },
    AmbisonicChannelSpec {
        acn: 4,
        fuma_index: 8,
        order_l: 2,
        degree_m: -2,
        fuma_name: "V",
        is_azimuth_cosine: false,
    },
    AmbisonicChannelSpec {
        acn: 5,
        fuma_index: 6,
        order_l: 2,
        degree_m: -1,
        fuma_name: "T",
        is_azimuth_cosine: false,
    },
    AmbisonicChannelSpec {
        acn: 6,
        fuma_index: 4,
        order_l: 2,
        degree_m: 0,
        fuma_name: "R",
        is_azimuth_cosine: true,
    },
    AmbisonicChannelSpec {
        acn: 7,
        fuma_index: 5,
        order_l: 2,
        degree_m: 1,
        fuma_name: "S",
        is_azimuth_cosine: true,
    },
    AmbisonicChannelSpec {
        acn: 8,
        fuma_index: 7,
        order_l: 2,
        degree_m: 2,
        fuma_name: "U",
        is_azimuth_cosine: true,
    },
    AmbisonicChannelSpec {
        acn: 9,
        fuma_index: 15,
        order_l: 3,
        degree_m: -3,
        fuma_name: "Q",
        is_azimuth_cosine: false,
    },
    AmbisonicChannelSpec {
        acn: 10,
        fuma_index: 13,
        order_l: 3,
        degree_m: -2,
        fuma_name: "O",
        is_azimuth_cosine: false,
    },
    AmbisonicChannelSpec {
        acn: 11,
        fuma_index: 11,
        order_l: 3,
        degree_m: -1,
        fuma_name: "M",
        is_azimuth_cosine: false,
    },
    AmbisonicChannelSpec {
        acn: 12,
        fuma_index: 9,
        order_l: 3,
        degree_m: 0,
        fuma_name: "K",
        is_azimuth_cosine: true,
    },
    AmbisonicChannelSpec {
        acn: 13,
        fuma_index: 10,
        order_l: 3,
        degree_m: 1,
        fuma_name: "L",
        is_azimuth_cosine: true,
    },
    AmbisonicChannelSpec {
        acn: 14,
        fuma_index: 12,
        order_l: 3,
        degree_m: 2,
        fuma_name: "N",
        is_azimuth_cosine: true,
    },
    AmbisonicChannelSpec {
        acn: 15,
        fuma_index: 14,
        order_l: 3,
        degree_m: 3,
        fuma_name: "P",
        is_azimuth_cosine: true,
    },
];

pub const FUMA_INDEX_TO_ACN: [usize; TOA_CHANNEL_COUNT] =
    [0, 3, 1, 2, 6, 7, 5, 8, 4, 12, 13, 11, 14, 10, 15, 9];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FumaChannelMapping {
    pub fuma_index: usize,
    pub acn_index: usize,
    pub order_l: usize,
    pub degree_m: isize,
    pub fuma_name: &'static str,
    pub fuma_to_sn3d_gain: f64,
    pub sn3d_to_fuma_gain: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AmbisonicSpecError {
    UnsupportedOrder {
        order: usize,
    },
    InvalidDegree {
        order_l: usize,
        degree_m: isize,
    },
    AcnOutOfRange {
        acn: usize,
        max_exclusive: usize,
    },
    FumaIndexOutOfRange {
        fuma_index: usize,
        max_exclusive: usize,
    },
    ChannelCountMismatch {
        expected: usize,
        actual: usize,
    },
    NonFiniteValue {
        context: &'static str,
    },
    EmptySpeakerLayout,
    MatrixLengthMismatch {
        speaker_count: usize,
        ambisonic_channels: usize,
        actual_len: usize,
    },
    InvalidThreshold {
        field: &'static str,
    },
    ZeroEnergyChannel {
        acn: usize,
    },
    ChannelEnergyOutOfRange {
        acn: usize,
    },
    EnergyImbalanceExceeded,
    GramOrthogonalityViolated {
        row_acn: usize,
        col_acn: usize,
    },
    DimensionMismatch {
        expected: usize,
        actual: usize,
    },
}

impl AmbisonicSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::UnsupportedOrder { order } => {
                format!("不支持的球谐阶数：{order}（仅支持 1/2/3 阶 FOA/SOA/TOA）")
            }
            Self::InvalidDegree { order_l, degree_m } => {
                format!(
                    "阶数 {order_l} 下的球谐度数 {degree_m} 超出合法范围 [-{order_l}, {order_l}]"
                )
            }
            Self::AcnOutOfRange { acn, max_exclusive } => {
                format!("ACN 声道索引 {acn} 越界，合法范围为 0..{max_exclusive}")
            }
            Self::FumaIndexOutOfRange {
                fuma_index,
                max_exclusive,
            } => {
                format!("FuMa 声道索引 {fuma_index} 越界，合法范围为 0..{max_exclusive}")
            }
            Self::ChannelCountMismatch { expected, actual } => {
                format!("声道数量不匹配：期望 {expected} 声道，实际 {actual} 声道")
            }
            Self::NonFiniteValue { context } => {
                format!("参数「{context}」包含非法数值（NaN 或无穷大）")
            }
            Self::EmptySpeakerLayout => "解码矩阵扬声器数量不能为 0".to_string(),
            Self::MatrixLengthMismatch {
                speaker_count,
                ambisonic_channels,
                actual_len,
            } => {
                format!(
                    "解码矩阵元素数量不匹配：期望 {speaker_count} × {ambisonic_channels}，实际 {actual_len}"
                )
            }
            Self::InvalidThreshold { field } => {
                format!("能量矩阵校验阈值「{field}」非法（必须为有限正数且上下界有序）")
            }
            Self::ZeroEnergyChannel { acn } => {
                format!("解码矩阵在 ACN 声道 {acn} 上能量为零，无法保真重建声场")
            }
            Self::ChannelEnergyOutOfRange { acn } => {
                format!("解码矩阵在 ACN 声道 {acn} 上的能量超出允许区间")
            }
            Self::EnergyImbalanceExceeded => {
                "解码矩阵各声道能量极差超出允许的均衡度上限（dB）".to_string()
            }
            Self::GramOrthogonalityViolated { row_acn, col_acn } => {
                format!("解码矩阵格拉姆矩阵非对角串扰超标：ACN {row_acn} 与 ACN {col_acn}")
            }
            Self::DimensionMismatch { expected, actual } => {
                format!("矩阵维度不匹配：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl fmt::Display for AmbisonicSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for AmbisonicSpecError {}

pub fn sanitize_f64(value: f64, context: &'static str) -> Result<f64, AmbisonicSpecError> {
    if !value.is_finite() {
        return Err(AmbisonicSpecError::NonFiniteValue { context });
    }
    if value == 0.0 { Ok(0.0) } else { Ok(value) }
}

pub fn acn_index(order_l: usize, degree_m: isize) -> Result<usize, AmbisonicSpecError> {
    if order_l > MAX_AMBISONIC_ORDER {
        return Err(AmbisonicSpecError::UnsupportedOrder { order: order_l });
    }
    let limit = isize::try_from(order_l)
        .map_err(|_| AmbisonicSpecError::UnsupportedOrder { order: order_l })?;
    if degree_m < -limit || degree_m > limit {
        return Err(AmbisonicSpecError::InvalidDegree { order_l, degree_m });
    }
    let base = order_l * order_l;
    let offset = isize::try_from(order_l)
        .and_then(|l| usize::try_from(l + degree_m))
        .map_err(|_| AmbisonicSpecError::InvalidDegree { order_l, degree_m })?;
    Ok(base + offset)
}

pub fn acn_to_order_degree(acn: usize) -> Result<(usize, isize), AmbisonicSpecError> {
    let spec = channel_spec_by_acn(acn)?;
    Ok((spec.order_l, spec.degree_m))
}

pub fn channel_spec_by_acn(acn: usize) -> Result<AmbisonicChannelSpec, AmbisonicSpecError> {
    AMBISONIC_CHANNEL_SPECS
        .get(acn)
        .copied()
        .ok_or(AmbisonicSpecError::AcnOutOfRange {
            acn,
            max_exclusive: TOA_CHANNEL_COUNT,
        })
}

pub fn channel_specs_for_order(order: AmbisonicOrder) -> &'static [AmbisonicChannelSpec] {
    order.channel_specs()
}

pub fn sn3d_to_n3d_scale(order_l: usize) -> Result<f64, AmbisonicSpecError> {
    if order_l > MAX_AMBISONIC_ORDER {
        return Err(AmbisonicSpecError::UnsupportedOrder { order: order_l });
    }
    Ok(((2 * order_l + 1) as f64).sqrt())
}

pub fn n3d_to_sn3d_scale(order_l: usize) -> Result<f64, AmbisonicSpecError> {
    let s = sn3d_to_n3d_scale(order_l)?;
    Ok(1.0 / s)
}

fn factorial_u64(n: usize) -> u64 {
    let mut acc: u64 = 1;
    let mut i: usize = 2;
    while i <= n {
        acc = acc.saturating_mul(i as u64);
        i += 1;
    }
    acc
}

pub fn real_sh_norm_factor(
    order_l: usize,
    degree_m: isize,
    normalization: AmbisonicNormalization,
) -> Result<f64, AmbisonicSpecError> {
    let acn = acn_index(order_l, degree_m)?;
    let abs_m = degree_m.unsigned_abs();
    let delta_factor = if abs_m == 0 { 1.0 } else { 2.0 };
    let num = factorial_u64(order_l - abs_m) as f64;
    let den = factorial_u64(order_l + abs_m) as f64;
    let sn3d = (delta_factor * (num / den)).sqrt();
    match normalization {
        AmbisonicNormalization::Sn3d => Ok(sn3d),
        AmbisonicNormalization::N3d => Ok(sn3d * sn3d_to_n3d_scale(order_l)?),
        AmbisonicNormalization::Fuma => Ok(sn3d * sn3d_to_fuma_gain(acn)?),
    }
}

pub fn fuma_to_sn3d_gain(acn: usize) -> Result<f64, AmbisonicSpecError> {
    let spec = channel_spec_by_acn(acn)?;
    let abs_m = spec.degree_m.unsigned_abs();
    let gain = match (spec.order_l, abs_m) {
        (0, 0) => FUMA_W_TO_SN3D_GAIN,
        (1, 0) | (1, 1) | (2, 0) | (3, 0) => 1.0,
        (2, 1) | (2, 2) => FUMA_ORDER2_NON_AXI_TO_SN3D_SQ.sqrt(),
        (3, 1) => FUMA_ORDER3_LM_TO_SN3D_SQ.sqrt(),
        (3, 2) => FUMA_ORDER3_NO_TO_SN3D_SQ.sqrt(),
        (3, 3) => FUMA_ORDER3_PQ_TO_SN3D_SQ.sqrt(),
        _ => {
            return Err(AmbisonicSpecError::InvalidDegree {
                order_l: spec.order_l,
                degree_m: spec.degree_m,
            });
        }
    };
    Ok(gain)
}

pub fn sn3d_to_fuma_gain(acn: usize) -> Result<f64, AmbisonicSpecError> {
    let g = fuma_to_sn3d_gain(acn)?;
    Ok(1.0 / g)
}

pub fn normalization_conversion_gain(
    acn: usize,
    from: AmbisonicNormalization,
    to: AmbisonicNormalization,
) -> Result<f64, AmbisonicSpecError> {
    let spec = channel_spec_by_acn(acn)?;
    if from == to {
        return Ok(1.0);
    }
    let to_sn3d = match from {
        AmbisonicNormalization::Sn3d => 1.0,
        AmbisonicNormalization::N3d => n3d_to_sn3d_scale(spec.order_l)?,
        AmbisonicNormalization::Fuma => fuma_to_sn3d_gain(acn)?,
    };
    let from_sn3d = match to {
        AmbisonicNormalization::Sn3d => 1.0,
        AmbisonicNormalization::N3d => sn3d_to_n3d_scale(spec.order_l)?,
        AmbisonicNormalization::Fuma => sn3d_to_fuma_gain(acn)?,
    };
    sanitize_f64(to_sn3d * from_sn3d, "归一化转换系数")
}

pub fn convert_signal_normalization(
    order: AmbisonicOrder,
    from: AmbisonicNormalization,
    to: AmbisonicNormalization,
    samples: &[f64],
) -> Result<Vec<f64>, AmbisonicSpecError> {
    let expected = order.channel_count();
    if samples.len() != expected {
        return Err(AmbisonicSpecError::ChannelCountMismatch {
            expected,
            actual: samples.len(),
        });
    }
    let mut out = Vec::with_capacity(expected);
    for (acn, &sample) in samples.iter().enumerate() {
        let clean = sanitize_f64(sample, "球谐声道采样")?;
        let gain = normalization_conversion_gain(acn, from, to)?;
        out.push(sanitize_f64(clean * gain, "归一化输出采样")?);
    }
    Ok(out)
}

pub fn fuma_index_to_acn(
    order: AmbisonicOrder,
    fuma_index: usize,
) -> Result<FumaChannelMapping, AmbisonicSpecError> {
    let count = order.channel_count();
    if fuma_index >= count {
        return Err(AmbisonicSpecError::FumaIndexOutOfRange {
            fuma_index,
            max_exclusive: count,
        });
    }
    let acn = FUMA_INDEX_TO_ACN[fuma_index];
    let spec = channel_spec_by_acn(acn)?;
    Ok(FumaChannelMapping {
        fuma_index,
        acn_index: acn,
        order_l: spec.order_l,
        degree_m: spec.degree_m,
        fuma_name: spec.fuma_name,
        fuma_to_sn3d_gain: fuma_to_sn3d_gain(acn)?,
        sn3d_to_fuma_gain: sn3d_to_fuma_gain(acn)?,
    })
}

pub fn acn_index_to_fuma(
    order: AmbisonicOrder,
    acn_index: usize,
) -> Result<FumaChannelMapping, AmbisonicSpecError> {
    let count = order.channel_count();
    if acn_index >= count {
        return Err(AmbisonicSpecError::AcnOutOfRange {
            acn: acn_index,
            max_exclusive: count,
        });
    }
    let spec = channel_spec_by_acn(acn_index)?;
    Ok(FumaChannelMapping {
        fuma_index: spec.fuma_index,
        acn_index,
        order_l: spec.order_l,
        degree_m: spec.degree_m,
        fuma_name: spec.fuma_name,
        fuma_to_sn3d_gain: fuma_to_sn3d_gain(acn_index)?,
        sn3d_to_fuma_gain: sn3d_to_fuma_gain(acn_index)?,
    })
}

pub fn reorder_fuma_to_acn_sn3d(
    order: AmbisonicOrder,
    fuma_samples: &[f64],
) -> Result<Vec<f64>, AmbisonicSpecError> {
    let expected = order.channel_count();
    if fuma_samples.len() != expected {
        return Err(AmbisonicSpecError::ChannelCountMismatch {
            expected,
            actual: fuma_samples.len(),
        });
    }
    let mut out = vec![0.0; expected];
    for (fuma_idx, &sample) in fuma_samples.iter().enumerate() {
        let clean = sanitize_f64(sample, "FuMa 输入采样")?;
        let mapping = fuma_index_to_acn(order, fuma_idx)?;
        out[mapping.acn_index] =
            sanitize_f64(clean * mapping.fuma_to_sn3d_gain, "ACN/SN3D 输出采样")?;
    }
    Ok(out)
}

pub fn reorder_acn_sn3d_to_fuma(
    order: AmbisonicOrder,
    acn_samples: &[f64],
) -> Result<Vec<f64>, AmbisonicSpecError> {
    let expected = order.channel_count();
    if acn_samples.len() != expected {
        return Err(AmbisonicSpecError::ChannelCountMismatch {
            expected,
            actual: acn_samples.len(),
        });
    }
    let mut out = vec![0.0; expected];
    for (acn_idx, &sample) in acn_samples.iter().enumerate() {
        let clean = sanitize_f64(sample, "ACN/SN3D 输入采样")?;
        let mapping = acn_index_to_fuma(order, acn_idx)?;
        out[mapping.fuma_index] = sanitize_f64(clean * mapping.sn3d_to_fuma_gain, "FuMa 输出采样")?;
    }
    Ok(out)
}

pub fn decode_weighting_gain(
    order: AmbisonicOrder,
    degree_l: usize,
    weighting: AmbisonicDecodeWeighting,
) -> Result<f64, AmbisonicSpecError> {
    let n = order.as_usize();
    if degree_l > n {
        return Err(AmbisonicSpecError::InvalidDegree {
            order_l: n,
            degree_m: isize::try_from(degree_l).unwrap_or(isize::MAX),
        });
    }
    match weighting {
        AmbisonicDecodeWeighting::Basic => Ok(1.0),
        AmbisonicDecodeWeighting::MaxRe => {
            let max_re_theta = 137.9_f64.to_radians() / (n as f64 + 1.51);
            let x = max_re_theta.cos();
            Ok(legendre_polynomial(degree_l, x))
        }
        AmbisonicDecodeWeighting::InPhase => {
            let n_fact = factorial_u64(n) as f64;
            let num = n_fact * n_fact;
            let den = (factorial_u64(n + degree_l) as f64) * (factorial_u64(n - degree_l) as f64);
            Ok(num / den)
        }
    }
}

fn legendre_polynomial(degree_l: usize, x: f64) -> f64 {
    match degree_l {
        0 => 1.0,
        1 => x,
        2 => 0.5 * (3.0 * x * x - 1.0),
        3 => 0.5 * x * (5.0 * x * x - 3.0),
        _ => {
            let mut p_prev = 1.0;
            let mut p_curr = x;
            let mut k = 1usize;
            while k < degree_l {
                let kf = k as f64;
                let p_next = ((2.0 * kf + 1.0) * x * p_curr - kf * p_prev) / (kf + 1.0);
                p_prev = p_curr;
                p_curr = p_next;
                k += 1;
            }
            p_curr
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecodeMatrixValidationThresholds {
    pub min_channel_energy: f64,
    pub max_channel_energy: f64,
    pub max_energy_imbalance_db: f64,
    pub max_off_diagonal_ratio: f64,
}

impl DecodeMatrixValidationThresholds {
    pub fn validate(&self) -> Result<(), AmbisonicSpecError> {
        let min_e = sanitize_f64(self.min_channel_energy, "最小声道能量")?;
        let max_e = sanitize_f64(self.max_channel_energy, "最大声道能量")?;
        let imb_db = sanitize_f64(self.max_energy_imbalance_db, "最大能量极差（dB）")?;
        let off_diag = sanitize_f64(self.max_off_diagonal_ratio, "最大非对角串扰比例")?;
        if min_e <= 0.0 || max_e < min_e {
            return Err(AmbisonicSpecError::InvalidThreshold {
                field: "最小/最大声道能量",
            });
        }
        if imb_db < 0.0 {
            return Err(AmbisonicSpecError::InvalidThreshold {
                field: "最大能量极差（dB）",
            });
        }
        if off_diag < 0.0 {
            return Err(AmbisonicSpecError::InvalidThreshold {
                field: "最大非对角串扰比例",
            });
        }
        Ok(())
    }

    pub const fn standard_energy_preserving() -> Self {
        Self {
            min_channel_energy: 0.5,
            max_channel_energy: 2.0,
            max_energy_imbalance_db: 3.0,
            max_off_diagonal_ratio: 0.05,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecodeMatrixEnergyReport {
    pub order: AmbisonicOrder,
    pub speaker_count: usize,
    pub ambisonic_channels: usize,
    pub channel_energies: Vec<f64>,
    pub speaker_energies: Vec<f64>,
    pub total_frobenius_energy: f64,
    pub min_channel_energy: f64,
    pub max_channel_energy: f64,
    pub energy_imbalance_db: f64,
    pub max_off_diagonal_ratio: f64,
    pub worst_off_diagonal_pair: Option<(usize, usize)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AmbisonicDecodeMatrix {
    order: AmbisonicOrder,
    speaker_count: usize,
    row_major_gains: Vec<f64>,
}

impl AmbisonicDecodeMatrix {
    pub fn new(
        order: AmbisonicOrder,
        speaker_count: usize,
        row_major_gains: Vec<f64>,
    ) -> Result<Self, AmbisonicSpecError> {
        if speaker_count == 0 {
            return Err(AmbisonicSpecError::EmptySpeakerLayout);
        }
        let ambisonic_channels = order.channel_count();
        let expected_len = speaker_count * ambisonic_channels;
        if row_major_gains.len() != expected_len {
            return Err(AmbisonicSpecError::MatrixLengthMismatch {
                speaker_count,
                ambisonic_channels,
                actual_len: row_major_gains.len(),
            });
        }
        let mut clean_gains = Vec::with_capacity(expected_len);
        for value in row_major_gains {
            clean_gains.push(sanitize_f64(value, "解码矩阵增益")?);
        }
        Ok(Self {
            order,
            speaker_count,
            row_major_gains: clean_gains,
        })
    }

    pub const fn order(&self) -> AmbisonicOrder {
        self.order
    }

    pub const fn speaker_count(&self) -> usize {
        self.speaker_count
    }

    pub const fn ambisonic_channels(&self) -> usize {
        self.order.channel_count()
    }

    pub fn gains(&self) -> &[f64] {
        &self.row_major_gains
    }

    pub fn gain(&self, speaker_index: usize, acn_index: usize) -> Option<f64> {
        if speaker_index >= self.speaker_count || acn_index >= self.ambisonic_channels() {
            return None;
        }
        let idx = speaker_index * self.ambisonic_channels() + acn_index;
        self.row_major_gains.get(idx).copied()
    }

    pub fn apply_weighting(
        &self,
        weighting: AmbisonicDecodeWeighting,
    ) -> Result<Self, AmbisonicSpecError> {
        let cols = self.ambisonic_channels();
        let mut weights = Vec::with_capacity(cols);
        for acn in 0..cols {
            let (l, _) = acn_to_order_degree(acn)?;
            weights.push(decode_weighting_gain(self.order, l, weighting)?);
        }
        let mut out = Vec::with_capacity(self.row_major_gains.len());
        for s in 0..self.speaker_count {
            let row_start = s * cols;
            for c in 0..cols {
                out.push(sanitize_f64(
                    self.row_major_gains[row_start + c] * weights[c],
                    "加权解码矩阵增益",
                )?);
            }
        }
        Self::new(self.order, self.speaker_count, out)
    }

    pub fn gram_matrix(&self) -> Result<Vec<f64>, AmbisonicSpecError> {
        let cols = self.ambisonic_channels();
        let mut gram = vec![0.0; cols * cols];
        for i in 0..cols {
            for j in i..cols {
                let mut acc = 0.0;
                for s in 0..self.speaker_count {
                    let row = s * cols;
                    acc += self.row_major_gains[row + i] * self.row_major_gains[row + j];
                }
                let clean = sanitize_f64(acc, "格拉姆矩阵元素")?;
                gram[i * cols + j] = clean;
                gram[j * cols + i] = clean;
            }
        }
        Ok(gram)
    }

    pub fn compute_energy_report(&self) -> Result<DecodeMatrixEnergyReport, AmbisonicSpecError> {
        let cols = self.ambisonic_channels();
        let gram = self.gram_matrix()?;
        let mut channel_energies = Vec::with_capacity(cols);
        let mut min_e = f64::INFINITY;
        let mut max_e = 0.0_f64;
        let mut total_energy = 0.0_f64;

        for c in 0..cols {
            let diag = gram[c * cols + c];
            if diag <= 0.0 {
                return Err(AmbisonicSpecError::ZeroEnergyChannel { acn: c });
            }
            channel_energies.push(diag);
            if diag < min_e {
                min_e = diag;
            }
            if diag > max_e {
                max_e = diag;
            }
            total_energy += diag;
        }

        let mut speaker_energies = Vec::with_capacity(self.speaker_count);
        for s in 0..self.speaker_count {
            let row = s * cols;
            let mut acc = 0.0;
            for c in 0..cols {
                let v = self.row_major_gains[row + c];
                acc += v * v;
            }
            speaker_energies.push(sanitize_f64(acc, "扬声器行能量")?);
        }

        let mut max_off_diag = 0.0_f64;
        let mut worst_pair = None;
        for i in 0..cols {
            for j in (i + 1)..cols {
                let denom = (channel_energies[i] * channel_energies[j]).sqrt();
                let ratio = gram[i * cols + j].abs() / denom;
                if ratio > max_off_diag {
                    max_off_diag = ratio;
                    worst_pair = Some((i, j));
                }
            }
        }

        let imbalance_db = 10.0 * (max_e / min_e).log10();

        Ok(DecodeMatrixEnergyReport {
            order: self.order,
            speaker_count: self.speaker_count,
            ambisonic_channels: cols,
            channel_energies,
            speaker_energies,
            total_frobenius_energy: sanitize_f64(total_energy, "矩阵总能量")?,
            min_channel_energy: sanitize_f64(min_e, "最小声道能量")?,
            max_channel_energy: sanitize_f64(max_e, "最大声道能量")?,
            energy_imbalance_db: sanitize_f64(imbalance_db, "能量极差（dB）")?,
            max_off_diagonal_ratio: sanitize_f64(max_off_diag, "最大非对角串扰比例")?,
            worst_off_diagonal_pair: worst_pair,
        })
    }

    pub fn validate_energy(
        &self,
        thresholds: &DecodeMatrixValidationThresholds,
    ) -> Result<DecodeMatrixEnergyReport, AmbisonicSpecError> {
        thresholds.validate()?;
        let report = self.compute_energy_report()?;

        for (acn, &energy) in report.channel_energies.iter().enumerate() {
            if energy < thresholds.min_channel_energy || energy > thresholds.max_channel_energy {
                return Err(AmbisonicSpecError::ChannelEnergyOutOfRange { acn });
            }
        }

        if report.energy_imbalance_db > thresholds.max_energy_imbalance_db {
            return Err(AmbisonicSpecError::EnergyImbalanceExceeded);
        }

        if report.max_off_diagonal_ratio > thresholds.max_off_diagonal_ratio {
            let (row_acn, col_acn) = report.worst_off_diagonal_pair.unwrap_or((0, 1));
            return Err(AmbisonicSpecError::GramOrthogonalityViolated { row_acn, col_acn });
        }

        Ok(report)
    }

    pub fn reconstruction_max_error(
        &self,
        encoder_row_major: &[f64],
    ) -> Result<f64, AmbisonicSpecError> {
        let cols = self.ambisonic_channels();
        let expected_len = cols * self.speaker_count;
        if encoder_row_major.len() != expected_len {
            return Err(AmbisonicSpecError::DimensionMismatch {
                expected: expected_len,
                actual: encoder_row_major.len(),
            });
        }
        for &v in encoder_row_major {
            sanitize_f64(v, "编码矩阵增益")?;
        }
        let mut max_err = 0.0_f64;
        for i in 0..cols {
            for j in 0..cols {
                let mut acc = 0.0;
                for s in 0..self.speaker_count {
                    let dec = self.row_major_gains[s * cols + i];
                    let enc = encoder_row_major[j * self.speaker_count + s];
                    acc += dec * enc;
                }
                let target = if i == j { 1.0 } else { 0.0 };
                let err = (acc - target).abs();
                if err > max_err {
                    max_err = err;
                }
            }
        }
        sanitize_f64(max_err, "编解码重建误差")
    }
}
