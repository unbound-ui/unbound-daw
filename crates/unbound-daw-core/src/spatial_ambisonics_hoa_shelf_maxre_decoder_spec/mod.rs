use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

const MIN_AMBISONICS_ORDER: usize = 1;
const MAX_AMBISONICS_ORDER: usize = 7;
const MIN_CROSSOVER_HZ: f64 = 20.0;
const MAX_NYQUIST_FRACTION: f64 = 0.45;
const SINGULAR_PIVOT_EPS: f64 = 1e-12;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const DEFAULT_LISTENER_RADIUS_M: f64 = 0.0875;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoaDecoderSpecError {
    InvalidOrder {
        order: usize,
    },
    UnsupportedFumaOrder {
        order: usize,
    },
    NonFiniteValue {
        field: &'static str,
    },
    InvalidSpeakerAngle {
        label: String,
        reason: &'static str,
    },
    InvalidSpeakerDistance {
        label: String,
        distance_m: String,
    },
    EmptySpeakerLabel,
    DuplicateSpeakerLabel {
        label: String,
    },
    EmptyLayoutName,
    InsufficientSpeakers {
        required: usize,
        actual: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: String,
    },
    InvalidCrossoverFrequency {
        crossover_hz: String,
        min_hz: String,
        max_hz: String,
    },
    InvalidListenerRadius {
        radius_m: String,
    },
    InvalidSpeedOfSound {
        speed_mps: String,
    },
    InvalidCustomWeights {
        expected: usize,
        actual: usize,
    },
    InvalidMatrixDimensions {
        rows: usize,
        cols: usize,
        data_len: usize,
    },
    MatrixDimensionMismatch {
        op: &'static str,
        expected: String,
        actual: String,
    },
    SingularMatrix {
        pivot_index: usize,
    },
    InvalidRegularization {
        lambda: String,
    },
    InvalidVectorLength {
        expected: usize,
        actual: usize,
    },
    RootFindingFailed {
        order: usize,
    },
    InvalidTestDirections,
    InvalidGainValue {
        field: &'static str,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for HoaDecoderSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOrder { order } => {
                write!(
                    f,
                    "球谐阶数非法：{order}，允许范围为 {MIN_AMBISONICS_ORDER} 至 {MAX_AMBISONICS_ORDER}"
                )
            }
            Self::UnsupportedFumaOrder { order } => {
                write!(f, "Furse-Malham 格式仅支持 1 至 3 阶，当前为 {order} 阶")
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段「{field}」包含非有限浮点数值（NaN 或无穷大）")
            }
            Self::InvalidSpeakerAngle { label, reason } => {
                write!(f, "扬声器「{label}」角度非法：{reason}")
            }
            Self::InvalidSpeakerDistance { label, distance_m } => {
                write!(f, "扬声器「{label}」距离非法：{distance_m} 米，必须大于 0")
            }
            Self::EmptySpeakerLabel => write!(f, "扬声器标签不能为空"),
            Self::DuplicateSpeakerLabel { label } => write!(f, "存在重复的扬声器标签：「{label}」"),
            Self::EmptyLayoutName => write!(f, "扬声器阵列名称不能为空"),
            Self::InsufficientSpeakers { required, actual } => {
                write!(
                    f,
                    "有效主扬声器数量不足：至少需要 {required} 只，当前仅 {actual} 只"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率非法：{sample_rate_hz} Hz，必须位于 8000 至 384000 Hz"
                )
            }
            Self::InvalidCrossoverFrequency {
                crossover_hz,
                min_hz,
                max_hz,
            } => {
                write!(
                    f,
                    "架式分频频率非法：{crossover_hz} Hz，允许范围为 {min_hz} 至 {max_hz} Hz"
                )
            }
            Self::InvalidListenerRadius { radius_m } => {
                write!(f, "听音半径非法：{radius_m} 米，必须位于 0.01 至 1.0 米")
            }
            Self::InvalidSpeedOfSound { speed_mps } => {
                write!(
                    f,
                    "声速参数非法：{speed_mps} 米/秒，必须位于 250 至 450 米/秒"
                )
            }
            Self::InvalidCustomWeights { expected, actual } => {
                write!(
                    f,
                    "自定义模态权重长度不匹配：期望 {expected} 项，实际 {actual} 项"
                )
            }
            Self::InvalidMatrixDimensions {
                rows,
                cols,
                data_len,
            } => {
                write!(
                    f,
                    "矩阵维度非法：{rows}×{cols} 期望 {expected} 个元素，实际为 {data_len}",
                    expected = rows.saturating_mul(*cols)
                )
            }
            Self::MatrixDimensionMismatch {
                op,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "矩阵运算「{op}」维度不匹配：期望 {expected}，实际 {actual}"
                )
            }
            Self::SingularMatrix { pivot_index } => {
                write!(f, "矩阵在第 {pivot_index} 个主元处奇异或病态，无法求逆")
            }
            Self::InvalidRegularization { lambda } => {
                write!(f, "正则化系数非法：{lambda}，必须为非负有限值")
            }
            Self::InvalidVectorLength { expected, actual } => {
                write!(f, "向量长度不匹配：期望 {expected}，实际 {actual}")
            }
            Self::RootFindingFailed { order } => {
                write!(f, "求解 {order} 阶勒让德多项式最大根失败")
            }
            Self::InvalidTestDirections => write!(f, "声学审计测试方向列表不能为空"),
            Self::InvalidGainValue { field } => {
                write!(f, "增益字段「{field}」非法，必须为正有限数值")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "解码器矩阵校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}"
                )
            }
        }
    }
}

impl std::error::Error for HoaDecoderSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AmbisonicsOrder(usize);

impl AmbisonicsOrder {
    pub fn new(order: usize) -> Result<Self, HoaDecoderSpecError> {
        if !(MIN_AMBISONICS_ORDER..=MAX_AMBISONICS_ORDER).contains(&order) {
            return Err(HoaDecoderSpecError::InvalidOrder { order });
        }
        Ok(Self(order))
    }

    pub fn get(self) -> usize {
        self.0
    }

    pub fn channel_count(self) -> usize {
        let n = self.0 + 1;
        n * n
    }

    pub fn horizontal_channel_count(self) -> usize {
        2 * self.0 + 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelOrdering {
    Acn,
    Fuma,
}

impl ChannelOrdering {
    pub fn validate_for_order(self, order: AmbisonicsOrder) -> Result<(), HoaDecoderSpecError> {
        if matches!(self, Self::Fuma) && order.get() > 3 {
            return Err(HoaDecoderSpecError::UnsupportedFumaOrder { order: order.get() });
        }
        Ok(())
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Acn => "ACN",
            Self::Fuma => "FuMa",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SphericalNormalization {
    Sn3d,
    N3d,
    FumaNorm,
}

impl SphericalNormalization {
    pub fn validate_for_order(self, order: AmbisonicsOrder) -> Result<(), HoaDecoderSpecError> {
        if matches!(self, Self::FumaNorm) && order.get() > 3 {
            return Err(HoaDecoderSpecError::UnsupportedFumaOrder { order: order.get() });
        }
        Ok(())
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sn3d => "SN3D",
            Self::N3d => "N3D",
            Self::FumaNorm => "FuMa",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecoderTopology {
    ModeMatching,
    Sampling,
    EnergyPreserving,
    DualBandVirtualAllRad,
}

impl DecoderTopology {
    pub fn label(self) -> &'static str {
        match self {
            Self::ModeMatching => "模式匹配伪逆",
            Self::Sampling => "采样转置",
            Self::EnergyPreserving => "能量保持正则化",
            Self::DualBandVirtualAllRad => "双频带虚拟全向",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum WeightingProfile {
    Basic,
    MaxRe,
    InPhase,
    Custom(Vec<f64>),
}

impl WeightingProfile {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Basic => "Basic",
            Self::MaxRe => "Max-rE",
            Self::InPhase => "In-Phase",
            Self::Custom(_) => "Custom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectionDeg {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl DirectionDeg {
    pub fn new(
        azimuth_deg: f64,
        elevation_deg: f64,
        label: &str,
    ) -> Result<Self, HoaDecoderSpecError> {
        if !azimuth_deg.is_finite() {
            return Err(HoaDecoderSpecError::InvalidSpeakerAngle {
                label: label.to_owned(),
                reason: "方位角必须为有限值",
            });
        }
        if !elevation_deg.is_finite() || !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(HoaDecoderSpecError::InvalidSpeakerAngle {
                label: label.to_owned(),
                reason: "仰角必须位于 -90 至 90 度之间",
            });
        }
        let mut az = azimuth_deg % 360.0;
        if az <= -180.0 {
            az += 360.0;
        } else if az > 180.0 {
            az -= 360.0;
        }
        Ok(Self {
            azimuth_deg: az,
            elevation_deg,
        })
    }

    pub fn to_unit_vector(self) -> [f64; 3] {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        [cos_el * az.cos(), cos_el * az.sin(), el.sin()]
    }

    pub fn angular_distance_deg(self, other: Self) -> f64 {
        let a = self.to_unit_vector();
        let b = other.to_unit_vector();
        let dot = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0);
        dot.acos().to_degrees()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerPosition {
    pub label: String,
    pub direction: DirectionDeg,
    pub distance_m: f64,
    pub is_lfe: bool,
}

impl SpeakerPosition {
    pub fn new(
        label: &str,
        azimuth_deg: f64,
        elevation_deg: f64,
        distance_m: f64,
        is_lfe: bool,
    ) -> Result<Self, HoaDecoderSpecError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(HoaDecoderSpecError::EmptySpeakerLabel);
        }
        if !distance_m.is_finite() || distance_m <= 0.0 {
            return Err(HoaDecoderSpecError::InvalidSpeakerDistance {
                label: trimmed.to_owned(),
                distance_m: format!("{distance_m:.4}"),
            });
        }
        let direction = DirectionDeg::new(azimuth_deg, elevation_deg, trimmed)?;
        Ok(Self {
            label: trimmed.to_owned(),
            direction,
            distance_m,
            is_lfe,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerLayout {
    pub name: String,
    pub speakers: Vec<SpeakerPosition>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutSphericalStats {
    pub total_speakers: usize,
    pub active_main_speakers: usize,
    pub lfe_channels: usize,
    pub centroid_vector: [f64; 3],
    pub centroid_norm: f64,
    pub min_separation_deg: f64,
    pub max_separation_deg: f64,
    pub mean_distance_m: f64,
}

impl SpeakerLayout {
    pub fn new(name: &str, speakers: Vec<SpeakerPosition>) -> Result<Self, HoaDecoderSpecError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(HoaDecoderSpecError::EmptyLayoutName);
        }
        let mut seen = BTreeSet::new();
        for spk in &speakers {
            if !seen.insert(spk.label.clone()) {
                return Err(HoaDecoderSpecError::DuplicateSpeakerLabel {
                    label: spk.label.clone(),
                });
            }
        }
        Ok(Self {
            name: trimmed.to_owned(),
            speakers,
        })
    }

    pub fn active_speakers(&self) -> Vec<&SpeakerPosition> {
        self.speakers.iter().filter(|s| !s.is_lfe).collect()
    }

    pub fn spherical_stats(&self) -> LayoutSphericalStats {
        let active = self.active_speakers();
        let active_count = active.len();
        let lfe_count = self.speakers.len().saturating_sub(active_count);
        if active_count == 0 {
            return LayoutSphericalStats {
                total_speakers: self.speakers.len(),
                active_main_speakers: 0,
                lfe_channels: lfe_count,
                centroid_vector: [0.0, 0.0, 0.0],
                centroid_norm: 0.0,
                min_separation_deg: 0.0,
                max_separation_deg: 0.0,
                mean_distance_m: 0.0,
            };
        }
        let mut sum = [0.0; 3];
        let mut dist_sum = 0.0;
        for spk in &active {
            let v = spk.direction.to_unit_vector();
            sum[0] += v[0];
            sum[1] += v[1];
            sum[2] += v[2];
            dist_sum += spk.distance_m;
        }
        let inv = 1.0 / active_count as f64;
        let centroid = [sum[0] * inv, sum[1] * inv, sum[2] * inv];
        let norm =
            (centroid[0] * centroid[0] + centroid[1] * centroid[1] + centroid[2] * centroid[2])
                .sqrt();
        let mut min_sep = f64::MAX;
        let mut max_sep = 0.0_f64;
        for i in 0..active_count {
            for j in (i + 1)..active_count {
                let d = active[i]
                    .direction
                    .angular_distance_deg(active[j].direction);
                if d < min_sep {
                    min_sep = d;
                }
                if d > max_sep {
                    max_sep = d;
                }
            }
        }
        if active_count < 2 {
            min_sep = 0.0;
        }
        LayoutSphericalStats {
            total_speakers: self.speakers.len(),
            active_main_speakers: active_count,
            lfe_channels: lfe_count,
            centroid_vector: centroid,
            centroid_norm: norm,
            min_separation_deg: min_sep,
            max_separation_deg: max_sep,
            mean_distance_m: dist_sum * inv,
        }
    }
}

pub fn preset_quad_layout() -> Result<SpeakerLayout, HoaDecoderSpecError> {
    SpeakerLayout::new(
        "Quad-4.0",
        vec![
            SpeakerPosition::new("FL", 45.0, 0.0, 2.0, false)?,
            SpeakerPosition::new("RL", 135.0, 0.0, 2.0, false)?,
            SpeakerPosition::new("RR", -135.0, 0.0, 2.0, false)?,
            SpeakerPosition::new("FR", -45.0, 0.0, 2.0, false)?,
        ],
    )
}

pub fn preset_cube_layout() -> Result<SpeakerLayout, HoaDecoderSpecError> {
    let el = (1.0_f64 / 3.0_f64.sqrt()).asin().to_degrees();
    SpeakerLayout::new(
        "Cube-8.0",
        vec![
            SpeakerPosition::new("UFL", 45.0, el, 2.0, false)?,
            SpeakerPosition::new("URL", 135.0, el, 2.0, false)?,
            SpeakerPosition::new("URR", -135.0, el, 2.0, false)?,
            SpeakerPosition::new("UFR", -45.0, el, 2.0, false)?,
            SpeakerPosition::new("LFL", 45.0, -el, 2.0, false)?,
            SpeakerPosition::new("LRL", 135.0, -el, 2.0, false)?,
            SpeakerPosition::new("LRR", -135.0, -el, 2.0, false)?,
            SpeakerPosition::new("LFR", -45.0, -el, 2.0, false)?,
        ],
    )
}

pub fn preset_5_1_layout() -> Result<SpeakerLayout, HoaDecoderSpecError> {
    SpeakerLayout::new(
        "Surround-5.1",
        vec![
            SpeakerPosition::new("C", 0.0, 0.0, 2.0, false)?,
            SpeakerPosition::new("L", 30.0, 0.0, 2.0, false)?,
            SpeakerPosition::new("R", -30.0, 0.0, 2.0, false)?,
            SpeakerPosition::new("LS", 110.0, 0.0, 2.0, false)?,
            SpeakerPosition::new("RS", -110.0, 0.0, 2.0, false)?,
            SpeakerPosition::new("LFE", 0.0, -10.0, 2.0, true)?,
        ],
    )
}

pub fn preset_7_1_4_layout() -> Result<SpeakerLayout, HoaDecoderSpecError> {
    SpeakerLayout::new(
        "Atmos-7.1.4",
        vec![
            SpeakerPosition::new("C", 0.0, 0.0, 2.2, false)?,
            SpeakerPosition::new("L", 30.0, 0.0, 2.2, false)?,
            SpeakerPosition::new("R", -30.0, 0.0, 2.2, false)?,
            SpeakerPosition::new("LS", 90.0, 0.0, 2.2, false)?,
            SpeakerPosition::new("RS", -90.0, 0.0, 2.2, false)?,
            SpeakerPosition::new("LB", 140.0, 0.0, 2.2, false)?,
            SpeakerPosition::new("RB", -140.0, 0.0, 2.2, false)?,
            SpeakerPosition::new("TFL", 45.0, 45.0, 2.4, false)?,
            SpeakerPosition::new("TFR", -45.0, 45.0, 2.4, false)?,
            SpeakerPosition::new("TRL", 135.0, 45.0, 2.4, false)?,
            SpeakerPosition::new("TRR", -135.0, 45.0, 2.4, false)?,
            SpeakerPosition::new("LFE", 0.0, -10.0, 2.2, true)?,
        ],
    )
}

pub fn preset_octahedron_layout() -> Result<SpeakerLayout, HoaDecoderSpecError> {
    SpeakerLayout::new(
        "Octahedron-6.0",
        vec![
            SpeakerPosition::new("F", 0.0, 0.0, 2.0, false)?,
            SpeakerPosition::new("B", 180.0, 0.0, 2.0, false)?,
            SpeakerPosition::new("L", 90.0, 0.0, 2.0, false)?,
            SpeakerPosition::new("R", -90.0, 0.0, 2.0, false)?,
            SpeakerPosition::new("T", 0.0, 90.0, 2.0, false)?,
            SpeakerPosition::new("D", 0.0, -90.0, 2.0, false)?,
        ],
    )
}

pub fn preset_dodecahedron_layout() -> Result<SpeakerLayout, HoaDecoderSpecError> {
    let phi = (1.0 + 5.0_f64.sqrt()) * 0.5;
    let inv_phi = 1.0 / phi;
    let raw = [
        (1.0, 1.0, 1.0),
        (1.0, 1.0, -1.0),
        (1.0, -1.0, 1.0),
        (1.0, -1.0, -1.0),
        (-1.0, 1.0, 1.0),
        (-1.0, 1.0, -1.0),
        (-1.0, -1.0, 1.0),
        (-1.0, -1.0, -1.0),
        (0.0, inv_phi, phi),
        (0.0, inv_phi, -phi),
        (0.0, -inv_phi, phi),
        (0.0, -inv_phi, -phi),
        (inv_phi, phi, 0.0),
        (inv_phi, -phi, 0.0),
        (-inv_phi, phi, 0.0),
        (-inv_phi, -phi, 0.0),
        (phi, 0.0, inv_phi),
        (phi, 0.0, -inv_phi),
        (-phi, 0.0, inv_phi),
        (-phi, 0.0, -inv_phi),
    ];
    let mut speakers = Vec::with_capacity(raw.len());
    for (idx, (x, y, z)) in raw.iter().enumerate() {
        let r = (x * x + y * y + z * z).sqrt();
        let el = (z / r).clamp(-1.0, 1.0).asin().to_degrees();
        let az = y.atan2(*x).to_degrees();
        speakers.push(SpeakerPosition::new(
            &format!("D{:02}", idx + 1),
            az,
            el,
            2.5,
            false,
        )?);
    }
    SpeakerLayout::new("Dodecahedron-20.0", speakers)
}

fn factorial_f64(n: usize) -> f64 {
    let mut acc = 1.0_f64;
    for i in 2..=n {
        acc *= i as f64;
    }
    acc
}

fn double_factorial_odd(m: usize) -> f64 {
    let mut acc = 1.0_f64;
    let mut k = 1usize;
    while k <= m {
        acc *= (2 * k - 1) as f64;
        k += 1;
    }
    acc
}

pub fn associated_legendre(l: usize, m_abs: usize, x: f64) -> f64 {
    if m_abs > l {
        return 0.0;
    }
    let somx2 = (1.0 - x * x).max(0.0).sqrt();
    let mut pmm = 1.0_f64;
    if m_abs > 0 {
        pmm = double_factorial_odd(m_abs) * somx2.powi(m_abs as i32);
    }
    if l == m_abs {
        return pmm;
    }
    let mut pmmp1 = x * (2 * m_abs + 1) as f64 * pmm;
    if l == m_abs + 1 {
        return pmmp1;
    }
    let mut pll = 0.0_f64;
    for ll in (m_abs + 2)..=l {
        pll =
            ((2 * ll - 1) as f64 * x * pmmp1 - (ll + m_abs - 1) as f64 * pmm) / (ll - m_abs) as f64;
        pmm = pmmp1;
        pmmp1 = pll;
    }
    pll
}

pub fn legendre_poly_and_deriv(degree: usize, x: f64) -> (f64, f64) {
    if degree == 0 {
        return (1.0, 0.0);
    }
    if degree == 1 {
        return (x, 1.0);
    }
    let mut p_prev = 1.0_f64;
    let mut p_curr = x;
    for n in 2..=degree {
        let p_next = ((2 * n - 1) as f64 * x * p_curr - (n - 1) as f64 * p_prev) / n as f64;
        p_prev = p_curr;
        p_curr = p_next;
    }
    let denom = x * x - 1.0;
    let deriv = if denom.abs() < 1e-14 {
        0.5 * (degree * (degree + 1)) as f64
            * if x >= 0.0 {
                1.0
            } else {
                -1.0_f64.powi((degree + 1) as i32)
            }
    } else {
        (degree as f64) * (x * p_curr - p_prev) / denom
    };
    (p_curr, deriv)
}

pub fn sn3d_norm_factor(l: usize, m_abs: usize) -> f64 {
    let delta = if m_abs == 0 { 1.0 } else { 2.0 };
    let num = factorial_f64(l.saturating_sub(m_abs));
    let den = factorial_f64(l + m_abs);
    (delta * num / den).sqrt()
}

pub fn convert_norm_factor(
    degree: usize,
    from: SphericalNormalization,
    to: SphericalNormalization,
) -> Result<f64, HoaDecoderSpecError> {
    if from == to {
        return Ok(1.0);
    }
    let from_to_sn3d = match from {
        SphericalNormalization::Sn3d => 1.0,
        SphericalNormalization::N3d => 1.0 / ((2 * degree + 1) as f64).sqrt(),
        SphericalNormalization::FumaNorm => match degree {
            0 => 2.0_f64.sqrt(),
            1..=3 => 1.0,
            _ => return Err(HoaDecoderSpecError::UnsupportedFumaOrder { order: degree }),
        },
    };
    let sn3d_to_target = match to {
        SphericalNormalization::Sn3d => 1.0,
        SphericalNormalization::N3d => ((2 * degree + 1) as f64).sqrt(),
        SphericalNormalization::FumaNorm => match degree {
            0 => 1.0 / 2.0_f64.sqrt(),
            1..=3 => 1.0,
            _ => return Err(HoaDecoderSpecError::UnsupportedFumaOrder { order: degree }),
        },
    };
    Ok(from_to_sn3d * sn3d_to_target)
}

pub fn evaluate_sh_basis(
    order: AmbisonicsOrder,
    norm: SphericalNormalization,
    direction: DirectionDeg,
) -> Result<Vec<f64>, HoaDecoderSpecError> {
    norm.validate_for_order(order)?;
    let az = direction.azimuth_deg.to_radians();
    let el = direction.elevation_deg.to_radians();
    let sin_el = el.sin();
    let mut out = Vec::with_capacity(order.channel_count());
    for l in 0..=order.get() {
        let norm_scale = convert_norm_factor(l, SphericalNormalization::Sn3d, norm)?;
        for m in -(l as isize)..=(l as isize) {
            let m_abs = m.unsigned_abs();
            let p = associated_legendre(l, m_abs, sin_el);
            let sn = sn3d_norm_factor(l, m_abs);
            let trig = if m > 0 {
                (m_abs as f64 * az).cos()
            } else if m < 0 {
                (m_abs as f64 * az).sin()
            } else {
                1.0
            };
            out.push(norm_scale * sn * p * trig);
        }
    }
    Ok(out)
}

pub fn largest_legendre_root(degree: usize) -> Result<f64, HoaDecoderSpecError> {
    if degree == 0 {
        return Err(HoaDecoderSpecError::RootFindingFailed { order: 0 });
    }
    if degree == 1 {
        return Ok(0.0);
    }
    let steps = 2048usize;
    let mut hi = 1.0_f64;
    let (mut f_hi, _) = legendre_poly_and_deriv(degree, hi);
    for i in 1..=steps {
        let lo = 1.0 - 2.0 * (i as f64 / steps as f64);
        let (f_lo, _) = legendre_poly_and_deriv(degree, lo);
        if f_hi == 0.0 {
            return Ok(hi);
        }
        if f_lo * f_hi <= 0.0 {
            let mut a = lo;
            let mut b = hi;
            let mut fa = f_lo;
            for _ in 0..96 {
                let mid = 0.5 * (a + b);
                let (fm, _) = legendre_poly_and_deriv(degree, mid);
                if fm.abs() < 1e-14 || (b - a).abs() < 1e-14 {
                    return Ok(mid);
                }
                if fa * fm <= 0.0 {
                    b = mid;
                } else {
                    a = mid;
                    fa = fm;
                }
            }
            return Ok(0.5 * (a + b));
        }
        hi = lo;
        f_hi = f_lo;
    }
    Err(HoaDecoderSpecError::RootFindingFailed { order: degree })
}

pub fn max_re_degree_weights(order: AmbisonicsOrder) -> Result<Vec<f64>, HoaDecoderSpecError> {
    let n = order.get();
    let x0 = largest_legendre_root(n + 1)?;
    let mut weights = Vec::with_capacity(n + 1);
    for l in 0..=n {
        let (p, _) = legendre_poly_and_deriv(l, x0);
        weights.push(p);
    }
    Ok(weights)
}

pub fn max_re_approx_weight(order: AmbisonicsOrder, degree: usize) -> f64 {
    let angle_deg = 137.9 * (degree as f64) / (order.get() as f64 + 1.51);
    angle_deg.to_radians().cos()
}

pub fn in_phase_degree_weights(order: AmbisonicsOrder) -> Vec<f64> {
    let n = order.get();
    let n_fact = factorial_f64(n);
    let mut weights = Vec::with_capacity(n + 1);
    for l in 0..=n {
        let num = n_fact * n_fact * (n + 1) as f64;
        let den = factorial_f64(n + l + 1) * factorial_f64(n - l);
        weights.push(num / den);
    }
    weights
}

pub fn compute_modal_weights(
    order: AmbisonicsOrder,
    profile: &WeightingProfile,
) -> Result<Vec<f64>, HoaDecoderSpecError> {
    let degree_weights = match profile {
        WeightingProfile::Basic => vec![1.0; order.get() + 1],
        WeightingProfile::MaxRe => max_re_degree_weights(order)?,
        WeightingProfile::InPhase => in_phase_degree_weights(order),
        WeightingProfile::Custom(vals) => {
            if vals.len() != order.get() + 1 {
                return Err(HoaDecoderSpecError::InvalidCustomWeights {
                    expected: order.get() + 1,
                    actual: vals.len(),
                });
            }
            for v in vals {
                if !v.is_finite() {
                    return Err(HoaDecoderSpecError::NonFiniteValue {
                        field: "custom_modal_weights",
                    });
                }
            }
            vals.clone()
        }
    };
    let mut per_channel = Vec::with_capacity(order.channel_count());
    for (l, &w) in degree_weights.iter().enumerate() {
        for _ in -(l as isize)..=(l as isize) {
            per_channel.push(w);
        }
    }
    Ok(per_channel)
}

pub fn energy_compensation_gain(
    order: AmbisonicsOrder,
    degree_weights: &[f64],
) -> Result<f64, HoaDecoderSpecError> {
    let n = order.get();
    if degree_weights.len() != n + 1 {
        return Err(HoaDecoderSpecError::InvalidCustomWeights {
            expected: n + 1,
            actual: degree_weights.len(),
        });
    }
    let mut ref_energy = 0.0_f64;
    let mut weighted_energy = 0.0_f64;
    for (l, &w) in degree_weights.iter().enumerate() {
        let deg_factor = (2 * l + 1) as f64;
        ref_energy += deg_factor;
        weighted_energy += deg_factor * w * w;
    }
    if !weighted_energy.is_finite() || weighted_energy <= 1e-12 {
        return Err(HoaDecoderSpecError::InvalidGainValue {
            field: "energy_compensation_gain",
        });
    }
    Ok((ref_energy / weighted_energy).sqrt())
}

pub fn recommended_shelf_crossover_hz(
    order: AmbisonicsOrder,
    listener_radius_m: f64,
    speed_of_sound_mps: f64,
) -> Result<f64, HoaDecoderSpecError> {
    if !listener_radius_m.is_finite() || !(0.01..=1.0).contains(&listener_radius_m) {
        return Err(HoaDecoderSpecError::InvalidListenerRadius {
            radius_m: format!("{listener_radius_m:.4}"),
        });
    }
    if !speed_of_sound_mps.is_finite() || !(250.0..=450.0).contains(&speed_of_sound_mps) {
        return Err(HoaDecoderSpecError::InvalidSpeedOfSound {
            speed_mps: format!("{speed_of_sound_mps:.2}"),
        });
    }
    let fc = (order.get() as f64 * speed_of_sound_mps) / (2.0 * PI * listener_radius_m);
    Ok(fc)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShelfCrossoverSpec {
    pub order: AmbisonicsOrder,
    pub sample_rate_hz: f64,
    pub normalization: SphericalNormalization,
    pub ordering: ChannelOrdering,
    pub low_freq_profile: WeightingProfile,
    pub high_freq_profile: WeightingProfile,
    pub crossover_hz: f64,
    pub listener_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub phase_matched_lr4: bool,
    pub near_field_compensation: bool,
}

impl ShelfCrossoverSpec {
    pub fn default_for_order(
        order: AmbisonicsOrder,
        sample_rate_hz: f64,
    ) -> Result<Self, HoaDecoderSpecError> {
        let max_hz = sample_rate_hz * MAX_NYQUIST_FRACTION;
        let rec_hz = recommended_shelf_crossover_hz(
            order,
            DEFAULT_LISTENER_RADIUS_M,
            DEFAULT_SPEED_OF_SOUND_MPS,
        )?
        .clamp(MIN_CROSSOVER_HZ, max_hz);
        Self::new(
            order,
            sample_rate_hz,
            SphericalNormalization::Sn3d,
            ChannelOrdering::Acn,
            WeightingProfile::Basic,
            WeightingProfile::MaxRe,
            rec_hz,
            DEFAULT_LISTENER_RADIUS_M,
            DEFAULT_SPEED_OF_SOUND_MPS,
            true,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        order: AmbisonicsOrder,
        sample_rate_hz: f64,
        normalization: SphericalNormalization,
        ordering: ChannelOrdering,
        low_freq_profile: WeightingProfile,
        high_freq_profile: WeightingProfile,
        crossover_hz: f64,
        listener_radius_m: f64,
        speed_of_sound_mps: f64,
        phase_matched_lr4: bool,
        near_field_compensation: bool,
    ) -> Result<Self, HoaDecoderSpecError> {
        normalization.validate_for_order(order)?;
        ordering.validate_for_order(order)?;
        if !sample_rate_hz.is_finite() || !(8000.0..=384_000.0).contains(&sample_rate_hz) {
            return Err(HoaDecoderSpecError::InvalidSampleRate {
                sample_rate_hz: format!("{sample_rate_hz:.1}"),
            });
        }
        let max_hz = sample_rate_hz * MAX_NYQUIST_FRACTION;
        if !crossover_hz.is_finite() || crossover_hz < MIN_CROSSOVER_HZ || crossover_hz > max_hz {
            return Err(HoaDecoderSpecError::InvalidCrossoverFrequency {
                crossover_hz: format!("{crossover_hz:.2}"),
                min_hz: format!("{MIN_CROSSOVER_HZ:.1}"),
                max_hz: format!("{max_hz:.1}"),
            });
        }
        if !listener_radius_m.is_finite() || !(0.01..=1.0).contains(&listener_radius_m) {
            return Err(HoaDecoderSpecError::InvalidListenerRadius {
                radius_m: format!("{listener_radius_m:.4}"),
            });
        }
        if !speed_of_sound_mps.is_finite() || !(250.0..=450.0).contains(&speed_of_sound_mps) {
            return Err(HoaDecoderSpecError::InvalidSpeedOfSound {
                speed_mps: format!("{speed_of_sound_mps:.2}"),
            });
        }
        Ok(Self {
            order,
            sample_rate_hz,
            normalization,
            ordering,
            low_freq_profile,
            high_freq_profile,
            crossover_hz,
            listener_radius_m,
            speed_of_sound_mps,
            phase_matched_lr4,
            near_field_compensation,
        })
    }

    pub fn lr4_band_magnitudes(&self, freq_hz: f64) -> (f64, f64) {
        let ratio = (freq_hz.max(0.0)) / self.crossover_hz;
        let r4 = ratio.powi(4);
        let denom = 1.0 + r4;
        let lp = 1.0 / denom;
        let hp = r4 / denom;
        (lp, hp)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Matrix {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<f64>,
}

impl Matrix {
    pub fn new(rows: usize, cols: usize, data: Vec<f64>) -> Result<Self, HoaDecoderSpecError> {
        let expected = rows.saturating_mul(cols);
        if data.len() != expected || rows == 0 || cols == 0 {
            return Err(HoaDecoderSpecError::InvalidMatrixDimensions {
                rows,
                cols,
                data_len: data.len(),
            });
        }
        for &v in &data {
            if !v.is_finite() {
                return Err(HoaDecoderSpecError::NonFiniteValue {
                    field: "matrix_element",
                });
            }
        }
        Ok(Self { rows, cols, data })
    }

    pub fn zeros(rows: usize, cols: usize) -> Result<Self, HoaDecoderSpecError> {
        if rows == 0 || cols == 0 {
            return Err(HoaDecoderSpecError::InvalidMatrixDimensions {
                rows,
                cols,
                data_len: 0,
            });
        }
        Ok(Self {
            rows,
            cols,
            data: vec![0.0; rows * cols],
        })
    }

    pub fn identity(n: usize) -> Result<Self, HoaDecoderSpecError> {
        let mut m = Self::zeros(n, n)?;
        for i in 0..n {
            m.set(i, i, 1.0);
        }
        Ok(m)
    }

    pub fn get(&self, r: usize, c: usize) -> f64 {
        self.data[r * self.cols + c]
    }

    pub fn set(&mut self, r: usize, c: usize, value: f64) {
        self.data[r * self.cols + c] = value;
    }

    pub fn transpose(&self) -> Self {
        let mut data = vec![0.0; self.rows * self.cols];
        for r in 0..self.rows {
            for c in 0..self.cols {
                data[c * self.rows + r] = self.get(r, c);
            }
        }
        Self {
            rows: self.cols,
            cols: self.rows,
            data,
        }
    }

    pub fn multiply(&self, rhs: &Self) -> Result<Self, HoaDecoderSpecError> {
        if self.cols != rhs.rows {
            return Err(HoaDecoderSpecError::MatrixDimensionMismatch {
                op: "multiply",
                expected: format!("{}×{} 与 {}×*", self.rows, self.cols, self.cols),
                actual: format!("{}×{} 与 {}×{}", self.rows, self.cols, rhs.rows, rhs.cols),
            });
        }
        let mut out = Self::zeros(self.rows, rhs.cols)?;
        for r in 0..self.rows {
            for k in 0..self.cols {
                let a = self.get(r, k);
                for c in 0..rhs.cols {
                    let cur = out.get(r, c);
                    out.set(r, c, cur + a * rhs.get(k, c));
                }
            }
        }
        Ok(out)
    }

    pub fn multiply_vec(&self, vec: &[f64]) -> Result<Vec<f64>, HoaDecoderSpecError> {
        if self.cols != vec.len() {
            return Err(HoaDecoderSpecError::InvalidVectorLength {
                expected: self.cols,
                actual: vec.len(),
            });
        }
        let mut out = vec![0.0; self.rows];
        for (r, slot) in out.iter_mut().enumerate() {
            let mut acc = 0.0_f64;
            for (c, &v) in vec.iter().enumerate() {
                acc += self.get(r, c) * v;
            }
            *slot = acc;
        }
        Ok(out)
    }

    pub fn scale_cols(&self, col_weights: &[f64]) -> Result<Self, HoaDecoderSpecError> {
        if self.cols != col_weights.len() {
            return Err(HoaDecoderSpecError::InvalidVectorLength {
                expected: self.cols,
                actual: col_weights.len(),
            });
        }
        let mut out = self.clone();
        for r in 0..self.rows {
            for (c, &w) in col_weights.iter().enumerate() {
                out.set(r, c, self.get(r, c) * w);
            }
        }
        Ok(out)
    }

    pub fn scale_all(&self, gain: f64) -> Result<Self, HoaDecoderSpecError> {
        if !gain.is_finite() {
            return Err(HoaDecoderSpecError::InvalidGainValue { field: "scale_all" });
        }
        let data = self.data.iter().map(|v| v * gain).collect();
        Ok(Self {
            rows: self.rows,
            cols: self.cols,
            data,
        })
    }

    pub fn frobenius_norm(&self) -> f64 {
        self.data.iter().map(|v| v * v).sum::<f64>().sqrt()
    }

    pub fn invert_square(&self) -> Result<Self, HoaDecoderSpecError> {
        if self.rows != self.cols {
            return Err(HoaDecoderSpecError::MatrixDimensionMismatch {
                op: "invert_square",
                expected: "方阵".to_owned(),
                actual: format!("{}×{}", self.rows, self.cols),
            });
        }
        let n = self.rows;
        let mut a = self.clone();
        let mut inv = Self::identity(n)?;
        for col in 0..n {
            let mut pivot_row = col;
            let mut pivot_abs = a.get(col, col).abs();
            for r in (col + 1)..n {
                let v = a.get(r, col).abs();
                if v > pivot_abs {
                    pivot_abs = v;
                    pivot_row = r;
                }
            }
            if pivot_abs < SINGULAR_PIVOT_EPS || !pivot_abs.is_finite() {
                return Err(HoaDecoderSpecError::SingularMatrix { pivot_index: col });
            }
            if pivot_row != col {
                for c in 0..n {
                    let t = a.get(col, c);
                    a.set(col, c, a.get(pivot_row, c));
                    a.set(pivot_row, c, t);
                    let ti = inv.get(col, c);
                    inv.set(col, c, inv.get(pivot_row, c));
                    inv.set(pivot_row, c, ti);
                }
            }
            let diag = a.get(col, col);
            let inv_diag = 1.0 / diag;
            for c in 0..n {
                a.set(col, c, a.get(col, c) * inv_diag);
                inv.set(col, c, inv.get(col, c) * inv_diag);
            }
            for r in 0..n {
                if r == col {
                    continue;
                }
                let factor = a.get(r, col);
                if factor == 0.0 {
                    continue;
                }
                for c in 0..n {
                    let av = a.get(r, c) - factor * a.get(col, c);
                    let iv = inv.get(r, c) - factor * inv.get(col, c);
                    a.set(r, c, av);
                    inv.set(r, c, iv);
                }
            }
        }
        Ok(inv)
    }

    pub fn pseudoinverse_regularized(&self, lambda: f64) -> Result<Self, HoaDecoderSpecError> {
        if !lambda.is_finite() || lambda < 0.0 {
            return Err(HoaDecoderSpecError::InvalidRegularization {
                lambda: format!("{lambda:.6}"),
            });
        }
        let mt = self.transpose();
        if self.rows <= self.cols {
            let mut mmt = self.multiply(&mt)?;
            if lambda > 0.0 {
                for i in 0..mmt.rows {
                    let cur = mmt.get(i, i);
                    mmt.set(i, i, cur + lambda);
                }
            }
            let inv = mmt.invert_square()?;
            mt.multiply(&inv)
        } else {
            let mut mtm = mt.multiply(self)?;
            if lambda > 0.0 {
                for i in 0..mtm.rows {
                    let cur = mtm.get(i, i);
                    mtm.set(i, i, cur + lambda);
                }
            }
            let inv = mtm.invert_square()?;
            inv.multiply(&mt)
        }
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn matrix_checksum(low: &Matrix, high: &Matrix, labels: &[String], crossover_hz: f64) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_update(hash, &low.rows.to_le_bytes());
    hash = fnv1a_update(hash, &low.cols.to_le_bytes());
    for v in &low.data {
        let bits = if *v == 0.0 {
            0.0_f64.to_bits()
        } else {
            v.to_bits()
        };
        hash = fnv1a_update(hash, &bits.to_le_bytes());
    }
    for v in &high.data {
        let bits = if *v == 0.0 {
            0.0_f64.to_bits()
        } else {
            v.to_bits()
        };
        hash = fnv1a_update(hash, &bits.to_le_bytes());
    }
    for label in labels {
        hash = fnv1a_update(hash, label.as_bytes());
        hash = fnv1a_update(hash, b"\0");
    }
    hash = fnv1a_update(hash, &crossover_hz.to_bits().to_le_bytes());
    hash
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualBandDecoderMatrix {
    pub layout_name: String,
    pub speaker_labels: Vec<String>,
    pub speaker_directions: Vec<DirectionDeg>,
    pub low_band_matrix: Matrix,
    pub high_band_matrix: Matrix,
    pub low_modal_weights: Vec<f64>,
    pub high_modal_weights: Vec<f64>,
    pub low_band_energy_gain: f64,
    pub high_band_energy_gain: f64,
    pub topology: DecoderTopology,
    pub crossover_spec: ShelfCrossoverSpec,
    pub checksum_fnv1a64: u64,
}

impl DualBandDecoderMatrix {
    pub fn verify_checksum(&self) -> Result<(), HoaDecoderSpecError> {
        let actual = matrix_checksum(
            &self.low_band_matrix,
            &self.high_band_matrix,
            &self.speaker_labels,
            self.crossover_spec.crossover_hz,
        );
        if actual != self.checksum_fnv1a64 {
            return Err(HoaDecoderSpecError::ChecksumMismatch {
                expected: self.checksum_fnv1a64,
                actual,
            });
        }
        Ok(())
    }

    pub fn decode_gains_for_band(
        &self,
        sh_signal: &[f64],
        high_band: bool,
    ) -> Result<Vec<f64>, HoaDecoderSpecError> {
        if high_band {
            self.high_band_matrix.multiply_vec(sh_signal)
        } else {
            self.low_band_matrix.multiply_vec(sh_signal)
        }
    }

    pub fn canonical_report(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "布局={} | 阶数={} | 通道={} | 主扬声器={}\n",
            self.layout_name,
            self.crossover_spec.order.get(),
            self.crossover_spec.order.channel_count(),
            self.speaker_labels.len()
        ));
        out.push_str(&format!(
            "规范={}/{} | 拓扑={} | 分频点={:.2}Hz | 采样率={:.0}Hz\n",
            self.crossover_spec.ordering.label(),
            self.crossover_spec.normalization.label(),
            self.topology.label(),
            self.crossover_spec.crossover_hz,
            self.crossover_spec.sample_rate_hz
        ));
        out.push_str(&format!(
            "低频权重={} (能量补偿={:.4}) | 高频权重={} (能量补偿={:.4})\n",
            self.crossover_spec.low_freq_profile.label(),
            self.low_band_energy_gain,
            self.crossover_spec.high_freq_profile.label(),
            self.high_band_energy_gain
        ));
        out.push_str(&format!("校验和={:#018x}\n", self.checksum_fnv1a64));
        out
    }
}

pub fn build_encoding_matrix(
    order: AmbisonicsOrder,
    norm: SphericalNormalization,
    speakers: &[&SpeakerPosition],
) -> Result<Matrix, HoaDecoderSpecError> {
    let ch = order.channel_count();
    let spk_count = speakers.len();
    let mut data = Vec::with_capacity(ch * spk_count);
    let mut cols_vecs = Vec::with_capacity(spk_count);
    for spk in speakers {
        cols_vecs.push(evaluate_sh_basis(order, norm, spk.direction)?);
    }
    for r in 0..ch {
        for col_vec in &cols_vecs {
            data.push(col_vec[r]);
        }
    }
    Matrix::new(ch, spk_count, data)
}

fn degree_weights_from_per_channel(order: AmbisonicsOrder, per_channel: &[f64]) -> Vec<f64> {
    let mut out = Vec::with_capacity(order.get() + 1);
    for l in 0..=order.get() {
        out.push(per_channel[l * l]);
    }
    out
}

pub fn synthesize_dual_band_decoder(
    layout: &SpeakerLayout,
    spec: &ShelfCrossoverSpec,
    topology: DecoderTopology,
    regularization_lambda: f64,
) -> Result<DualBandDecoderMatrix, HoaDecoderSpecError> {
    let active = layout.active_speakers();
    let min_req = match topology {
        DecoderTopology::ModeMatching => spec.order.horizontal_channel_count(),
        DecoderTopology::Sampling
        | DecoderTopology::EnergyPreserving
        | DecoderTopology::DualBandVirtualAllRad => 2,
    };
    if active.len() < min_req {
        return Err(HoaDecoderSpecError::InsufficientSpeakers {
            required: min_req,
            actual: active.len(),
        });
    }
    if !regularization_lambda.is_finite() || regularization_lambda < 0.0 {
        return Err(HoaDecoderSpecError::InvalidRegularization {
            lambda: format!("{regularization_lambda:.6}"),
        });
    }

    let c_mat = build_encoding_matrix(spec.order, spec.normalization, &active)?;
    let base_decoder = match topology {
        DecoderTopology::Sampling => {
            let scale = 1.0 / active.len() as f64;
            c_mat.transpose().scale_all(scale)?
        }
        DecoderTopology::ModeMatching => c_mat.pseudoinverse_regularized(regularization_lambda)?,
        DecoderTopology::EnergyPreserving | DecoderTopology::DualBandVirtualAllRad => {
            let eff_lambda = if regularization_lambda > 0.0 {
                regularization_lambda
            } else {
                1e-3
            };
            c_mat.pseudoinverse_regularized(eff_lambda)?
        }
    };

    let low_modal = compute_modal_weights(spec.order, &spec.low_freq_profile)?;
    let high_modal = compute_modal_weights(spec.order, &spec.high_freq_profile)?;

    let low_deg = degree_weights_from_per_channel(spec.order, &low_modal);
    let high_deg = degree_weights_from_per_channel(spec.order, &high_modal);
    let low_gain = energy_compensation_gain(spec.order, &low_deg)?;
    let high_gain = energy_compensation_gain(spec.order, &high_deg)?;

    let low_mat = base_decoder.scale_cols(&low_modal)?.scale_all(low_gain)?;
    let high_mat = base_decoder.scale_cols(&high_modal)?.scale_all(high_gain)?;

    let speaker_labels: Vec<String> = active.iter().map(|s| s.label.clone()).collect();
    let speaker_directions: Vec<DirectionDeg> = active.iter().map(|s| s.direction).collect();
    let checksum = matrix_checksum(&low_mat, &high_mat, &speaker_labels, spec.crossover_hz);

    Ok(DualBandDecoderMatrix {
        layout_name: layout.name.clone(),
        speaker_labels,
        speaker_directions,
        low_band_matrix: low_mat,
        high_band_matrix: high_mat,
        low_modal_weights: low_modal,
        high_modal_weights: high_modal,
        low_band_energy_gain: low_gain,
        high_band_energy_gain: high_gain,
        topology,
        crossover_spec: spec.clone(),
        checksum_fnv1a64: checksum,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectionAcousticMetrics {
    pub target_direction: DirectionDeg,
    pub pressure_sum: f64,
    pub energy_sum: f64,
    pub r_v_magnitude: f64,
    pub r_v_error_deg: f64,
    pub r_e_magnitude: f64,
    pub r_e_error_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AcousticAuditSummary {
    pub direction_count: usize,
    pub summary_metrics: BTreeMap<String, f64>,
    pub per_direction: Vec<DirectionAcousticMetrics>,
}

fn vec_norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn angular_error_deg(target_unit: [f64; 3], measured_vec: [f64; 3]) -> f64 {
    let norm = vec_norm(measured_vec);
    if norm < 1e-12 {
        return 180.0;
    }
    let dot = (target_unit[0] * measured_vec[0]
        + target_unit[1] * measured_vec[1]
        + target_unit[2] * measured_vec[2])
        / norm;
    dot.clamp(-1.0, 1.0).acos().to_degrees()
}

pub fn evaluate_direction_metrics(
    decoder: &DualBandDecoderMatrix,
    target: DirectionDeg,
    high_band: bool,
) -> Result<DirectionAcousticMetrics, HoaDecoderSpecError> {
    let sh = evaluate_sh_basis(
        decoder.crossover_spec.order,
        decoder.crossover_spec.normalization,
        target,
    )?;
    let gains = decoder.decode_gains_for_band(&sh, high_band)?;
    let mut pressure = 0.0_f64;
    let mut energy = 0.0_f64;
    let mut v_sum = [0.0; 3];
    let mut e_sum = [0.0; 3];
    for (g, dir) in gains.iter().zip(&decoder.speaker_directions) {
        let u = dir.to_unit_vector();
        let g2 = g * g;
        pressure += g;
        energy += g2;
        v_sum[0] += g * u[0];
        v_sum[1] += g * u[1];
        v_sum[2] += g * u[2];
        e_sum[0] += g2 * u[0];
        e_sum[1] += g2 * u[1];
        e_sum[2] += g2 * u[2];
    }
    let rv_vec = if pressure.abs() > 1e-12 {
        [
            v_sum[0] / pressure,
            v_sum[1] / pressure,
            v_sum[2] / pressure,
        ]
    } else {
        [0.0, 0.0, 0.0]
    };
    let re_vec = if energy > 1e-12 {
        [e_sum[0] / energy, e_sum[1] / energy, e_sum[2] / energy]
    } else {
        [0.0, 0.0, 0.0]
    };
    let t_unit = target.to_unit_vector();
    Ok(DirectionAcousticMetrics {
        target_direction: target,
        pressure_sum: pressure,
        energy_sum: energy,
        r_v_magnitude: vec_norm(rv_vec),
        r_v_error_deg: angular_error_deg(t_unit, rv_vec),
        r_e_magnitude: vec_norm(re_vec),
        r_e_error_deg: angular_error_deg(t_unit, re_vec),
    })
}

pub fn run_acoustic_audit(
    decoder: &DualBandDecoderMatrix,
    directions: &[DirectionDeg],
    high_band: bool,
) -> Result<AcousticAuditSummary, HoaDecoderSpecError> {
    if directions.is_empty() {
        return Err(HoaDecoderSpecError::InvalidTestDirections);
    }
    let mut per_dir = Vec::with_capacity(directions.len());
    let mut e_min = f64::MAX;
    let mut e_max = 0.0_f64;
    let mut e_sum = 0.0_f64;
    let mut re_sum = 0.0_f64;
    let mut rv_sum = 0.0_f64;
    let mut re_err_max = 0.0_f64;
    let mut rv_err_max = 0.0_f64;
    for &d in directions {
        let m = evaluate_direction_metrics(decoder, d, high_band)?;
        if m.energy_sum < e_min {
            e_min = m.energy_sum;
        }
        if m.energy_sum > e_max {
            e_max = m.energy_sum;
        }
        e_sum += m.energy_sum;
        re_sum += m.r_e_magnitude;
        rv_sum += m.r_v_magnitude;
        if m.r_e_error_deg > re_err_max {
            re_err_max = m.r_e_error_deg;
        }
        if m.r_v_error_deg > rv_err_max {
            rv_err_max = m.r_v_error_deg;
        }
        per_dir.push(m);
    }
    let inv = 1.0 / directions.len() as f64;
    let mut summary_metrics = BTreeMap::new();
    summary_metrics.insert("energy_min".to_owned(), e_min);
    summary_metrics.insert("energy_max".to_owned(), e_max);
    summary_metrics.insert("energy_mean".to_owned(), e_sum * inv);
    summary_metrics.insert("r_e_mean".to_owned(), re_sum * inv);
    summary_metrics.insert("r_v_mean".to_owned(), rv_sum * inv);
    summary_metrics.insert("r_e_error_max_deg".to_owned(), re_err_max);
    summary_metrics.insert("r_v_error_max_deg".to_owned(), rv_err_max);
    Ok(AcousticAuditSummary {
        direction_count: directions.len(),
        summary_metrics,
        per_direction: per_dir,
    })
}

#[cfg(test)]
mod tests;
