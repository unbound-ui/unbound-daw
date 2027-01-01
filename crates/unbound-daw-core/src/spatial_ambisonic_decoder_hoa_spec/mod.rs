use std::collections::BTreeSet;
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const MAX_SUPPORTED_ORDER: u8 = 3;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const EPSILON: f64 = 1e-12;
const MIN_ENERGY_NORM: f64 = 1e-12;
const DODECAHEDRON_PHI: f64 = 1.618_033_988_749_895;

#[derive(Debug, Clone, PartialEq)]
pub enum HoaDecoderError {
    InvalidOrder(u8),
    InvalidAngle {
        name: &'static str,
        value: f64,
    },
    InvalidSpeakerLayout(String),
    InsufficientSpeakers {
        order: u8,
        required: usize,
        actual: usize,
    },
    InvalidChannelIndex {
        index: usize,
        max_channels: usize,
    },
    InvalidDegree {
        degree: u8,
        max_order: u8,
    },
    InvalidHarmonicOrder {
        degree: u8,
        harmonic_order: i8,
    },
    InvalidCustomWeightCount {
        expected: usize,
        actual: usize,
    },
    InvalidCustomWeightValue {
        degree: u8,
        value: f64,
    },
    InvalidSpeakerGain {
        label: String,
        value: f64,
    },
    InvalidEnergyTolerance(f64),
    EmptyDirectionSamples,
    InputLengthMismatch {
        expected: usize,
        actual: usize,
    },
    OutputLengthMismatch {
        expected: usize,
        actual: usize,
    },
    NonFiniteSample {
        index: usize,
    },
    EnergyConservationFailed {
        expected: f64,
        actual: f64,
        tolerance: f64,
    },
    MatrixDimensionMismatch {
        expected_rows: usize,
        expected_cols: usize,
        actual_rows: usize,
        actual_cols: usize,
    },
    ZeroDecoderEnergy,
}

impl HoaDecoderError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidOrder(order) => {
                format!("不支持的 Ambisonics 阶数：{order}（仅支持 1 至 {MAX_SUPPORTED_ORDER} 阶）")
            }
            Self::InvalidAngle { name, value } => {
                format!("角度参数 {name} 非法：{value}（必须为有限数值且在合法范围内）")
            }
            Self::InvalidSpeakerLayout(reason) => {
                format!("扬声器阵型非法：{reason}")
            }
            Self::InsufficientSpeakers {
                order,
                required,
                actual,
            } => {
                format!("{order} 阶球谐解码至少需要 {required} 只扬声器，当前仅提供 {actual} 只")
            }
            Self::InvalidChannelIndex {
                index,
                max_channels,
            } => {
                format!("ACN 声道索引越界：{index}（允许范围 0..{max_channels}）")
            }
            Self::InvalidDegree { degree, max_order } => {
                format!("球谐阶数 {degree} 超出最大支持阶数 {max_order}")
            }
            Self::InvalidHarmonicOrder {
                degree,
                harmonic_order,
            } => {
                format!(
                    "球谐次数 m={harmonic_order} 超出阶数 l={degree} 的有效范围 [-{degree}, {degree}]"
                )
            }
            Self::InvalidCustomWeightCount { expected, actual } => {
                format!("自定义阶权重数量不匹配：需要 {expected} 个，实际提供 {actual} 个")
            }
            Self::InvalidCustomWeightValue { degree, value } => {
                format!(
                    "第 {degree} 阶自定义权重非法：{value}（必须为有限非负数，且 0 阶必须大于 0）"
                )
            }
            Self::InvalidSpeakerGain { label, value } => {
                format!("扬声器「{label}」增益微调非法：{value}（必须为有限正数）")
            }
            Self::InvalidEnergyTolerance(value) => {
                format!("能量守恒容差非法：{value}（必须为有限非负数）")
            }
            Self::EmptyDirectionSamples => "能量守恒校验采样方向列表不能为空".to_string(),
            Self::InputLengthMismatch { expected, actual } => {
                format!("输入声道长度不匹配：需要 {expected}，实际 {actual}")
            }
            Self::OutputLengthMismatch { expected, actual } => {
                format!("输出扬声器长度不匹配：需要 {expected}，实际 {actual}")
            }
            Self::NonFiniteSample { index } => {
                format!("输入第 {index} 声道包含非有限采样值（NaN 或 Inf）")
            }
            Self::EnergyConservationFailed {
                expected,
                actual,
                tolerance,
            } => {
                format!(
                    "能量守恒校验失败：期望 {expected:.6}，实际 {actual:.6}，超出容差 {tolerance:.6}"
                )
            }
            Self::MatrixDimensionMismatch {
                expected_rows,
                expected_cols,
                actual_rows,
                actual_cols,
            } => {
                format!(
                    "解码矩阵索引越界：有效尺寸为 {expected_rows}x{expected_cols}，请求访问 {actual_rows}x{actual_cols}"
                )
            }
            Self::ZeroDecoderEnergy => "解码矩阵总能量为零，无法执行能量归一化".to_string(),
        }
    }
}

impl fmt::Display for HoaDecoderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for HoaDecoderError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmbisonicOrder {
    First = 1,
    Second = 2,
    Third = 3,
}

impl AmbisonicOrder {
    pub fn from_order(order: u8) -> Result<Self, HoaDecoderError> {
        match order {
            1 => Ok(Self::First),
            2 => Ok(Self::Second),
            3 => Ok(Self::Third),
            _ => Err(HoaDecoderError::InvalidOrder(order)),
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn channel_count(self) -> usize {
        let n = usize::from(self.as_u8()) + 1;
        n * n
    }

    pub fn degree_count(self) -> usize {
        usize::from(self.as_u8()) + 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcnIndex {
    pub acn: usize,
    pub degree: u8,
    pub harmonic_order: i8,
}

pub fn acn_to_lm(acn: usize) -> (u8, i8) {
    let mut l: usize = 0;
    while (l + 1) * (l + 1) <= acn {
        l += 1;
    }
    let m = (acn as isize) - ((l * l) as isize) - (l as isize);
    (l as u8, m as i8)
}

pub fn lm_to_acn(degree: u8, harmonic_order: i8) -> Result<usize, HoaDecoderError> {
    if degree > MAX_SUPPORTED_ORDER {
        return Err(HoaDecoderError::InvalidDegree {
            degree,
            max_order: MAX_SUPPORTED_ORDER,
        });
    }
    let l = i32::from(degree);
    let m = i32::from(harmonic_order);
    if m < -l || m > l {
        return Err(HoaDecoderError::InvalidHarmonicOrder {
            degree,
            harmonic_order,
        });
    }
    Ok((l * l + l + m) as usize)
}

pub fn list_acn_indices(order: AmbisonicOrder) -> Vec<AcnIndex> {
    let total = order.channel_count();
    let mut items = Vec::with_capacity(total);
    for acn in 0..total {
        let (degree, harmonic_order) = acn_to_lm(acn);
        items.push(AcnIndex {
            acn,
            degree,
            harmonic_order,
        });
    }
    items
}

fn factorial(n: u32) -> f64 {
    let mut acc = 1.0_f64;
    let mut k = 2_u32;
    while k <= n {
        acc *= f64::from(k);
        k += 1;
    }
    acc
}

pub fn sn3d_normalization(degree: u8, harmonic_order: i8) -> Result<f64, HoaDecoderError> {
    let _ = lm_to_acn(degree, harmonic_order)?;
    let l = u32::from(degree);
    let abs_m = u32::from(harmonic_order.unsigned_abs());
    let delta = if abs_m == 0 { 1.0 } else { 0.0 };
    let ratio = factorial(l - abs_m) / factorial(l + abs_m);
    Ok(((2.0 - delta) * ratio).sqrt())
}

fn validate_angles(azimuth_deg: f64, elevation_deg: f64) -> Result<(f64, f64), HoaDecoderError> {
    if !azimuth_deg.is_finite() || !(-360.0..=360.0).contains(&azimuth_deg) {
        return Err(HoaDecoderError::InvalidAngle {
            name: "azimuth_deg",
            value: azimuth_deg,
        });
    }
    if !elevation_deg.is_finite() || !(-90.0..=90.0).contains(&elevation_deg) {
        return Err(HoaDecoderError::InvalidAngle {
            name: "elevation_deg",
            value: elevation_deg,
        });
    }
    Ok((azimuth_deg * PI / 180.0, elevation_deg * PI / 180.0))
}

fn eval_sn3d_by_lm(degree: u8, m: i8, az_rad: f64, el_rad: f64) -> Result<f64, HoaDecoderError> {
    let _ = lm_to_acn(degree, m)?;
    let s = el_rad.sin();
    let c = el_rad.cos();
    let c2 = c * c;
    let c3 = c2 * c;
    let s2 = s * s;

    let value = match (degree, m) {
        (0, 0) => 1.0,
        (1, -1) => c * az_rad.sin(),
        (1, 0) => s,
        (1, 1) => c * az_rad.cos(),
        (2, -2) => (3.0_f64.sqrt() * 0.5) * c2 * (2.0 * az_rad).sin(),
        (2, -1) => 3.0_f64.sqrt() * s * c * az_rad.sin(),
        (2, 0) => 0.5 * (3.0 * s2 - 1.0),
        (2, 1) => 3.0_f64.sqrt() * s * c * az_rad.cos(),
        (2, 2) => (3.0_f64.sqrt() * 0.5) * c2 * (2.0 * az_rad).cos(),
        (3, -3) => (10.0_f64.sqrt() * 0.25) * c3 * (3.0 * az_rad).sin(),
        (3, -2) => (15.0_f64.sqrt() * 0.5) * s * c2 * (2.0 * az_rad).sin(),
        (3, -1) => (6.0_f64.sqrt() * 0.25) * (5.0 * s2 - 1.0) * c * az_rad.sin(),
        (3, 0) => 0.5 * s * (5.0 * s2 - 3.0),
        (3, 1) => (6.0_f64.sqrt() * 0.25) * (5.0 * s2 - 1.0) * c * az_rad.cos(),
        (3, 2) => (15.0_f64.sqrt() * 0.5) * s * c2 * (2.0 * az_rad).cos(),
        (3, 3) => (10.0_f64.sqrt() * 0.25) * c3 * (3.0 * az_rad).cos(),
        _ => {
            return Err(HoaDecoderError::InvalidHarmonicOrder {
                degree,
                harmonic_order: m,
            });
        }
    };
    Ok(value)
}

pub fn evaluate_sh_acn(
    order: AmbisonicOrder,
    acn: usize,
    azimuth_deg: f64,
    elevation_deg: f64,
) -> Result<f64, HoaDecoderError> {
    let max_channels = order.channel_count();
    if acn >= max_channels {
        return Err(HoaDecoderError::InvalidChannelIndex {
            index: acn,
            max_channels,
        });
    }
    let (az_rad, el_rad) = validate_angles(azimuth_deg, elevation_deg)?;
    let (degree, m) = acn_to_lm(acn);
    eval_sn3d_by_lm(degree, m, az_rad, el_rad)
}

pub fn evaluate_sh_vector(
    order: AmbisonicOrder,
    azimuth_deg: f64,
    elevation_deg: f64,
) -> Result<Vec<f64>, HoaDecoderError> {
    let (az_rad, el_rad) = validate_angles(azimuth_deg, elevation_deg)?;
    let total = order.channel_count();
    let mut vec = Vec::with_capacity(total);
    for acn in 0..total {
        let (degree, m) = acn_to_lm(acn);
        vec.push(eval_sn3d_by_lm(degree, m, az_rad, el_rad)?);
    }
    Ok(vec)
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerPosition {
    pub label: String,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub gain_trim: f64,
}

impl SpeakerPosition {
    pub fn new(
        label: &str,
        azimuth_deg: f64,
        elevation_deg: f64,
        gain_trim: f64,
    ) -> Result<Self, HoaDecoderError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(HoaDecoderError::InvalidSpeakerLayout(
                "扬声器标签不能为空".to_string(),
            ));
        }
        let _ = validate_angles(azimuth_deg, elevation_deg)?;
        if !gain_trim.is_finite() || gain_trim <= 0.0 {
            return Err(HoaDecoderError::InvalidSpeakerGain {
                label: trimmed.to_string(),
                value: gain_trim,
            });
        }
        Ok(Self {
            label: trimmed.to_string(),
            azimuth_deg,
            elevation_deg,
            gain_trim,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeakerLayoutPreset {
    Stereo,
    Surround51,
    Surround714,
    SphericalOctahedron,
    SphericalCube,
    SphericalIcosahedron,
    SphericalDodecahedron,
}

impl SpeakerLayoutPreset {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Stereo => "立体声 2.0",
            Self::Surround51 => "环绕声 5.1（不含 LFE）",
            Self::Surround714 => "全景声 7.1.4（不含 LFE）",
            Self::SphericalOctahedron => "球面正八面体 6 声道",
            Self::SphericalCube => "球面正六面体 8 声道",
            Self::SphericalIcosahedron => "球面正二十面体 12 声道",
            Self::SphericalDodecahedron => "球面正十二面体 20 声道",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerLayout {
    pub name: String,
    pub speakers: Vec<SpeakerPosition>,
}

fn cartesian_to_az_el(x: f64, y: f64, z: f64) -> (f64, f64) {
    let norm = (x * x + y * y + z * z).sqrt();
    let nx = x / norm;
    let ny = y / norm;
    let nz = (z / norm).clamp(-1.0, 1.0);
    let az = ny.atan2(nx) * 180.0 / PI;
    let el = nz.asin() * 180.0 / PI;
    (az, el)
}

impl SpeakerLayout {
    pub fn custom(name: &str, speakers: Vec<SpeakerPosition>) -> Result<Self, HoaDecoderError> {
        let trimmed_name = name.trim();
        if trimmed_name.is_empty() {
            return Err(HoaDecoderError::InvalidSpeakerLayout(
                "阵型名称不能为空".to_string(),
            ));
        }
        if speakers.is_empty() {
            return Err(HoaDecoderError::InvalidSpeakerLayout(
                "扬声器列表不能为空".to_string(),
            ));
        }
        let mut seen = BTreeSet::new();
        for spk in &speakers {
            let _ = validate_angles(spk.azimuth_deg, spk.elevation_deg)?;
            if !spk.gain_trim.is_finite() || spk.gain_trim <= 0.0 {
                return Err(HoaDecoderError::InvalidSpeakerGain {
                    label: spk.label.clone(),
                    value: spk.gain_trim,
                });
            }
            if !seen.insert(spk.label.clone()) {
                return Err(HoaDecoderError::InvalidSpeakerLayout(format!(
                    "存在重复扬声器标签「{}」",
                    spk.label
                )));
            }
        }
        Ok(Self {
            name: trimmed_name.to_string(),
            speakers,
        })
    }

    pub fn from_preset(preset: SpeakerLayoutPreset) -> Result<Self, HoaDecoderError> {
        let speakers = match preset {
            SpeakerLayoutPreset::Stereo => vec![
                SpeakerPosition::new("L", 30.0, 0.0, 1.0)?,
                SpeakerPosition::new("R", -30.0, 0.0, 1.0)?,
            ],
            SpeakerLayoutPreset::Surround51 => vec![
                SpeakerPosition::new("L", 30.0, 0.0, 1.0)?,
                SpeakerPosition::new("R", -30.0, 0.0, 1.0)?,
                SpeakerPosition::new("C", 0.0, 0.0, 1.0)?,
                SpeakerPosition::new("Ls", 110.0, 0.0, 1.0)?,
                SpeakerPosition::new("Rs", -110.0, 0.0, 1.0)?,
            ],
            SpeakerLayoutPreset::Surround714 => vec![
                SpeakerPosition::new("L", 30.0, 0.0, 1.0)?,
                SpeakerPosition::new("R", -30.0, 0.0, 1.0)?,
                SpeakerPosition::new("C", 0.0, 0.0, 1.0)?,
                SpeakerPosition::new("Ls", 90.0, 0.0, 1.0)?,
                SpeakerPosition::new("Rs", -90.0, 0.0, 1.0)?,
                SpeakerPosition::new("Lrs", 135.0, 0.0, 1.0)?,
                SpeakerPosition::new("Rrs", -135.0, 0.0, 1.0)?,
                SpeakerPosition::new("Ltf", 45.0, 45.0, 1.0)?,
                SpeakerPosition::new("Rtf", -45.0, 45.0, 1.0)?,
                SpeakerPosition::new("Ltr", 135.0, 45.0, 1.0)?,
                SpeakerPosition::new("Rtr", -135.0, 45.0, 1.0)?,
            ],
            SpeakerLayoutPreset::SphericalOctahedron => vec![
                SpeakerPosition::new("F", 0.0, 0.0, 1.0)?,
                SpeakerPosition::new("B", 180.0, 0.0, 1.0)?,
                SpeakerPosition::new("L", 90.0, 0.0, 1.0)?,
                SpeakerPosition::new("R", -90.0, 0.0, 1.0)?,
                SpeakerPosition::new("U", 0.0, 90.0, 1.0)?,
                SpeakerPosition::new("D", 0.0, -90.0, 1.0)?,
            ],
            SpeakerLayoutPreset::SphericalCube => {
                let el = (1.0_f64 / 3.0_f64.sqrt()).asin() * 180.0 / PI;
                vec![
                    SpeakerPosition::new("UFL", 45.0, el, 1.0)?,
                    SpeakerPosition::new("UFR", -45.0, el, 1.0)?,
                    SpeakerPosition::new("UBL", 135.0, el, 1.0)?,
                    SpeakerPosition::new("UBR", -135.0, el, 1.0)?,
                    SpeakerPosition::new("DFL", 45.0, -el, 1.0)?,
                    SpeakerPosition::new("DFR", -45.0, -el, 1.0)?,
                    SpeakerPosition::new("DBL", 135.0, -el, 1.0)?,
                    SpeakerPosition::new("DBR", -135.0, -el, 1.0)?,
                ]
            }
            SpeakerLayoutPreset::SphericalIcosahedron => {
                let p = DODECAHEDRON_PHI;
                let coords = [
                    (0.0, 1.0, p),
                    (0.0, -1.0, p),
                    (0.0, 1.0, -p),
                    (0.0, -1.0, -p),
                    (1.0, p, 0.0),
                    (-1.0, p, 0.0),
                    (1.0, -p, 0.0),
                    (-1.0, -p, 0.0),
                    (p, 0.0, 1.0),
                    (-p, 0.0, 1.0),
                    (p, 0.0, -1.0),
                    (-p, 0.0, -1.0),
                ];
                let mut list = Vec::with_capacity(coords.len());
                for (idx, (x, y, z)) in coords.into_iter().enumerate() {
                    let (az, el) = cartesian_to_az_el(x, y, z);
                    list.push(SpeakerPosition::new(&format!("ICO_{idx:02}"), az, el, 1.0)?);
                }
                list
            }
            SpeakerLayoutPreset::SphericalDodecahedron => {
                let p = DODECAHEDRON_PHI;
                let ip = 1.0 / p;
                let coords = [
                    (1.0, 1.0, 1.0),
                    (1.0, 1.0, -1.0),
                    (1.0, -1.0, 1.0),
                    (1.0, -1.0, -1.0),
                    (-1.0, 1.0, 1.0),
                    (-1.0, 1.0, -1.0),
                    (-1.0, -1.0, 1.0),
                    (-1.0, -1.0, -1.0),
                    (0.0, ip, p),
                    (0.0, ip, -p),
                    (0.0, -ip, p),
                    (0.0, -ip, -p),
                    (ip, p, 0.0),
                    (ip, -p, 0.0),
                    (-ip, p, 0.0),
                    (-ip, -p, 0.0),
                    (p, 0.0, ip),
                    (p, 0.0, -ip),
                    (-p, 0.0, ip),
                    (-p, 0.0, -ip),
                ];
                let mut list = Vec::with_capacity(coords.len());
                for (idx, (x, y, z)) in coords.into_iter().enumerate() {
                    let (az, el) = cartesian_to_az_el(x, y, z);
                    list.push(SpeakerPosition::new(&format!("DOD_{idx:02}"), az, el, 1.0)?);
                }
                list
            }
        };
        Self::custom(preset.name_zh(), speakers)
    }

    pub fn speaker_count(&self) -> usize {
        self.speakers.len()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DecoderWeighting {
    Basic,
    MaxRe,
    InPhase,
    Custom(Vec<f64>),
}

fn legendre_poly(degree: u8, x: f64) -> f64 {
    let x2 = x * x;
    match degree {
        0 => 1.0,
        1 => x,
        2 => 0.5 * (3.0 * x2 - 1.0),
        3 => 0.5 * x * (5.0 * x2 - 3.0),
        _ => 0.0,
    }
}

fn max_re_root(order: AmbisonicOrder) -> f64 {
    match order {
        AmbisonicOrder::First => (1.0_f64 / 3.0_f64).sqrt(),
        AmbisonicOrder::Second => (3.0_f64 / 5.0_f64).sqrt(),
        AmbisonicOrder::Third => ((15.0_f64 + 2.0_f64 * 30.0_f64.sqrt()) / 35.0_f64).sqrt(),
    }
}

pub fn compute_degree_weights(
    order: AmbisonicOrder,
    weighting: &DecoderWeighting,
) -> Result<Vec<f64>, HoaDecoderError> {
    let count = order.degree_count();
    let n = u32::from(order.as_u8());
    match weighting {
        DecoderWeighting::Basic => Ok(vec![1.0; count]),
        DecoderWeighting::MaxRe => {
            let root = max_re_root(order);
            let mut weights = Vec::with_capacity(count);
            for l in 0..=order.as_u8() {
                weights.push(legendre_poly(l, root));
            }
            Ok(weights)
        }
        DecoderWeighting::InPhase => {
            let num = factorial(n) * factorial(n + 1);
            let mut weights = Vec::with_capacity(count);
            for l in 0..=order.as_u8() {
                let lu = u32::from(l);
                let den = factorial(n - lu) * factorial(n + lu + 1);
                weights.push(num / den);
            }
            Ok(weights)
        }
        DecoderWeighting::Custom(values) => {
            if values.len() != count {
                return Err(HoaDecoderError::InvalidCustomWeightCount {
                    expected: count,
                    actual: values.len(),
                });
            }
            for (idx, &v) in values.iter().enumerate() {
                let degree = idx as u8;
                if !v.is_finite() || v < 0.0 || (degree == 0 && v <= 0.0) {
                    return Err(HoaDecoderError::InvalidCustomWeightValue { degree, value: v });
                }
            }
            Ok(values.clone())
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectionSample {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl DirectionSample {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, HoaDecoderError> {
        let _ = validate_angles(azimuth_deg, elevation_deg)?;
        Ok(Self {
            azimuth_deg,
            elevation_deg,
        })
    }
}

pub fn generate_fibonacci_sphere_samples(
    count: usize,
) -> Result<Vec<DirectionSample>, HoaDecoderError> {
    if count == 0 {
        return Err(HoaDecoderError::EmptyDirectionSamples);
    }
    let golden_angle = PI * (3.0 - 5.0_f64.sqrt());
    let mut samples = Vec::with_capacity(count);
    for i in 0..count {
        let t = (i as f64 + 0.5) / (count as f64);
        let z = 1.0 - 2.0 * t;
        let el = z.clamp(-1.0, 1.0).asin() * 180.0 / PI;
        let mut az = ((i as f64) * golden_angle) % (2.0 * PI);
        if az > PI {
            az -= 2.0 * PI;
        }
        let az_deg = az * 180.0 / PI;
        samples.push(DirectionSample::new(az_deg, el)?);
    }
    Ok(samples)
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnergyConservationReport {
    pub sample_count: usize,
    pub min_energy: f64,
    pub max_energy: f64,
    pub mean_energy: f64,
    pub energy_ripple_db: f64,
    pub max_deviation_from_unit: f64,
    pub tolerance: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoaDecoderMatrix {
    order: AmbisonicOrder,
    weighting: DecoderWeighting,
    degree_weights: Vec<f64>,
    layout: SpeakerLayout,
    rows: usize,
    cols: usize,
    coefficients: Vec<f64>,
    energy_normalized: bool,
}

impl HoaDecoderMatrix {
    pub fn build_sampling(
        order: AmbisonicOrder,
        layout: SpeakerLayout,
        weighting: DecoderWeighting,
        normalize_energy: bool,
    ) -> Result<Self, HoaDecoderError> {
        let speaker_count = layout.speaker_count();
        let channel_count = order.channel_count();
        let degree_weights = compute_degree_weights(order, &weighting)?;

        let mut coefficients = Vec::with_capacity(speaker_count * channel_count);
        for spk in &layout.speakers {
            let sh = evaluate_sh_vector(order, spk.azimuth_deg, spk.elevation_deg)?;
            for (acn, &y) in sh.iter().enumerate() {
                let (degree, _) = acn_to_lm(acn);
                let l_factor = (2.0 * f64::from(degree) + 1.0) / (speaker_count as f64);
                let w = degree_weights[usize::from(degree)];
                coefficients.push(y * l_factor * w * spk.gain_trim);
            }
        }

        let mut decoder = Self {
            order,
            weighting,
            degree_weights,
            layout,
            rows: speaker_count,
            cols: channel_count,
            coefficients,
            energy_normalized: false,
        };

        if normalize_energy {
            let frobenius_sq: f64 = decoder.coefficients.iter().map(|c| c * c).sum();
            if frobenius_sq <= MIN_ENERGY_NORM {
                return Err(HoaDecoderError::ZeroDecoderEnergy);
            }
            let scale = (1.0_f64 / frobenius_sq).sqrt();
            for c in &mut decoder.coefficients {
                *c *= scale;
            }
            let probe = generate_fibonacci_sphere_samples(128)?;
            let mut sum_energy = 0.0_f64;
            for dir in &probe {
                sum_energy +=
                    decoder.energy_gain_for_direction(dir.azimuth_deg, dir.elevation_deg)?;
            }
            let mean_energy = sum_energy / (probe.len() as f64);
            if mean_energy <= MIN_ENERGY_NORM {
                return Err(HoaDecoderError::ZeroDecoderEnergy);
            }
            let energy_scale = 1.0 / mean_energy.sqrt();
            for c in &mut decoder.coefficients {
                *c *= energy_scale;
            }
            decoder.energy_normalized = true;
        }

        Ok(decoder)
    }

    pub fn build_sampling_checked(
        order: AmbisonicOrder,
        layout: SpeakerLayout,
        weighting: DecoderWeighting,
        normalize_energy: bool,
    ) -> Result<Self, HoaDecoderError> {
        let required = order.channel_count();
        let actual = layout.speaker_count();
        if actual < required {
            return Err(HoaDecoderError::InsufficientSpeakers {
                order: order.as_u8(),
                required,
                actual,
            });
        }
        Self::build_sampling(order, layout, weighting, normalize_energy)
    }

    pub fn order(&self) -> AmbisonicOrder {
        self.order
    }

    pub fn weighting(&self) -> &DecoderWeighting {
        &self.weighting
    }

    pub fn degree_weights(&self) -> &[f64] {
        &self.degree_weights
    }

    pub fn layout(&self) -> &SpeakerLayout {
        &self.layout
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn is_energy_normalized(&self) -> bool {
        self.energy_normalized
    }

    pub fn coefficients(&self) -> &[f64] {
        &self.coefficients
    }

    pub fn get(&self, speaker_idx: usize, acn_idx: usize) -> Result<f64, HoaDecoderError> {
        if speaker_idx >= self.rows || acn_idx >= self.cols {
            return Err(HoaDecoderError::MatrixDimensionMismatch {
                expected_rows: self.rows,
                expected_cols: self.cols,
                actual_rows: speaker_idx.saturating_add(1),
                actual_cols: acn_idx.saturating_add(1),
            });
        }
        Ok(self.coefficients[speaker_idx * self.cols + acn_idx])
    }

    pub fn decode_frame(&self, input: &[f64], output: &mut [f64]) -> Result<(), HoaDecoderError> {
        if input.len() != self.cols {
            return Err(HoaDecoderError::InputLengthMismatch {
                expected: self.cols,
                actual: input.len(),
            });
        }
        if output.len() != self.rows {
            return Err(HoaDecoderError::OutputLengthMismatch {
                expected: self.rows,
                actual: output.len(),
            });
        }
        for (idx, &sample) in input.iter().enumerate() {
            if !sample.is_finite() {
                return Err(HoaDecoderError::NonFiniteSample { index: idx });
            }
        }
        for (row_idx, out_sample) in output.iter_mut().enumerate() {
            let start = row_idx * self.cols;
            let row_slice = &self.coefficients[start..start + self.cols];
            let mut acc = 0.0_f64;
            for (&coeff, &inp) in row_slice.iter().zip(input.iter()) {
                acc += coeff * inp;
            }
            *out_sample = acc;
        }
        Ok(())
    }

    pub fn energy_gain_for_direction(
        &self,
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<f64, HoaDecoderError> {
        let encoded = evaluate_sh_vector(self.order, azimuth_deg, elevation_deg)?;
        let mut decoded = vec![0.0_f64; self.rows];
        self.decode_frame(&encoded, &mut decoded)?;
        Ok(decoded.iter().map(|s| s * s).sum())
    }

    pub fn pressure_gain_for_direction(
        &self,
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<f64, HoaDecoderError> {
        let encoded = evaluate_sh_vector(self.order, azimuth_deg, elevation_deg)?;
        let mut decoded = vec![0.0_f64; self.rows];
        self.decode_frame(&encoded, &mut decoded)?;
        Ok(decoded.iter().sum())
    }

    pub fn evaluate_energy_conservation(
        &self,
        samples: &[DirectionSample],
        tolerance: f64,
    ) -> Result<EnergyConservationReport, HoaDecoderError> {
        if samples.is_empty() {
            return Err(HoaDecoderError::EmptyDirectionSamples);
        }
        if !tolerance.is_finite() || tolerance < 0.0 {
            return Err(HoaDecoderError::InvalidEnergyTolerance(tolerance));
        }
        let mut min_energy = f64::INFINITY;
        let mut max_energy = f64::NEG_INFINITY;
        let mut sum_energy = 0.0_f64;
        let mut max_deviation = 0.0_f64;

        for dir in samples {
            let energy = self.energy_gain_for_direction(dir.azimuth_deg, dir.elevation_deg)?;
            if energy < min_energy {
                min_energy = energy;
            }
            if energy > max_energy {
                max_energy = energy;
            }
            sum_energy += energy;
            let dev = (energy - 1.0).abs();
            if dev > max_deviation {
                max_deviation = dev;
            }
        }

        let mean_energy = sum_energy / (samples.len() as f64);
        let energy_ripple_db = if min_energy > EPSILON && max_energy > EPSILON {
            10.0 * (max_energy / min_energy).log10()
        } else {
            f64::INFINITY
        };
        let passed = (mean_energy - 1.0).abs() <= tolerance && max_deviation <= tolerance;

        Ok(EnergyConservationReport {
            sample_count: samples.len(),
            min_energy,
            max_energy,
            mean_energy,
            energy_ripple_db,
            max_deviation_from_unit: max_deviation,
            tolerance,
            passed,
        })
    }

    pub fn assert_energy_conservation(
        &self,
        samples: &[DirectionSample],
        tolerance: f64,
    ) -> Result<EnergyConservationReport, HoaDecoderError> {
        let report = self.evaluate_energy_conservation(samples, tolerance)?;
        if !report.passed {
            return Err(HoaDecoderError::EnergyConservationFailed {
                expected: 1.0,
                actual: report.mean_energy,
                tolerance,
            });
        }
        Ok(report)
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for byte in [self.order.as_u8()] {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for dim in [self.rows as u64, self.cols as u64] {
            for byte in dim.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(FNV_PRIME);
            }
        }
        for &coeff in &self.coefficients {
            let bits = if coeff == 0.0 {
                0.0_f64.to_bits()
            } else {
                coeff.to_bits()
            };
            for byte in bits.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(FNV_PRIME);
            }
        }
        hash
    }
}

#[cfg(test)]
mod tests;
