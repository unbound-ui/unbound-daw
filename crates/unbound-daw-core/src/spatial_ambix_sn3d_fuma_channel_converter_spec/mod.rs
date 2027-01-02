use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmbisonicOrder {
    Order0,
    Order1,
    Order2,
    Order3,
}

impl AmbisonicOrder {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Order0 => 0,
            Self::Order1 => 1,
            Self::Order2 => 2,
            Self::Order3 => 3,
        }
    }

    pub fn from_u8(order: u8) -> Result<Self, ConversionError> {
        match order {
            0 => Ok(Self::Order0),
            1 => Ok(Self::Order1),
            2 => Ok(Self::Order2),
            3 => Ok(Self::Order3),
            _ => Err(ConversionError::UnsupportedOrder { order }),
        }
    }

    pub fn full_3d_channel_count(self) -> usize {
        let n = usize::from(self.as_u8()) + 1;
        n * n
    }

    pub fn horizontal_2d_channel_count(self) -> usize {
        usize::from(self.as_u8()) * 2 + 1
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Order0 => "零阶（1声道）",
            Self::Order1 => "一阶（FOA）",
            Self::Order2 => "二阶（SOA）",
            Self::Order3 => "三阶（TOA）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ComponentDimension {
    Full3D,
    HorizontalOnly2D,
}

impl ComponentDimension {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Full3D => "三维全向",
            Self::HorizontalOnly2D => "二维水平面",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelOrdering {
    Acn,
    Fuma,
}

impl ChannelOrdering {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Acn => "ACN 序",
            Self::Fuma => "FuMa 序",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NormalizationScheme {
    Sn3d,
    N3d,
    FumaMaxN,
}

impl NormalizationScheme {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sn3d => "SN3D",
            Self::N3d => "N3D",
            Self::FumaMaxN => "FuMa MaxN",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AmbisonicFormat {
    pub ordering: ChannelOrdering,
    pub normalization: NormalizationScheme,
    pub order: AmbisonicOrder,
    pub dimension: ComponentDimension,
}

impl AmbisonicFormat {
    pub fn ambix_sn3d(order: AmbisonicOrder) -> Self {
        Self {
            ordering: ChannelOrdering::Acn,
            normalization: NormalizationScheme::Sn3d,
            order,
            dimension: ComponentDimension::Full3D,
        }
    }

    pub fn ambix_sn3d_2d(order: AmbisonicOrder) -> Self {
        Self {
            ordering: ChannelOrdering::Acn,
            normalization: NormalizationScheme::Sn3d,
            order,
            dimension: ComponentDimension::HorizontalOnly2D,
        }
    }

    pub fn acn_n3d(order: AmbisonicOrder) -> Self {
        Self {
            ordering: ChannelOrdering::Acn,
            normalization: NormalizationScheme::N3d,
            order,
            dimension: ComponentDimension::Full3D,
        }
    }

    pub fn fuma_maxn(order: AmbisonicOrder) -> Self {
        Self {
            ordering: ChannelOrdering::Fuma,
            normalization: NormalizationScheme::FumaMaxN,
            order,
            dimension: ComponentDimension::Full3D,
        }
    }

    pub fn fuma_maxn_2d(order: AmbisonicOrder) -> Self {
        Self {
            ordering: ChannelOrdering::Fuma,
            normalization: NormalizationScheme::FumaMaxN,
            order,
            dimension: ComponentDimension::HorizontalOnly2D,
        }
    }

    pub fn channel_count(self) -> usize {
        match self.dimension {
            ComponentDimension::Full3D => self.order.full_3d_channel_count(),
            ComponentDimension::HorizontalOnly2D => self.order.horizontal_2d_channel_count(),
        }
    }

    pub fn is_ambix(self) -> bool {
        self.ordering == ChannelOrdering::Acn && self.normalization == NormalizationScheme::Sn3d
    }

    pub fn is_fuma(self) -> bool {
        self.ordering == ChannelOrdering::Fuma
            && self.normalization == NormalizationScheme::FumaMaxN
    }

    pub fn label_zh(self) -> String {
        format!(
            "{} / {} / {} / {}",
            self.ordering.label_zh(),
            self.normalization.label_zh(),
            self.order.label_zh(),
            self.dimension.label_zh()
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConversionDirection {
    AmbiXToFuma,
    FumaToAmbiX,
}

impl ConversionDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AmbiXToFuma => "AmbiX（ACN/SN3D）转 FuMa",
            Self::FumaToAmbiX => "FuMa 转 AmbiX（ACN/SN3D）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleLayout {
    Planar,
    Interleaved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SphericalHarmonicIndex {
    pub degree: u8,
    pub order: i8,
}

impl SphericalHarmonicIndex {
    pub fn new(degree: u8, order: i8) -> Result<Self, ConversionError> {
        if degree > 3 {
            return Err(ConversionError::UnsupportedOrder { order: degree });
        }
        let limit = i8::try_from(degree)
            .map_err(|_| ConversionError::UnsupportedOrder { order: degree })?;
        if order < -limit || order > limit {
            return Err(ConversionError::InvalidSphericalHarmonic { degree, order });
        }
        Ok(Self { degree, order })
    }

    pub fn from_acn(acn_index: usize) -> Result<Self, ConversionError> {
        if acn_index >= 16 {
            return Err(ConversionError::InvalidChannelIndex {
                index: acn_index,
                max_exclusive: 16,
            });
        }
        let mut degree = 0u8;
        while usize::from(degree + 1) * usize::from(degree + 1) <= acn_index {
            degree += 1;
        }
        let d_i32 = i32::from(degree);
        let idx_i32 =
            i32::try_from(acn_index).map_err(|_| ConversionError::InvalidChannelIndex {
                index: acn_index,
                max_exclusive: 16,
            })?;
        let order_i32 = idx_i32 - d_i32 * d_i32 - d_i32;
        let order = i8::try_from(order_i32).map_err(|_| ConversionError::InvalidChannelIndex {
            index: acn_index,
            max_exclusive: 16,
        })?;
        Ok(Self { degree, order })
    }

    pub fn acn_index(self) -> usize {
        let d = i32::from(self.degree);
        let m = i32::from(self.order);
        let idx = d * d + d + m;
        idx.max(0) as usize
    }

    pub fn is_horizontal(self) -> bool {
        let d = i8::try_from(self.degree).unwrap_or(0);
        self.order == -d || self.order == d
    }

    pub fn fuma_label(self) -> &'static str {
        fuma_label_for_acn(self.acn_index()).unwrap_or("未知")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct AxisPolarityConfig {
    pub invert_x: bool,
    pub invert_y: bool,
    pub invert_z: bool,
}

impl AxisPolarityConfig {
    pub fn identity() -> Self {
        Self {
            invert_x: false,
            invert_y: false,
            invert_z: false,
        }
    }

    pub fn flip_sign_for_sh(self, sh: SphericalHarmonicIndex) -> f64 {
        let mut sign = 1.0_f64;
        if self.invert_y && sh.order < 0 {
            sign = -sign;
        }
        let abs_m = sh.order.unsigned_abs();
        if self.invert_z && ((sh.degree.wrapping_sub(abs_m)) % 2 == 1) {
            sign = -sign;
        }
        if self.invert_x {
            let x_parity = (abs_m % 2 == 1) ^ (sh.order < 0);
            if x_parity && sh.order != 0 {
                sign = -sign;
            } else if sh.order == 0 && sh.degree % 2 == 1 {
                sign = -sign;
            }
        }
        sign
    }

    pub fn has_any_flip(self) -> bool {
        self.invert_x || self.invert_y || self.invert_z
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConversionOptions {
    pub flush_denormals: bool,
    pub sanitize_non_finite: bool,
    pub clip_peak_limit: Option<f64>,
    pub global_trim_db: f64,
    pub strict_dimension_match: bool,
}

impl Default for ConversionOptions {
    fn default() -> Self {
        Self {
            flush_denormals: true,
            sanitize_non_finite: true,
            clip_peak_limit: None,
            global_trim_db: 0.0,
            strict_dimension_match: false,
        }
    }
}

impl ConversionOptions {
    pub fn validate(&self) -> Result<(), ConversionError> {
        if !self.global_trim_db.is_finite() {
            return Err(ConversionError::NonFiniteParameter {
                name: "全局微调增益（dB）",
            });
        }
        if self.global_trim_db < -120.0 || self.global_trim_db > 60.0 {
            return Err(ConversionError::ParameterOutOfRange {
                name: "全局微调增益（dB）",
                min: -120.0,
                max: 60.0,
                actual: self.global_trim_db,
            });
        }
        if let Some(limit) = self.clip_peak_limit {
            if !limit.is_finite() {
                return Err(ConversionError::NonFiniteParameter {
                    name: "峰值限幅阈值",
                });
            }
            if limit <= 0.0 {
                return Err(ConversionError::InvalidPeakLimit { limit });
            }
        }
        Ok(())
    }

    pub fn global_trim_linear(&self) -> Result<f64, ConversionError> {
        self.validate()?;
        if self.global_trim_db == 0.0 {
            return Ok(1.0);
        }
        Ok(10.0_f64.powf(self.global_trim_db / 20.0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelMappingEntry {
    pub source_index: usize,
    pub target_index: usize,
    pub acn_index: usize,
    pub fuma_index: usize,
    pub degree: u8,
    pub order: i8,
    pub fuma_label: &'static str,
    pub gain_f64: f64,
    pub sign_flipped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConversionPlan {
    pub source_format: AmbisonicFormat,
    pub target_format: AmbisonicFormat,
    pub axis_polarity: AxisPolarityConfig,
    pub entries: Vec<ChannelMappingEntry>,
    pub source_to_target: BTreeMap<usize, ChannelMappingEntry>,
    pub target_to_source: BTreeMap<usize, ChannelMappingEntry>,
    pub warnings_zh: Vec<String>,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BufferConversionStats {
    pub frames_processed: usize,
    pub sanitized_non_finite_count: u64,
    pub denormals_flushed_count: u64,
    pub peak_clipped_count: u64,
    pub max_abs_input: f64,
    pub max_abs_output: f64,
    pub input_energy: f64,
    pub output_energy: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditReport {
    pub plan_valid: bool,
    pub is_bijective: bool,
    pub missing_source_channels: BTreeSet<usize>,
    pub missing_target_channels: BTreeSet<usize>,
    pub duplicate_target_indices: BTreeSet<usize>,
    pub max_roundtrip_error: f64,
    pub checksum_fnv1a64: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConversionError {
    UnsupportedOrder {
        order: u8,
    },
    InvalidSphericalHarmonic {
        degree: u8,
        order: i8,
    },
    InvalidChannelIndex {
        index: usize,
        max_exclusive: usize,
    },
    DimensionMismatch {
        source: ComponentDimension,
        target: ComponentDimension,
    },
    BufferChannelMismatch {
        expected: usize,
        actual: usize,
        role: &'static str,
    },
    FrameLengthMismatch {
        expected: usize,
        actual: usize,
    },
    InterleavedLengthNotDivisible {
        length: usize,
        channels: usize,
    },
    NonFiniteParameter {
        name: &'static str,
    },
    ParameterOutOfRange {
        name: &'static str,
        min: f64,
        max: f64,
        actual: f64,
    },
    InvalidPeakLimit {
        limit: f64,
    },
    RegistryKeyEmpty,
    RegistryPlanPinned {
        key: String,
    },
    RegistryPlanNotFound {
        key: String,
    },
    RoundTripToleranceInvalid {
        tolerance: f64,
    },
}

impl ConversionError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::UnsupportedOrder { order } => {
                format!("不支持的 Ambisonics 阶数：{order}（FuMa 与 AmbiX 转换规范支持 0 至 3 阶）")
            }
            Self::InvalidSphericalHarmonic { degree, order } => {
                format!("球谐函数阶次非法：l={degree}, m={order}（要求 |m| <= l 且 l <= 3）")
            }
            Self::InvalidChannelIndex {
                index,
                max_exclusive,
            } => {
                format!("通道索引越界：{index}（有效范围为 0..{max_exclusive}）")
            }
            Self::DimensionMismatch { source, target } => {
                format!(
                    "分量维度不匹配：源为{}，目标为{}（严格模式下禁止跨维度转换）",
                    source.label_zh(),
                    target.label_zh()
                )
            }
            Self::BufferChannelMismatch {
                expected,
                actual,
                role,
            } => {
                format!("{role}缓冲区声道数不匹配：期望 {expected} 声道，实际为 {actual} 声道")
            }
            Self::FrameLengthMismatch { expected, actual } => {
                format!("音频帧长度不一致：期望 {expected} 采样，实际为 {actual} 采样")
            }
            Self::InterleavedLengthNotDivisible { length, channels } => {
                format!("交错缓冲区长度 {length} 无法被声道数 {channels} 整除")
            }
            Self::NonFiniteParameter { name } => {
                format!("参数「{name}」包含非法非有限数值（NaN 或无穷大）")
            }
            Self::ParameterOutOfRange {
                name,
                min,
                max,
                actual,
            } => {
                format!("参数「{name}」超出允许范围 [{min}, {max}]，当前值：{actual}")
            }
            Self::InvalidPeakLimit { limit } => {
                format!("峰值限幅阈值必须大于 0，当前值：{limit}")
            }
            Self::RegistryKeyEmpty => "转换方案注册键不能为空".to_string(),
            Self::RegistryPlanPinned { key } => {
                format!("转换方案「{key}」已固定保护，禁止删除")
            }
            Self::RegistryPlanNotFound { key } => {
                format!("未找到已注册的转换方案：「{key}」")
            }
            Self::RoundTripToleranceInvalid { tolerance } => {
                format!("往返误差容限非法：{tolerance}（必须为有限且非负数值）")
            }
        }
    }
}

impl fmt::Display for ConversionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ConversionError {}

pub fn fuma_index_to_acn(fuma_index: usize) -> Result<usize, ConversionError> {
    let acn = match fuma_index {
        0 => 0,
        1 => 3,
        2 => 1,
        3 => 2,
        4 => 6,
        5 => 7,
        6 => 5,
        7 => 8,
        8 => 4,
        9 => 12,
        10 => 13,
        11 => 11,
        12 => 14,
        13 => 10,
        14 => 15,
        15 => 9,
        _ => {
            return Err(ConversionError::InvalidChannelIndex {
                index: fuma_index,
                max_exclusive: 16,
            });
        }
    };
    Ok(acn)
}

pub fn acn_to_fuma_index(acn_index: usize) -> Result<usize, ConversionError> {
    let fuma = match acn_index {
        0 => 0,
        1 => 2,
        2 => 3,
        3 => 1,
        4 => 8,
        5 => 6,
        6 => 4,
        7 => 5,
        8 => 7,
        9 => 15,
        10 => 13,
        11 => 11,
        12 => 9,
        13 => 10,
        14 => 12,
        15 => 14,
        _ => {
            return Err(ConversionError::InvalidChannelIndex {
                index: acn_index,
                max_exclusive: 16,
            });
        }
    };
    Ok(fuma)
}

pub fn fuma_label_for_acn(acn_index: usize) -> Result<&'static str, ConversionError> {
    let label = match acn_index {
        0 => "W",
        1 => "Y",
        2 => "Z",
        3 => "X",
        4 => "V",
        5 => "T",
        6 => "R",
        7 => "S",
        8 => "U",
        9 => "Q",
        10 => "O",
        11 => "M",
        12 => "K",
        13 => "L",
        14 => "N",
        15 => "P",
        _ => {
            return Err(ConversionError::InvalidChannelIndex {
                index: acn_index,
                max_exclusive: 16,
            });
        }
    };
    Ok(label)
}

pub fn fuma_to_sn3d_gain(acn_index: usize) -> Result<f64, ConversionError> {
    let gain = match acn_index {
        0 => 2.0_f64.sqrt(),
        1 | 2 | 3 => 1.0_f64,
        4 | 5 | 7 | 8 => 2.0_f64 / 3.0_f64.sqrt(),
        6 => 1.0_f64,
        9 | 15 => (8.0_f64 / 5.0_f64).sqrt(),
        10 | 14 => 3.0_f64 / 5.0_f64.sqrt(),
        11 | 13 => (45.0_f64 / 32.0_f64).sqrt(),
        12 => 1.0_f64,
        _ => {
            return Err(ConversionError::InvalidChannelIndex {
                index: acn_index,
                max_exclusive: 16,
            });
        }
    };
    Ok(gain)
}

pub fn sn3d_to_fuma_gain(acn_index: usize) -> Result<f64, ConversionError> {
    let forward = fuma_to_sn3d_gain(acn_index)?;
    Ok(1.0_f64 / forward)
}

pub fn sn3d_to_n3d_gain(degree: u8) -> Result<f64, ConversionError> {
    if degree > 3 {
        return Err(ConversionError::UnsupportedOrder { order: degree });
    }
    Ok(f64::from(2 * u32::from(degree) + 1).sqrt())
}

pub fn normalization_gain(
    acn_index: usize,
    from: NormalizationScheme,
    to: NormalizationScheme,
) -> Result<f64, ConversionError> {
    if from == to {
        return Ok(1.0);
    }
    let sh = SphericalHarmonicIndex::from_acn(acn_index)?;
    let to_sn3d = match from {
        NormalizationScheme::Sn3d => 1.0,
        NormalizationScheme::N3d => 1.0 / sn3d_to_n3d_gain(sh.degree)?,
        NormalizationScheme::FumaMaxN => fuma_to_sn3d_gain(acn_index)?,
    };
    let from_sn3d = match to {
        NormalizationScheme::Sn3d => 1.0,
        NormalizationScheme::N3d => sn3d_to_n3d_gain(sh.degree)?,
        NormalizationScheme::FumaMaxN => sn3d_to_fuma_gain(acn_index)?,
    };
    Ok(to_sn3d * from_sn3d)
}

fn horizontal_acn_list(order: AmbisonicOrder) -> Vec<usize> {
    let max_d = order.as_u8();
    let mut out = Vec::with_capacity(order.horizontal_2d_channel_count());
    for d in 0..=max_d {
        if d == 0 {
            out.push(0);
        } else {
            let d_usize = usize::from(d);
            out.push(d_usize * d_usize);
            out.push(d_usize * d_usize + 2 * d_usize);
        }
    }
    out
}

fn format_channel_sequence(
    format: AmbisonicFormat,
) -> Result<Vec<(usize, usize)>, ConversionError> {
    let raw_acn: Vec<usize> = match format.dimension {
        ComponentDimension::Full3D => (0..format.order.full_3d_channel_count()).collect(),
        ComponentDimension::HorizontalOnly2D => horizontal_acn_list(format.order),
    };
    match format.ordering {
        ChannelOrdering::Acn => Ok(raw_acn
            .into_iter()
            .enumerate()
            .map(|(local_idx, acn)| (local_idx, acn))
            .collect()),
        ChannelOrdering::Fuma => {
            let mut pairs: Vec<(usize, usize)> = Vec::with_capacity(raw_acn.len());
            for acn in raw_acn {
                let fuma = acn_to_fuma_index(acn)?;
                pairs.push((fuma, acn));
            }
            pairs.sort_by_key(|(fuma, _)| *fuma);
            Ok(pairs
                .into_iter()
                .enumerate()
                .map(|(local_idx, (_, acn))| (local_idx, acn))
                .collect())
        }
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

fn compute_plan_checksum(
    source: AmbisonicFormat,
    target: AmbisonicFormat,
    axis_polarity: AxisPolarityConfig,
    entries: &[ChannelMappingEntry],
) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_update(
        &mut hash,
        &[
            source.ordering as u8,
            source.normalization as u8,
            source.order.as_u8(),
            source.dimension as u8,
        ],
    );
    fnv1a_update(
        &mut hash,
        &[
            target.ordering as u8,
            target.normalization as u8,
            target.order.as_u8(),
            target.dimension as u8,
        ],
    );
    fnv1a_update(
        &mut hash,
        &[
            u8::from(axis_polarity.invert_x),
            u8::from(axis_polarity.invert_y),
            u8::from(axis_polarity.invert_z),
        ],
    );
    for entry in entries {
        fnv1a_update(&mut hash, &(entry.source_index as u64).to_le_bytes());
        fnv1a_update(&mut hash, &(entry.target_index as u64).to_le_bytes());
        fnv1a_update(&mut hash, &(entry.acn_index as u64).to_le_bytes());
        fnv1a_update(&mut hash, &(entry.fuma_index as u64).to_le_bytes());
        let quantized = entry.gain_f64.to_bits();
        fnv1a_update(&mut hash, &quantized.to_le_bytes());
    }
    hash
}

fn sanitize_value(
    value: f64,
    options: &ConversionOptions,
    stats: &mut BufferConversionStats,
) -> f64 {
    if !value.is_finite() {
        if options.sanitize_non_finite {
            stats.sanitized_non_finite_count += 1;
            return 0.0;
        }
        return value;
    }
    if options.flush_denormals && value != 0.0 && value.abs() < 1.0e-20 {
        stats.denormals_flushed_count += 1;
        return 0.0;
    }
    if value == 0.0 {
        return 0.0;
    }
    value
}

pub fn build_conversion_plan(
    source_format: AmbisonicFormat,
    target_format: AmbisonicFormat,
    axis_polarity: AxisPolarityConfig,
    strict_dimension_match: bool,
) -> Result<ConversionPlan, ConversionError> {
    if strict_dimension_match && source_format.dimension != target_format.dimension {
        return Err(ConversionError::DimensionMismatch {
            source: source_format.dimension,
            target: target_format.dimension,
        });
    }

    let source_seq = format_channel_sequence(source_format)?;
    let target_seq = format_channel_sequence(target_format)?;

    let mut source_by_acn: BTreeMap<usize, usize> = BTreeMap::new();
    for (local_idx, acn) in &source_seq {
        source_by_acn.insert(*acn, *local_idx);
    }

    let mut target_by_acn: BTreeMap<usize, usize> = BTreeMap::new();
    for (local_idx, acn) in &target_seq {
        target_by_acn.insert(*acn, *local_idx);
    }

    let mut entries: Vec<ChannelMappingEntry> = Vec::new();
    let mut source_to_target: BTreeMap<usize, ChannelMappingEntry> = BTreeMap::new();
    let mut target_to_source: BTreeMap<usize, ChannelMappingEntry> = BTreeMap::new();
    let mut warnings_zh: Vec<String> = Vec::new();

    if source_format.order.as_u8() > target_format.order.as_u8() {
        warnings_zh.push(format!(
            "源阶数（{}阶）高于目标阶数（{}阶），高阶空间分量将被截断丢弃",
            source_format.order.as_u8(),
            target_format.order.as_u8()
        ));
    } else if source_format.order.as_u8() < target_format.order.as_u8() {
        warnings_zh.push(format!(
            "源阶数（{}阶）低于目标阶数（{}阶），缺失的高阶目标通道将补零",
            source_format.order.as_u8(),
            target_format.order.as_u8()
        ));
    }

    if source_format.dimension == ComponentDimension::Full3D
        && target_format.dimension == ComponentDimension::HorizontalOnly2D
    {
        warnings_zh.push("目标格式仅包含水平面分量，垂直（仰角）球谐分量将被丢弃".to_string());
    } else if source_format.dimension == ComponentDimension::HorizontalOnly2D
        && target_format.dimension == ComponentDimension::Full3D
    {
        warnings_zh.push("源格式仅包含水平面分量，目标垂直球谐通道将补零".to_string());
    }

    if axis_polarity.has_any_flip() {
        warnings_zh
            .push("已启用坐标系轴向极性翻转，请确认下游声场监听与解码器约定一致".to_string());
    }

    for (src_idx, acn) in source_seq {
        if let Some(dst_idx) = target_by_acn.get(&acn).copied() {
            let sh = SphericalHarmonicIndex::from_acn(acn)?;
            let fuma_idx = acn_to_fuma_index(acn)?;
            let fuma_label = fuma_label_for_acn(acn)?;
            let norm_gain = normalization_gain(
                acn,
                source_format.normalization,
                target_format.normalization,
            )?;
            let sign = axis_polarity.flip_sign_for_sh(sh);
            let entry = ChannelMappingEntry {
                source_index: src_idx,
                target_index: dst_idx,
                acn_index: acn,
                fuma_index: fuma_idx,
                degree: sh.degree,
                order: sh.order,
                fuma_label,
                gain_f64: norm_gain * sign,
                sign_flipped: sign < 0.0,
            };
            source_to_target.insert(src_idx, entry.clone());
            target_to_source.insert(dst_idx, entry.clone());
            entries.push(entry);
        }
    }

    entries.sort_by_key(|e| e.target_index);

    let checksum_fnv1a64 =
        compute_plan_checksum(source_format, target_format, axis_polarity, &entries);

    Ok(ConversionPlan {
        source_format,
        target_format,
        axis_polarity,
        entries,
        source_to_target,
        target_to_source,
        warnings_zh,
        checksum_fnv1a64,
    })
}

pub fn build_ambix_fuma_plan(
    order: AmbisonicOrder,
    direction: ConversionDirection,
    axis_polarity: AxisPolarityConfig,
) -> Result<ConversionPlan, ConversionError> {
    let (source, target) = match direction {
        ConversionDirection::AmbiXToFuma => (
            AmbisonicFormat::ambix_sn3d(order),
            AmbisonicFormat::fuma_maxn(order),
        ),
        ConversionDirection::FumaToAmbiX => (
            AmbisonicFormat::fuma_maxn(order),
            AmbisonicFormat::ambix_sn3d(order),
        ),
    };
    build_conversion_plan(source, target, axis_polarity, true)
}

impl ConversionPlan {
    pub fn invert(&self) -> Result<Self, ConversionError> {
        build_conversion_plan(
            self.target_format,
            self.source_format,
            self.axis_polarity,
            false,
        )
    }

    pub fn convert_frame_f64(
        &self,
        input: &[f64],
        output: &mut [f64],
        options: &ConversionOptions,
    ) -> Result<BufferConversionStats, ConversionError> {
        let trim = options.global_trim_linear()?;
        let src_count = self.source_format.channel_count();
        let dst_count = self.target_format.channel_count();
        if input.len() != src_count {
            return Err(ConversionError::BufferChannelMismatch {
                expected: src_count,
                actual: input.len(),
                role: "输入",
            });
        }
        if output.len() != dst_count {
            return Err(ConversionError::BufferChannelMismatch {
                expected: dst_count,
                actual: output.len(),
                role: "输出",
            });
        }

        let mut stats = BufferConversionStats {
            frames_processed: 1,
            ..BufferConversionStats::default()
        };

        for sample in output.iter_mut() {
            *sample = 0.0;
        }
        for raw in input {
            let clean = sanitize_value(*raw, options, &mut stats);
            let abs_v = clean.abs();
            if abs_v > stats.max_abs_input {
                stats.max_abs_input = abs_v;
            }
            stats.input_energy += clean * clean;
        }

        for entry in &self.entries {
            let clean_in = sanitize_value(
                input[entry.source_index],
                options,
                &mut BufferConversionStats::default(),
            );
            let mut val = clean_in * entry.gain_f64 * trim;
            val = sanitize_value(val, options, &mut stats);
            if let Some(limit) = options.clip_peak_limit {
                if val > limit {
                    val = limit;
                    stats.peak_clipped_count += 1;
                } else if val < -limit {
                    val = -limit;
                    stats.peak_clipped_count += 1;
                }
            }
            output[entry.target_index] = val;
            let abs_out = val.abs();
            if abs_out > stats.max_abs_output {
                stats.max_abs_output = abs_out;
            }
            stats.output_energy += val * val;
        }
        Ok(stats)
    }

    pub fn convert_frame_f32(
        &self,
        input: &[f32],
        output: &mut [f32],
        options: &ConversionOptions,
    ) -> Result<BufferConversionStats, ConversionError> {
        let in_f64: Vec<f64> = input.iter().map(|s| f64::from(*s)).collect();
        let mut out_f64 = vec![0.0_f64; output.len()];
        let stats = self.convert_frame_f64(&in_f64, &mut out_f64, options)?;
        for (dst, src) in output.iter_mut().zip(out_f64.into_iter()) {
            *dst = src as f32;
        }
        Ok(stats)
    }

    pub fn convert_planar_f64(
        &self,
        input: &[Vec<f64>],
        output: &mut [Vec<f64>],
        options: &ConversionOptions,
    ) -> Result<BufferConversionStats, ConversionError> {
        let trim = options.global_trim_linear()?;
        let src_count = self.source_format.channel_count();
        let dst_count = self.target_format.channel_count();
        if input.len() != src_count {
            return Err(ConversionError::BufferChannelMismatch {
                expected: src_count,
                actual: input.len(),
                role: "输入",
            });
        }
        if output.len() != dst_count {
            return Err(ConversionError::BufferChannelMismatch {
                expected: dst_count,
                actual: output.len(),
                role: "输出",
            });
        }
        let frames = input.first().map(|c| c.len()).unwrap_or(0);
        for ch in input {
            if ch.len() != frames {
                return Err(ConversionError::FrameLengthMismatch {
                    expected: frames,
                    actual: ch.len(),
                });
            }
        }
        for ch in output.iter() {
            if ch.len() != frames {
                return Err(ConversionError::FrameLengthMismatch {
                    expected: frames,
                    actual: ch.len(),
                });
            }
        }

        let mut stats = BufferConversionStats {
            frames_processed: frames,
            ..BufferConversionStats::default()
        };

        for ch in output.iter_mut() {
            for sample in ch.iter_mut() {
                *sample = 0.0;
            }
        }

        for ch in input {
            for raw in ch {
                let clean = sanitize_value(*raw, options, &mut stats);
                let abs_v = clean.abs();
                if abs_v > stats.max_abs_input {
                    stats.max_abs_input = abs_v;
                }
                stats.input_energy += clean * clean;
            }
        }

        for entry in &self.entries {
            let gain = entry.gain_f64 * trim;
            let src_ch = &input[entry.source_index];
            let dst_ch = &mut output[entry.target_index];
            for frame_idx in 0..frames {
                let clean_in = sanitize_value(
                    src_ch[frame_idx],
                    options,
                    &mut BufferConversionStats::default(),
                );
                let mut val = clean_in * gain;
                val = sanitize_value(val, options, &mut stats);
                if let Some(limit) = options.clip_peak_limit {
                    if val > limit {
                        val = limit;
                        stats.peak_clipped_count += 1;
                    } else if val < -limit {
                        val = -limit;
                        stats.peak_clipped_count += 1;
                    }
                }
                dst_ch[frame_idx] = val;
                let abs_out = val.abs();
                if abs_out > stats.max_abs_output {
                    stats.max_abs_output = abs_out;
                }
                stats.output_energy += val * val;
            }
        }

        Ok(stats)
    }

    pub fn convert_planar_f32(
        &self,
        input: &[Vec<f32>],
        output: &mut [Vec<f32>],
        options: &ConversionOptions,
    ) -> Result<BufferConversionStats, ConversionError> {
        let in_f64: Vec<Vec<f64>> = input
            .iter()
            .map(|ch| ch.iter().map(|s| f64::from(*s)).collect())
            .collect();
        let mut out_f64: Vec<Vec<f64>> = output.iter().map(|ch| vec![0.0_f64; ch.len()]).collect();
        let stats = self.convert_planar_f64(&in_f64, &mut out_f64, options)?;
        for (dst_ch, src_ch) in output.iter_mut().zip(out_f64.into_iter()) {
            for (dst, src) in dst_ch.iter_mut().zip(src_ch.into_iter()) {
                *dst = src as f32;
            }
        }
        Ok(stats)
    }

    pub fn convert_interleaved_f64(
        &self,
        input: &[f64],
        output: &mut [f64],
        options: &ConversionOptions,
    ) -> Result<BufferConversionStats, ConversionError> {
        let trim = options.global_trim_linear()?;
        let src_count = self.source_format.channel_count();
        let dst_count = self.target_format.channel_count();
        if input.len() % src_count != 0 {
            return Err(ConversionError::InterleavedLengthNotDivisible {
                length: input.len(),
                channels: src_count,
            });
        }
        if output.len() % dst_count != 0 {
            return Err(ConversionError::InterleavedLengthNotDivisible {
                length: output.len(),
                channels: dst_count,
            });
        }
        let in_frames = input.len() / src_count;
        let out_frames = output.len() / dst_count;
        if in_frames != out_frames {
            return Err(ConversionError::FrameLengthMismatch {
                expected: in_frames,
                actual: out_frames,
            });
        }

        let mut stats = BufferConversionStats {
            frames_processed: in_frames,
            ..BufferConversionStats::default()
        };

        for sample in output.iter_mut() {
            *sample = 0.0;
        }

        for frame_idx in 0..in_frames {
            let in_base = frame_idx * src_count;
            let out_base = frame_idx * dst_count;
            for ch in 0..src_count {
                let clean = sanitize_value(input[in_base + ch], options, &mut stats);
                let abs_v = clean.abs();
                if abs_v > stats.max_abs_input {
                    stats.max_abs_input = abs_v;
                }
                stats.input_energy += clean * clean;
            }
            for entry in &self.entries {
                let clean_in = sanitize_value(
                    input[in_base + entry.source_index],
                    options,
                    &mut BufferConversionStats::default(),
                );
                let mut val = clean_in * entry.gain_f64 * trim;
                val = sanitize_value(val, options, &mut stats);
                if let Some(limit) = options.clip_peak_limit {
                    if val > limit {
                        val = limit;
                        stats.peak_clipped_count += 1;
                    } else if val < -limit {
                        val = -limit;
                        stats.peak_clipped_count += 1;
                    }
                }
                output[out_base + entry.target_index] = val;
                let abs_out = val.abs();
                if abs_out > stats.max_abs_output {
                    stats.max_abs_output = abs_out;
                }
                stats.output_energy += val * val;
            }
        }

        Ok(stats)
    }

    pub fn convert_interleaved_f32(
        &self,
        input: &[f32],
        output: &mut [f32],
        options: &ConversionOptions,
    ) -> Result<BufferConversionStats, ConversionError> {
        let in_f64: Vec<f64> = input.iter().map(|s| f64::from(*s)).collect();
        let mut out_f64 = vec![0.0_f64; output.len()];
        let stats = self.convert_interleaved_f64(&in_f64, &mut out_f64, options)?;
        for (dst, src) in output.iter_mut().zip(out_f64.into_iter()) {
            *dst = src as f32;
        }
        Ok(stats)
    }

    pub fn audit_roundtrip(&self, max_tolerance: f64) -> Result<AuditReport, ConversionError> {
        if !max_tolerance.is_finite() || max_tolerance < 0.0 {
            return Err(ConversionError::RoundTripToleranceInvalid {
                tolerance: max_tolerance,
            });
        }

        let src_count = self.source_format.channel_count();
        let dst_count = self.target_format.channel_count();

        let mut seen_sources: BTreeSet<usize> = BTreeSet::new();
        let mut seen_targets: BTreeSet<usize> = BTreeSet::new();
        let mut duplicate_target_indices: BTreeSet<usize> = BTreeSet::new();

        for entry in &self.entries {
            seen_sources.insert(entry.source_index);
            if !seen_targets.insert(entry.target_index) {
                duplicate_target_indices.insert(entry.target_index);
            }
        }

        let mut missing_source_channels: BTreeSet<usize> = BTreeSet::new();
        for idx in 0..src_count {
            if !seen_sources.contains(&idx) {
                missing_source_channels.insert(idx);
            }
        }

        let mut missing_target_channels: BTreeSet<usize> = BTreeSet::new();
        for idx in 0..dst_count {
            if !seen_targets.contains(&idx) {
                missing_target_channels.insert(idx);
            }
        }

        let is_bijective = missing_source_channels.is_empty()
            && missing_target_channels.is_empty()
            && duplicate_target_indices.is_empty();

        let inverse = self.invert()?;
        let opts = ConversionOptions::default();
        let mut max_roundtrip_error = 0.0_f64;

        for ch in 0..src_count {
            let mut input = vec![0.0_f64; src_count];
            input[ch] = 1.0;
            let mut mid = vec![0.0_f64; dst_count];
            let mut back = vec![0.0_f64; src_count];
            self.convert_frame_f64(&input, &mut mid, &opts)?;
            inverse.convert_frame_f64(&mid, &mut back, &opts)?;
            for (idx, val) in back.iter().enumerate() {
                let expected = if idx == ch && seen_sources.contains(&ch) {
                    1.0
                } else {
                    0.0
                };
                let err = (*val - expected).abs();
                if err > max_roundtrip_error {
                    max_roundtrip_error = err;
                }
            }
        }

        let plan_valid =
            duplicate_target_indices.is_empty() && max_roundtrip_error <= max_tolerance;
        let summary_zh = format!(
            "转换审计：{} -> {} | 映射条目={} | 双射={} | 最大往返误差={:.3e} | 指纹={:#018x} | 结论={}",
            self.source_format.label_zh(),
            self.target_format.label_zh(),
            self.entries.len(),
            if is_bijective { "是" } else { "否" },
            max_roundtrip_error,
            self.checksum_fnv1a64,
            if plan_valid { "通过" } else { "未通过" }
        );

        Ok(AuditReport {
            plan_valid,
            is_bijective,
            missing_source_channels,
            missing_target_channels,
            duplicate_target_indices,
            max_roundtrip_error,
            checksum_fnv1a64: self.checksum_fnv1a64,
            summary_zh,
        })
    }

    pub fn render_mapping_table_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "源格式：{} -> 目标格式：{}",
            self.source_format.label_zh(),
            self.target_format.label_zh()
        ));
        for entry in &self.entries {
            lines.push(format!(
                "源[{}] -> 目标[{}] | ACN={} | FuMa={}({}) | l={}, m={} | 增益={:.6}{}",
                entry.source_index,
                entry.target_index,
                entry.acn_index,
                entry.fuma_index,
                entry.fuma_label,
                entry.degree,
                entry.order,
                entry.gain_f64,
                if entry.sign_flipped {
                    "（反相）"
                } else {
                    ""
                }
            ));
        }
        for warn in &self.warnings_zh {
            lines.push(format!("告警：{warn}"));
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone, Default)]
pub struct BatchConversionRegistry {
    plans: BTreeMap<String, ConversionPlan>,
    pinned_keys: BTreeSet<String>,
}

impl BatchConversionRegistry {
    pub fn new() -> Self {
        Self {
            plans: BTreeMap::new(),
            pinned_keys: BTreeSet::new(),
        }
    }

    pub fn register(&mut self, key: String, plan: ConversionPlan) -> Result<(), ConversionError> {
        if key.trim().is_empty() {
            return Err(ConversionError::RegistryKeyEmpty);
        }
        self.plans.insert(key, plan);
        Ok(())
    }

    pub fn pin(&mut self, key: &str) -> Result<(), ConversionError> {
        if !self.plans.contains_key(key) {
            return Err(ConversionError::RegistryPlanNotFound {
                key: key.to_string(),
            });
        }
        self.pinned_keys.insert(key.to_string());
        Ok(())
    }

    pub fn unpin(&mut self, key: &str) -> Result<(), ConversionError> {
        if !self.plans.contains_key(key) {
            return Err(ConversionError::RegistryPlanNotFound {
                key: key.to_string(),
            });
        }
        self.pinned_keys.remove(key);
        Ok(())
    }

    pub fn remove(&mut self, key: &str) -> Result<ConversionPlan, ConversionError> {
        if self.pinned_keys.contains(key) {
            return Err(ConversionError::RegistryPlanPinned {
                key: key.to_string(),
            });
        }
        self.plans
            .remove(key)
            .ok_or_else(|| ConversionError::RegistryPlanNotFound {
                key: key.to_string(),
            })
    }

    pub fn get(&self, key: &str) -> Option<&ConversionPlan> {
        self.plans.get(key)
    }

    pub fn keys(&self) -> Vec<&str> {
        self.plans.keys().map(|k| k.as_str()).collect()
    }

    pub fn audit_all(
        &self,
        max_tolerance: f64,
    ) -> Result<BTreeMap<String, AuditReport>, ConversionError> {
        let mut reports = BTreeMap::new();
        for (key, plan) in &self.plans {
            reports.insert(key.clone(), plan.audit_roundtrip(max_tolerance)?);
        }
        Ok(reports)
    }
}

#[cfg(test)]
mod tests;
