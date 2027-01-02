use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const MAX_SUPPORTED_ORDER: usize = 7;
const MAX_SPEAKER_COUNT: usize = 64;
const EPS_ZERO: f64 = 1e-12;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmbisonicOrder {
    First,
    Second,
    Third,
    Fourth,
    Fifth,
    Sixth,
    Seventh,
}

impl AmbisonicOrder {
    pub fn as_usize(self) -> usize {
        match self {
            Self::First => 1,
            Self::Second => 2,
            Self::Third => 3,
            Self::Fourth => 4,
            Self::Fifth => 5,
            Self::Sixth => 6,
            Self::Seventh => 7,
        }
    }

    pub fn from_usize(order: usize) -> Result<Self, DecodeSpecError> {
        match order {
            1 => Ok(Self::First),
            2 => Ok(Self::Second),
            3 => Ok(Self::Third),
            4 => Ok(Self::Fourth),
            5 => Ok(Self::Fifth),
            6 => Ok(Self::Sixth),
            7 => Ok(Self::Seventh),
            _ => Err(DecodeSpecError::UnsupportedOrder { order }),
        }
    }

    pub fn channel_count(self, dimension: DimensionMode) -> usize {
        let n = self.as_usize();
        match dimension {
            DimensionMode::Horizontal2D => 2 * n + 1,
            DimensionMode::Full3D => (n + 1) * (n + 1),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::First => "一阶 FOA",
            Self::Second => "二阶 HOA",
            Self::Third => "三阶 HOA",
            Self::Fourth => "四阶 HOA",
            Self::Fifth => "五阶 HOA",
            Self::Sixth => "六阶 HOA",
            Self::Seventh => "七阶 HOA",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DimensionMode {
    Horizontal2D,
    Full3D,
}

impl DimensionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Horizontal2D => "二维水平声场",
            Self::Full3D => "三维全向声场",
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
            Self::Acn => "ACN 通道序",
            Self::Fuma => "FuMa 通道序",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NormalizationScheme {
    Sn3d,
    N3d,
    Sn2d,
    N2d,
    Fuma,
}

impl NormalizationScheme {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sn3d => "SN3D 半归一化",
            Self::N3d => "N3D 全归一化",
            Self::Sn2d => "SN2D 二维半归一化",
            Self::N2d => "N2D 二维全归一化",
            Self::Fuma => "FuMa 传统归一化",
        }
    }

    pub fn is_compatible_with(self, dimension: DimensionMode, order: AmbisonicOrder) -> bool {
        match self {
            Self::Sn3d | Self::N3d => dimension == DimensionMode::Full3D,
            Self::Sn2d | Self::N2d => dimension == DimensionMode::Horizontal2D,
            Self::Fuma => order.as_usize() <= 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DecodeWeightingMode {
    Basic,
    MaxRe,
    InPhase,
    DualBand,
    Custom,
}

impl DecodeWeightingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Basic => "基础等权解码",
            Self::MaxRe => "最大能量矢量 Max-rE",
            Self::InPhase => "同相无反相 In-Phase",
            Self::DualBand => "双频带混合加权",
            Self::Custom => "自定义阶次加权",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GainNormalization {
    None,
    UnitZeroOrder,
    PreserveEnergy,
    PreserveAmplitude,
}

impl GainNormalization {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "不额外缩放",
            Self::UnitZeroOrder => "零阶增益归一",
            Self::PreserveEnergy => "总能量守恒缩放",
            Self::PreserveAmplitude => "总振幅守恒缩放",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossoverTopology {
    LinkwitzRiley4,
    LinearPhaseFir,
}

impl CrossoverTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LinkwitzRiley4 => "四阶林克维茨-赖利分频",
            Self::LinearPhaseFir => "线性相位 FIR 分频",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerLayoutPreset {
    Stereo20,
    Quad40,
    Surround51,
    Octagon80,
    Cube80,
    Atmos714,
    Atmos916,
    Icosahedron12,
}

impl SpeakerLayoutPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "立体声 2.0",
            Self::Quad40 => "四声道环绕 4.0",
            Self::Surround51 => "环绕声 5.1",
            Self::Octagon80 => "八声道平面阵列 8.0",
            Self::Cube80 => "立方体三维阵列 8.0",
            Self::Atmos714 => "全景声 7.1.4",
            Self::Atmos916 => "全景声 9.1.6",
            Self::Icosahedron12 => "十二面体顶点阵列 12.0",
        }
    }

    pub fn build_speakers(self) -> Vec<SpeakerDirection> {
        match self {
            Self::Stereo20 => vec![
                spk(1, "左前置 L", -30.0, 0.0, 2.0, 1.0, false),
                spk(2, "右前置 R", 30.0, 0.0, 2.0, 1.0, false),
            ],
            Self::Quad40 => vec![
                spk(1, "左前 FL", -45.0, 0.0, 2.0, 1.0, false),
                spk(2, "右前 FR", 45.0, 0.0, 2.0, 1.0, false),
                spk(3, "左后 BL", -135.0, 0.0, 2.0, 1.0, false),
                spk(4, "右后 BR", 135.0, 0.0, 2.0, 1.0, false),
            ],
            Self::Surround51 => vec![
                spk(1, "左前 L", -30.0, 0.0, 2.0, 1.0, false),
                spk(2, "右前 R", 30.0, 0.0, 2.0, 1.0, false),
                spk(3, "中置 C", 0.0, 0.0, 2.0, 1.0, false),
                spk(4, "低频效果 LFE", 0.0, 0.0, 2.0, 0.0, true),
                spk(5, "左环绕 Ls", -110.0, 0.0, 2.0, 1.0, false),
                spk(6, "右环绕 Rs", 110.0, 0.0, 2.0, 1.0, false),
            ],
            Self::Octagon80 => {
                let mut list = Vec::with_capacity(8);
                for idx in 0..8 {
                    let az = -157.5 + (idx as f64) * 45.0;
                    list.push(spk(
                        (idx + 1) as u16,
                        match idx {
                            0 => "后左偏 BL",
                            1 => "左后 SLB",
                            2 => "左前 SLF",
                            3 => "前左偏 FL",
                            4 => "前右偏 FR",
                            5 => "右前 SRF",
                            6 => "右后 SRB",
                            _ => "后右偏 BR",
                        },
                        az,
                        0.0,
                        2.5,
                        1.0,
                        false,
                    ));
                }
                list
            }
            Self::Cube80 => vec![
                spk(
                    1,
                    "下层左前 DFL",
                    -45.0,
                    -35.264389682754654,
                    2.5,
                    1.0,
                    false,
                ),
                spk(
                    2,
                    "下层右前 DFR",
                    45.0,
                    -35.264389682754654,
                    2.5,
                    1.0,
                    false,
                ),
                spk(
                    3,
                    "下层左后 DBL",
                    -135.0,
                    -35.264389682754654,
                    2.5,
                    1.0,
                    false,
                ),
                spk(
                    4,
                    "下层右后 DBR",
                    135.0,
                    -35.264389682754654,
                    2.5,
                    1.0,
                    false,
                ),
                spk(
                    5,
                    "上层左前 UFL",
                    -45.0,
                    35.264389682754654,
                    2.5,
                    1.0,
                    false,
                ),
                spk(6, "上层右前 UFR", 45.0, 35.264389682754654, 2.5, 1.0, false),
                spk(
                    7,
                    "上层左后 UBL",
                    -135.0,
                    35.264389682754654,
                    2.5,
                    1.0,
                    false,
                ),
                spk(
                    8,
                    "上层右后 UBR",
                    135.0,
                    35.264389682754654,
                    2.5,
                    1.0,
                    false,
                ),
            ],
            Self::Atmos714 => vec![
                spk(1, "左前 L", -30.0, 0.0, 2.5, 1.0, false),
                spk(2, "右前 R", 30.0, 0.0, 2.5, 1.0, false),
                spk(3, "中置 C", 0.0, 0.0, 2.5, 1.0, false),
                spk(4, "低频效果 LFE", 0.0, 0.0, 2.5, 0.0, true),
                spk(5, "左侧环绕 Ls", -90.0, 0.0, 2.5, 1.0, false),
                spk(6, "右侧环绕 Rs", 90.0, 0.0, 2.5, 1.0, false),
                spk(7, "左后环绕 Lrs", -135.0, 0.0, 2.5, 1.0, false),
                spk(8, "右后环绕 Rrs", 135.0, 0.0, 2.5, 1.0, false),
                spk(9, "顶部左前 Tfl", -45.0, 45.0, 2.5, 1.0, false),
                spk(10, "顶部右前 Tfr", 45.0, 45.0, 2.5, 1.0, false),
                spk(11, "顶部左后 Tbl", -135.0, 45.0, 2.5, 1.0, false),
                spk(12, "顶部右后 Tbr", 135.0, 45.0, 2.5, 1.0, false),
            ],
            Self::Atmos916 => vec![
                spk(1, "左前 L", -30.0, 0.0, 2.5, 1.0, false),
                spk(2, "右前 R", 30.0, 0.0, 2.5, 1.0, false),
                spk(3, "中置 C", 0.0, 0.0, 2.5, 1.0, false),
                spk(4, "低频效果 LFE", 0.0, 0.0, 2.5, 0.0, true),
                spk(5, "左宽 Lw", -60.0, 0.0, 2.5, 1.0, false),
                spk(6, "右宽 Rw", 60.0, 0.0, 2.5, 1.0, false),
                spk(7, "左侧环绕 Ls", -90.0, 0.0, 2.5, 1.0, false),
                spk(8, "右侧环绕 Rs", 90.0, 0.0, 2.5, 1.0, false),
                spk(9, "左后环绕 Lrs", -135.0, 0.0, 2.5, 1.0, false),
                spk(10, "右后环绕 Rrs", 135.0, 0.0, 2.5, 1.0, false),
                spk(11, "顶部左前 Tfl", -45.0, 45.0, 2.5, 1.0, false),
                spk(12, "顶部右前 Tfr", 45.0, 45.0, 2.5, 1.0, false),
                spk(13, "顶部左中 Tml", -90.0, 45.0, 2.5, 1.0, false),
                spk(14, "顶部右中 Tmr", 90.0, 45.0, 2.5, 1.0, false),
                spk(15, "顶部左后 Tbl", -135.0, 45.0, 2.5, 1.0, false),
                spk(16, "顶部右后 Tbr", 135.0, 45.0, 2.5, 1.0, false),
            ],
            Self::Icosahedron12 => {
                let mut list = Vec::with_capacity(12);
                list.push(spk(1, "天顶 Z+", 0.0, 90.0, 3.0, 1.0, false));
                let ring_el = (0.5_f64).atan().to_degrees();
                for i in 0..5 {
                    let az = normalize_azimuth_deg((i as f64) * 72.0);
                    list.push(spk((i + 2) as u16, "上环", az, ring_el, 3.0, 1.0, false));
                }
                for i in 0..5 {
                    let az = normalize_azimuth_deg(36.0 + (i as f64) * 72.0);
                    list.push(spk((i + 7) as u16, "下环", az, -ring_el, 3.0, 1.0, false));
                }
                list.push(spk(12, "天底 Z-", 0.0, -90.0, 3.0, 1.0, false));
                list
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerDirection {
    pub id: u16,
    pub label: String,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
    pub quadrature_weight: f64,
    pub is_lfe: bool,
}

impl SpeakerDirection {
    pub fn unit_vector(&self) -> [f64; 3] {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        let x = clean_zero(cos_el * az.sin());
        let y = clean_zero(cos_el * az.cos());
        let z = clean_zero(el.sin());
        [x, y, z]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AcnChannelSpec {
    pub acn: usize,
    pub order: usize,
    pub degree: isize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualBandCrossoverSpec {
    pub crossover_hz: f64,
    pub sample_rate_hz: f64,
    pub topology: CrossoverTopology,
    pub low_band_mode: DecodeWeightingMode,
    pub high_band_mode: DecodeWeightingMode,
    pub high_band_trim_db: f64,
}

impl DualBandCrossoverSpec {
    pub fn default_for_order(order: AmbisonicOrder, sample_rate_hz: f64) -> Self {
        let crossover_hz = match order {
            AmbisonicOrder::First => 700.0,
            AmbisonicOrder::Second => 1100.0,
            AmbisonicOrder::Third => 1500.0,
            AmbisonicOrder::Fourth => 1900.0,
            AmbisonicOrder::Fifth => 2300.0,
            AmbisonicOrder::Sixth => 2700.0,
            AmbisonicOrder::Seventh => 3100.0,
        };
        Self {
            crossover_hz,
            sample_rate_hz,
            topology: CrossoverTopology::LinkwitzRiley4,
            low_band_mode: DecodeWeightingMode::Basic,
            high_band_mode: DecodeWeightingMode::MaxRe,
            high_band_trim_db: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), DecodeSpecError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz < 8000.0 {
            return Err(DecodeSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.crossover_hz.is_finite()
            || self.crossover_hz < 80.0
            || self.crossover_hz >= nyquist * 0.9
        {
            return Err(DecodeSpecError::InvalidCrossoverFrequency {
                crossover_hz: self.crossover_hz,
                nyquist_hz: nyquist,
            });
        }
        if self.low_band_mode == DecodeWeightingMode::DualBand
            || self.high_band_mode == DecodeWeightingMode::DualBand
        {
            return Err(DecodeSpecError::NestedDualBandNotAllowed);
        }
        if !self.high_band_trim_db.is_finite() || self.high_band_trim_db.abs() > 18.0 {
            return Err(DecodeSpecError::InvalidHighBandTrim {
                trim_db: self.high_band_trim_db,
            });
        }
        Ok(())
    }

    pub fn high_band_trim_linear(&self) -> f64 {
        10.0_f64.powf(self.high_band_trim_db / 20.0)
    }

    pub fn estimated_group_delay_samples(&self) -> usize {
        match self.topology {
            CrossoverTopology::LinkwitzRiley4 => 0,
            CrossoverTopology::LinearPhaseFir => {
                let cycles = 2.0;
                let half_len = (cycles * self.sample_rate_hz / self.crossover_hz).ceil() as usize;
                half_len.clamp(32, 4096)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrderWeightProfile {
    pub order: AmbisonicOrder,
    pub dimension: DimensionMode,
    pub mode: DecodeWeightingMode,
    pub normalization: GainNormalization,
    pub raw_weights: Vec<f64>,
    pub scaled_weights: Vec<f64>,
    pub energy_norm_factor: f64,
    pub amplitude_norm_factor: f64,
    pub theoretical_r_e: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecoderConfig {
    pub order: AmbisonicOrder,
    pub dimension: DimensionMode,
    pub ordering: ChannelOrdering,
    pub normalization_scheme: NormalizationScheme,
    pub weighting_mode: DecodeWeightingMode,
    pub gain_normalization: GainNormalization,
    pub custom_weights: Option<Vec<f64>>,
    pub dual_band: Option<DualBandCrossoverSpec>,
    pub speakers: Vec<SpeakerDirection>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecoderMatrix {
    pub speaker_ids: Vec<u16>,
    pub acn_channels: Vec<AcnChannelSpec>,
    pub coefficients: Vec<Vec<f64>>,
}

impl DecoderMatrix {
    pub fn speaker_count(&self) -> usize {
        self.speaker_ids.len()
    }

    pub fn channel_count(&self) -> usize {
        self.acn_channels.len()
    }

    pub fn decode_frame(&self, input_sh: &[f64]) -> Result<Vec<f64>, DecodeSpecError> {
        if input_sh.len() != self.channel_count() {
            return Err(DecodeSpecError::ChannelCountMismatch {
                expected: self.channel_count(),
                actual: input_sh.len(),
            });
        }
        for sample in input_sh {
            if !sample.is_finite() {
                return Err(DecodeSpecError::NonFiniteValue {
                    field: "输入球谐声道采样",
                });
            }
        }
        let mut out = Vec::with_capacity(self.speaker_count());
        for row in &self.coefficients {
            let mut sum = 0.0;
            for (coeff, sample) in row.iter().zip(input_sh.iter()) {
                sum += coeff * sample;
            }
            out.push(clean_zero(sum));
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledDecoderPlan {
    pub order: AmbisonicOrder,
    pub dimension: DimensionMode,
    pub ordering: ChannelOrdering,
    pub normalization_scheme: NormalizationScheme,
    pub weighting_mode: DecodeWeightingMode,
    pub gain_normalization: GainNormalization,
    pub primary_weights: OrderWeightProfile,
    pub high_band_weights: Option<OrderWeightProfile>,
    pub dual_band: Option<DualBandCrossoverSpec>,
    pub low_matrix: DecoderMatrix,
    pub high_matrix: Option<DecoderMatrix>,
    pub lfe_speaker_ids: BTreeSet<u16>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectionQualityMetrics {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub pressure_sum: f64,
    pub energy_sum: f64,
    pub r_v_magnitude: f64,
    pub r_e_magnitude: f64,
    pub r_v_angle_error_deg: f64,
    pub r_e_angle_error_deg: f64,
    pub front_back_ratio_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecoderQualityReport {
    pub sample_count: usize,
    pub mean_r_v: f64,
    pub mean_r_e: f64,
    pub min_r_e: f64,
    pub max_r_e_angle_error_deg: f64,
    pub mean_energy_db: f64,
    pub energy_spread_db: f64,
    pub directions: Vec<DirectionQualityMetrics>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecodeSpecRegistry {
    pub plans: BTreeMap<String, CompiledDecoderPlan>,
}

impl DecodeSpecRegistry {
    pub fn new() -> Self {
        Self {
            plans: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, key: &str, config: &DecoderConfig) -> Result<u64, DecodeSpecError> {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            return Err(DecodeSpecError::EmptyRegistryKey);
        }
        let plan = compile_decoder_plan(config)?;
        let fp = plan.fingerprint_fnv1a64;
        self.plans.insert(trimmed.to_string(), plan);
        Ok(fp)
    }

    pub fn get(&self, key: &str) -> Option<&CompiledDecoderPlan> {
        self.plans.get(key)
    }

    pub fn len(&self) -> usize {
        self.plans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plans.is_empty()
    }
}

impl Default for DecodeSpecRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DecodeSpecError {
    UnsupportedOrder {
        order: usize,
    },
    IncompatibleNormalization {
        scheme: NormalizationScheme,
        dimension: DimensionMode,
        order: AmbisonicOrder,
    },
    InvalidCustomWeightCount {
        expected: usize,
        actual: usize,
    },
    InvalidCustomWeightValue {
        order_index: usize,
        value: f64,
    },
    MissingCustomWeights,
    MissingDualBandSpec,
    NestedDualBandNotAllowed,
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidCrossoverFrequency {
        crossover_hz: f64,
        nyquist_hz: f64,
    },
    InvalidHighBandTrim {
        trim_db: f64,
    },
    TooManySpeakers {
        count: usize,
        max_allowed: usize,
    },
    InsufficientActiveSpeakers {
        active: usize,
        minimum_required: usize,
    },
    DuplicateSpeakerId {
        speaker_id: u16,
    },
    InvalidSpeakerDirection {
        speaker_id: u16,
        field: &'static str,
        value: f64,
    },
    ChannelCountMismatch {
        expected: usize,
        actual: usize,
    },
    NonFiniteValue {
        field: &'static str,
    },
    EmptyRegistryKey,
}

impl DecodeSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::UnsupportedOrder { .. } => "不支持的 Ambisonics 阶次（仅支持 1 至 7 阶）",
            Self::IncompatibleNormalization { .. } => "归一化方案与声场维度或阶次不兼容",
            Self::InvalidCustomWeightCount { .. } => "自定义阶次权重数组长度必须等于阶次加一",
            Self::InvalidCustomWeightValue { .. } => "自定义阶次权重必须为有限非负实数",
            Self::MissingCustomWeights => "使用自定义加权模式时必须提供阶次权重数组",
            Self::MissingDualBandSpec => "使用双频带混合加权模式时必须提供分频规范参数",
            Self::NestedDualBandNotAllowed => "双频带高低频子模式不能再次设置为双频带混合加权",
            Self::InvalidSampleRate { .. } => "采样率必须为有限值且不低于 8000 Hz",
            Self::InvalidCrossoverFrequency { .. } => "双频带分频频率超出有效范围",
            Self::InvalidHighBandTrim { .. } => "高频段增益微调超出允许范围（±18 dB）",
            Self::TooManySpeakers { .. } => "扬声器数量超出最大上限（64 路）",
            Self::InsufficientActiveSpeakers { .. } => "有效（非 LFE）扬声器数量不足以支持解码",
            Self::DuplicateSpeakerId { .. } => "扬声器阵列中存在重复的扬声器编号",
            Self::InvalidSpeakerDirection { .. } => "扬声器方位角、仰角、距离或积分权重非法",
            Self::ChannelCountMismatch { .. } => "输入球谐声道数量与解码矩阵维度不匹配",
            Self::NonFiniteValue { .. } => "数值计算或输入中包含非有限数（NaN 或无穷大）",
            Self::EmptyRegistryKey => "解码器规范注册键名不能为空",
        }
    }
}

impl fmt::Display for DecodeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedOrder { order } => {
                write!(f, "{}（实际值：{}）", self.message_zh(), order)
            }
            Self::IncompatibleNormalization {
                scheme,
                dimension,
                order,
            } => write!(
                f,
                "{}（{} / {} / {}）",
                self.message_zh(),
                scheme.label_zh(),
                dimension.label_zh(),
                order.label_zh()
            ),
            Self::InvalidCustomWeightCount { expected, actual } => write!(
                f,
                "{}（期望：{}，实际：{}）",
                self.message_zh(),
                expected,
                actual
            ),
            Self::InvalidCustomWeightValue { order_index, value } => write!(
                f,
                "{}（阶次 {}，值：{:.6}）",
                self.message_zh(),
                order_index,
                value
            ),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "{}（{} Hz）", self.message_zh(), sample_rate_hz)
            }
            Self::InvalidCrossoverFrequency {
                crossover_hz,
                nyquist_hz,
            } => write!(
                f,
                "{}（分频：{:.1} Hz，奈奎斯特：{:.1} Hz）",
                self.message_zh(),
                crossover_hz,
                nyquist_hz
            ),
            Self::InvalidHighBandTrim { trim_db } => {
                write!(f, "{}（{:.2} dB）", self.message_zh(), trim_db)
            }
            Self::TooManySpeakers { count, max_allowed } => write!(
                f,
                "{}（实际：{}，上限：{}）",
                self.message_zh(),
                count,
                max_allowed
            ),
            Self::InsufficientActiveSpeakers {
                active,
                minimum_required,
            } => write!(
                f,
                "{}（实际有效：{}，最少需要：{}）",
                self.message_zh(),
                active,
                minimum_required
            ),
            Self::DuplicateSpeakerId { speaker_id } => {
                write!(f, "{}（编号：{}）", self.message_zh(), speaker_id)
            }
            Self::InvalidSpeakerDirection {
                speaker_id,
                field,
                value,
            } => write!(
                f,
                "{}（扬声器 {}，字段：{}，值：{:.4}）",
                self.message_zh(),
                speaker_id,
                field,
                value
            ),
            Self::ChannelCountMismatch { expected, actual } => write!(
                f,
                "{}（期望：{}，实际：{}）",
                self.message_zh(),
                expected,
                actual
            ),
            Self::NonFiniteValue { field } => write!(f, "{}（字段：{}）", self.message_zh(), field),
            Self::MissingCustomWeights
            | Self::MissingDualBandSpec
            | Self::NestedDualBandNotAllowed
            | Self::EmptyRegistryKey => f.write_str(self.message_zh()),
        }
    }
}

impl Error for DecodeSpecError {}

pub fn build_acn_channels(order: AmbisonicOrder, dimension: DimensionMode) -> Vec<AcnChannelSpec> {
    let n = order.as_usize();
    match dimension {
        DimensionMode::Horizontal2D => {
            let mut channels = Vec::with_capacity(2 * n + 1);
            channels.push(AcnChannelSpec {
                acn: 0,
                order: 0,
                degree: 0,
            });
            let mut idx = 1;
            for l in 1..=n {
                channels.push(AcnChannelSpec {
                    acn: idx,
                    order: l,
                    degree: -(l as isize),
                });
                idx += 1;
                channels.push(AcnChannelSpec {
                    acn: idx,
                    order: l,
                    degree: l as isize,
                });
                idx += 1;
            }
            channels
        }
        DimensionMode::Full3D => {
            let mut channels = Vec::with_capacity((n + 1) * (n + 1));
            for l in 0..=n {
                let li = l as isize;
                for m in -li..=li {
                    let acn = (li * li + li + m) as usize;
                    channels.push(AcnChannelSpec {
                        acn,
                        order: l,
                        degree: m,
                    });
                }
            }
            channels
        }
    }
}

pub fn legendre_poly(order: usize, x: f64) -> f64 {
    if order == 0 {
        return 1.0;
    }
    if order == 1 {
        return x;
    }
    let mut p_prev = 1.0;
    let mut p_curr = x;
    for k in 1..order {
        let kf = k as f64;
        let p_next = ((2.0 * kf + 1.0) * x * p_curr - kf * p_prev) / (kf + 1.0);
        p_prev = p_curr;
        p_curr = p_next;
    }
    p_curr
}

fn legendre_poly_deriv(order: usize, x: f64) -> f64 {
    if order == 0 {
        return 0.0;
    }
    let denom = x * x - 1.0;
    if denom.abs() < EPS_ZERO {
        let n = order as f64;
        let mag = 0.5 * n * (n + 1.0);
        return if x >= 0.0 {
            mag
        } else if order % 2 == 1 {
            mag
        } else {
            -mag
        };
    }
    let n = order as f64;
    n * (x * legendre_poly(order, x) - legendre_poly(order - 1, x)) / denom
}

pub fn largest_legendre_root(degree: usize) -> f64 {
    if degree == 0 {
        return 0.0;
    }
    if degree == 1 {
        return 0.0;
    }
    let nf = degree as f64;
    let mut x = (PI * (nf - 0.25) / (nf + 0.5)).cos().abs();
    let guess_angle = (137.9_f64 / (nf - 1.0 + 1.51)).to_radians();
    let guess_cos = guess_angle.cos();
    if guess_cos > 0.0 && guess_cos < 1.0 {
        x = guess_cos;
    }
    for _ in 0..64 {
        let f = legendre_poly(degree, x);
        let df = legendre_poly_deriv(degree, x);
        if df.abs() < 1e-15 {
            break;
        }
        let next = (x - f / df).clamp(0.0, 1.0 - 1e-15);
        if (next - x).abs() < 1e-14 {
            return next;
        }
        x = next;
    }
    x
}

pub fn associated_legendre_positive(order: usize, abs_m: usize, x: f64) -> f64 {
    if abs_m > order {
        return 0.0;
    }
    let mut pmm = 1.0;
    if abs_m > 0 {
        let somx2 = ((1.0 - x) * (1.0 + x)).max(0.0).sqrt();
        let mut fact = 1.0;
        for _ in 1..=abs_m {
            pmm *= fact * somx2;
            fact += 2.0;
        }
    }
    if order == abs_m {
        return pmm;
    }
    let mut pmmp1 = x * (2 * abs_m + 1) as f64 * pmm;
    if order == abs_m + 1 {
        return pmmp1;
    }
    let mut pll = 0.0;
    for ll in (abs_m + 2)..=order {
        let llf = ll as f64;
        let mf = abs_m as f64;
        pll = ((2.0 * llf - 1.0) * x * pmmp1 - (llf + mf - 1.0) * pmm) / (llf - mf);
        pmm = pmmp1;
        pmmp1 = pll;
    }
    pll
}

pub fn factorial(n: usize) -> f64 {
    let mut acc = 1.0;
    for i in 2..=n {
        acc *= i as f64;
    }
    acc
}

pub fn normalization_factor_from_sn3d(order: usize, scheme: NormalizationScheme) -> f64 {
    match scheme {
        NormalizationScheme::Sn3d | NormalizationScheme::Sn2d => 1.0,
        NormalizationScheme::N3d => ((2 * order + 1) as f64).sqrt(),
        NormalizationScheme::N2d => {
            if order == 0 {
                1.0
            } else {
                2.0_f64.sqrt()
            }
        }
        NormalizationScheme::Fuma => match order {
            0 => std::f64::consts::FRAC_1_SQRT_2,
            1 => 1.0,
            2 => 0.816496580927726,
            3 => 0.7261843774138907,
            _ => 1.0,
        },
    }
}

pub fn eval_real_sh(
    spec: AcnChannelSpec,
    azimuth_deg: f64,
    elevation_deg: f64,
    scheme: NormalizationScheme,
) -> f64 {
    let az = azimuth_deg.to_radians();
    let el = elevation_deg.to_radians();
    let l = spec.order;
    let m = spec.degree;
    let abs_m = m.unsigned_abs();
    let sin_el = el.sin();

    let sn_norm = if abs_m == 0 {
        1.0
    } else {
        (2.0 * factorial(l - abs_m) / factorial(l + abs_m)).sqrt()
    };
    let plm = associated_legendre_positive(l, abs_m, sin_el);
    let trig = if m > 0 {
        (abs_m as f64 * az).cos()
    } else if m < 0 {
        (abs_m as f64 * az).sin()
    } else {
        1.0
    };
    let sn3d_val = sn_norm * plm * trig;
    let scheme_scale = normalization_factor_from_sn3d(l, scheme);
    clean_zero(sn3d_val * scheme_scale)
}

pub fn compute_raw_order_weights(
    order: AmbisonicOrder,
    dimension: DimensionMode,
    mode: DecodeWeightingMode,
    custom_weights: Option<&[f64]>,
) -> Result<(Vec<f64>, f64), DecodeSpecError> {
    let n = order.as_usize();
    if n > MAX_SUPPORTED_ORDER {
        return Err(DecodeSpecError::UnsupportedOrder { order: n });
    }
    match mode {
        DecodeWeightingMode::Basic => Ok((
            vec![1.0; n + 1],
            theoretical_r_e_for_mode(n, dimension, mode),
        )),
        DecodeWeightingMode::MaxRe => match dimension {
            DimensionMode::Full3D => {
                let x0 = largest_legendre_root(n + 1);
                let mut weights = Vec::with_capacity(n + 1);
                for l in 0..=n {
                    weights.push(clean_zero(legendre_poly(l, x0)));
                }
                Ok((weights, x0))
            }
            DimensionMode::Horizontal2D => {
                let denom = (2 * n + 2) as f64;
                let mut weights = Vec::with_capacity(n + 1);
                for l in 0..=n {
                    weights.push(clean_zero(((l as f64) * PI / denom).cos()));
                }
                let r_e = (PI / denom).cos();
                Ok((weights, r_e))
            }
        },
        DecodeWeightingMode::InPhase => {
            let n_fact_sq = {
                let f = factorial(n);
                f * f
            };
            let mut weights = Vec::with_capacity(n + 1);
            for l in 0..=n {
                let denom = factorial(n - l) * factorial(n + l);
                weights.push(clean_zero(n_fact_sq / denom));
            }
            let r_e = theoretical_r_e_for_mode(n, dimension, mode);
            Ok((weights, r_e))
        }
        DecodeWeightingMode::Custom => {
            let provided = custom_weights.ok_or(DecodeSpecError::MissingCustomWeights)?;
            if provided.len() != n + 1 {
                return Err(DecodeSpecError::InvalidCustomWeightCount {
                    expected: n + 1,
                    actual: provided.len(),
                });
            }
            let mut weights = Vec::with_capacity(n + 1);
            for (idx, &w) in provided.iter().enumerate() {
                if !w.is_finite() || w < 0.0 {
                    return Err(DecodeSpecError::InvalidCustomWeightValue {
                        order_index: idx,
                        value: w,
                    });
                }
                weights.push(clean_zero(w));
            }
            Ok((weights, 0.0))
        }
        DecodeWeightingMode::DualBand => Err(DecodeSpecError::NestedDualBandNotAllowed),
    }
}

pub fn build_order_weight_profile(
    order: AmbisonicOrder,
    dimension: DimensionMode,
    mode: DecodeWeightingMode,
    normalization: GainNormalization,
    custom_weights: Option<&[f64]>,
) -> Result<OrderWeightProfile, DecodeSpecError> {
    let (raw_weights, theoretical_r_e) =
        compute_raw_order_weights(order, dimension, mode, custom_weights)?;
    let (energy_sum, energy_weighted_sum, amp_sum, amp_weighted_sum) =
        order_sums(dimension, &raw_weights);

    let energy_norm_factor = if energy_weighted_sum > EPS_ZERO {
        (energy_sum / energy_weighted_sum).sqrt()
    } else {
        1.0
    };
    let amplitude_norm_factor = if amp_weighted_sum > EPS_ZERO {
        amp_sum / amp_weighted_sum
    } else {
        1.0
    };
    let zero_order_scale = if raw_weights[0] > EPS_ZERO {
        1.0 / raw_weights[0]
    } else {
        1.0
    };

    let scale = match normalization {
        GainNormalization::None => 1.0,
        GainNormalization::UnitZeroOrder => zero_order_scale,
        GainNormalization::PreserveEnergy => energy_norm_factor,
        GainNormalization::PreserveAmplitude => amplitude_norm_factor,
    };

    let scaled_weights = raw_weights.iter().map(|w| clean_zero(w * scale)).collect();

    Ok(OrderWeightProfile {
        order,
        dimension,
        mode,
        normalization,
        raw_weights,
        scaled_weights,
        energy_norm_factor,
        amplitude_norm_factor,
        theoretical_r_e,
    })
}

pub fn compile_decoder_plan(
    config: &DecoderConfig,
) -> Result<CompiledDecoderPlan, DecodeSpecError> {
    if !config
        .normalization_scheme
        .is_compatible_with(config.dimension, config.order)
    {
        return Err(DecodeSpecError::IncompatibleNormalization {
            scheme: config.normalization_scheme,
            dimension: config.dimension,
            order: config.order,
        });
    }

    let (active_speakers, lfe_speaker_ids) =
        validate_and_partition_speakers(&config.speakers, config.dimension)?;

    let (primary_weights, high_band_weights, dual_band) = match config.weighting_mode {
        DecodeWeightingMode::DualBand => {
            let db = config
                .dual_band
                .clone()
                .ok_or(DecodeSpecError::MissingDualBandSpec)?;
            db.validate()?;
            let low = build_order_weight_profile(
                config.order,
                config.dimension,
                db.low_band_mode,
                config.gain_normalization,
                config.custom_weights.as_deref(),
            )?;
            let high = build_order_weight_profile(
                config.order,
                config.dimension,
                db.high_band_mode,
                config.gain_normalization,
                config.custom_weights.as_deref(),
            )?;
            (low, Some(high), Some(db))
        }
        other => {
            let primary = build_order_weight_profile(
                config.order,
                config.dimension,
                other,
                config.gain_normalization,
                config.custom_weights.as_deref(),
            )?;
            (primary, None, None)
        }
    };

    let acn_channels = build_acn_channels(config.order, config.dimension);
    let low_matrix = build_weighted_sampling_matrix(
        &active_speakers,
        &acn_channels,
        &primary_weights.scaled_weights,
        config.normalization_scheme,
        1.0,
    );

    let high_matrix = match (&high_band_weights, &dual_band) {
        (Some(high_prof), Some(db)) => Some(build_weighted_sampling_matrix(
            &active_speakers,
            &acn_channels,
            &high_prof.scaled_weights,
            config.normalization_scheme,
            db.high_band_trim_linear(),
        )),
        _ => None,
    };

    let fp = compute_plan_fingerprint(
        config,
        &primary_weights,
        high_band_weights.as_ref(),
        &low_matrix,
        high_matrix.as_ref(),
        &lfe_speaker_ids,
    );

    Ok(CompiledDecoderPlan {
        order: config.order,
        dimension: config.dimension,
        ordering: config.ordering,
        normalization_scheme: config.normalization_scheme,
        weighting_mode: config.weighting_mode,
        gain_normalization: config.gain_normalization,
        primary_weights,
        high_band_weights,
        dual_band,
        low_matrix,
        high_matrix,
        lfe_speaker_ids,
        fingerprint_fnv1a64: fp,
    })
}

pub fn evaluate_decoder_quality(
    plan: &CompiledDecoderPlan,
    speakers: &[SpeakerDirection],
    test_directions: &[(f64, f64)],
    use_high_band: bool,
) -> Result<DecoderQualityReport, DecodeSpecError> {
    let matrix = if use_high_band {
        plan.high_matrix.as_ref().unwrap_or(&plan.low_matrix)
    } else {
        &plan.low_matrix
    };

    let mut speaker_map: BTreeMap<u16, [f64; 3]> = BTreeMap::new();
    for s in speakers {
        if !s.is_lfe {
            speaker_map.insert(s.id, s.unit_vector());
        }
    }

    let mut directions = Vec::with_capacity(test_directions.len());
    let mut sum_rv = 0.0;
    let mut sum_re = 0.0;
    let mut min_re = 1.0_f64;
    let mut max_re_err = 0.0_f64;
    let mut energies_db = Vec::with_capacity(test_directions.len());

    for &(az_deg, el_deg) in test_directions {
        if !az_deg.is_finite() || !el_deg.is_finite() {
            return Err(DecodeSpecError::NonFiniteValue {
                field: "测试方向角度",
            });
        }
        let target_vec = direction_unit_vector(az_deg, el_deg);
        let mut sh = Vec::with_capacity(matrix.channel_count());
        for ch in &matrix.acn_channels {
            sh.push(eval_real_sh(*ch, az_deg, el_deg, plan.normalization_scheme));
        }
        let gains = matrix.decode_frame(&sh)?;

        let mut p_sum = 0.0;
        let mut e_sum = 0.0;
        let mut rv = [0.0_f64; 3];
        let mut re = [0.0_f64; 3];
        let mut front_e = 0.0;
        let mut back_e = 0.0;

        for (spk_idx, &g) in gains.iter().enumerate() {
            let spk_id = matrix.speaker_ids[spk_idx];
            let Some(&u) = speaker_map.get(&spk_id) else {
                continue;
            };
            let g2 = g * g;
            p_sum += g;
            e_sum += g2;
            rv[0] += g * u[0];
            rv[1] += g * u[1];
            rv[2] += g * u[2];
            re[0] += g2 * u[0];
            re[1] += g2 * u[1];
            re[2] += g2 * u[2];
            let dot = u[0] * target_vec[0] + u[1] * target_vec[1] + u[2] * target_vec[2];
            if dot >= 0.0 {
                front_e += g2;
            } else {
                back_e += g2;
            }
        }

        let rv_vec = if p_sum.abs() > EPS_ZERO {
            [rv[0] / p_sum, rv[1] / p_sum, rv[2] / p_sum]
        } else {
            [0.0, 0.0, 0.0]
        };
        let re_vec = if e_sum > EPS_ZERO {
            [re[0] / e_sum, re[1] / e_sum, re[2] / e_sum]
        } else {
            [0.0, 0.0, 0.0]
        };

        let rv_mag = vec_norm(rv_vec);
        let re_mag = vec_norm(re_vec);
        let rv_err = vec_angle_deg(rv_vec, target_vec);
        let re_err = vec_angle_deg(re_vec, target_vec);
        let fb_db = if back_e > EPS_ZERO {
            10.0 * (front_e.max(EPS_ZERO) / back_e).log10()
        } else {
            60.0
        };
        let e_db = 10.0 * e_sum.max(EPS_ZERO).log10();

        sum_rv += rv_mag;
        sum_re += re_mag;
        if re_mag < min_re {
            min_re = re_mag;
        }
        if re_err > max_re_err {
            max_re_err = re_err;
        }
        energies_db.push(e_db);

        directions.push(DirectionQualityMetrics {
            azimuth_deg: az_deg,
            elevation_deg: el_deg,
            pressure_sum: clean_zero(p_sum),
            energy_sum: clean_zero(e_sum),
            r_v_magnitude: clean_zero(rv_mag),
            r_e_magnitude: clean_zero(re_mag),
            r_v_angle_error_deg: clean_zero(rv_err),
            r_e_angle_error_deg: clean_zero(re_err),
            front_back_ratio_db: clean_zero(fb_db),
        });
    }

    let count = directions.len();
    let (mean_rv, mean_re, mean_e_db, spread_db) = if count == 0 {
        (0.0, 0.0, 0.0, 0.0)
    } else {
        let mut min_e = energies_db[0];
        let mut max_e = energies_db[0];
        let mut sum_e = 0.0;
        for &e in &energies_db {
            sum_e += e;
            if e < min_e {
                min_e = e;
            }
            if e > max_e {
                max_e = e;
            }
        }
        (
            sum_rv / count as f64,
            sum_re / count as f64,
            sum_e / count as f64,
            max_e - min_e,
        )
    };

    Ok(DecoderQualityReport {
        sample_count: count,
        mean_r_v: clean_zero(mean_rv),
        mean_r_e: clean_zero(mean_re),
        min_r_e: if count == 0 { 0.0 } else { clean_zero(min_re) },
        max_r_e_angle_error_deg: clean_zero(max_re_err),
        mean_energy_db: clean_zero(mean_e_db),
        energy_spread_db: clean_zero(spread_db),
        directions,
    })
}

fn theoretical_r_e_for_mode(
    order: usize,
    dimension: DimensionMode,
    mode: DecodeWeightingMode,
) -> f64 {
    match mode {
        DecodeWeightingMode::Basic => match dimension {
            DimensionMode::Horizontal2D => {
                let n = order as f64;
                (2.0 * n) / (2.0 * n + 1.0)
            }
            DimensionMode::Full3D => {
                let n = order as f64;
                (n * (n + 2.0)) / ((n + 1.0) * (n + 1.0))
            }
        },
        DecodeWeightingMode::MaxRe => match dimension {
            DimensionMode::Horizontal2D => (PI / (2 * order + 2) as f64).cos(),
            DimensionMode::Full3D => largest_legendre_root(order + 1),
        },
        DecodeWeightingMode::InPhase => match dimension {
            DimensionMode::Horizontal2D => {
                let n = order as f64;
                (2.0 * n) / (2.0 * n + 1.0)
            }
            DimensionMode::Full3D => {
                let n = order as f64;
                (n + 1.0) / (n + 2.0)
            }
        },
        DecodeWeightingMode::DualBand | DecodeWeightingMode::Custom => 0.0,
    }
}

fn order_sums(dimension: DimensionMode, weights: &[f64]) -> (f64, f64, f64, f64) {
    let mut energy_sum = 0.0;
    let mut energy_weighted = 0.0;
    let mut amp_sum = 0.0;
    let mut amp_weighted = 0.0;
    for (l, &g) in weights.iter().enumerate() {
        let mult = match dimension {
            DimensionMode::Horizontal2D => {
                if l == 0 {
                    1.0
                } else {
                    2.0
                }
            }
            DimensionMode::Full3D => (2 * l + 1) as f64,
        };
        energy_sum += mult;
        energy_weighted += mult * g * g;
        amp_sum += mult;
        amp_weighted += mult * g;
    }
    (energy_sum, energy_weighted, amp_sum, amp_weighted)
}

fn validate_and_partition_speakers(
    speakers: &[SpeakerDirection],
    dimension: DimensionMode,
) -> Result<(Vec<SpeakerDirection>, BTreeSet<u16>), DecodeSpecError> {
    if speakers.len() > MAX_SPEAKER_COUNT {
        return Err(DecodeSpecError::TooManySpeakers {
            count: speakers.len(),
            max_allowed: MAX_SPEAKER_COUNT,
        });
    }
    let mut seen_ids = BTreeSet::new();
    let mut active = Vec::new();
    let mut lfe_ids = BTreeSet::new();

    for s in speakers {
        if !seen_ids.insert(s.id) {
            return Err(DecodeSpecError::DuplicateSpeakerId { speaker_id: s.id });
        }
        if !s.azimuth_deg.is_finite() || s.azimuth_deg.abs() > 360.0 {
            return Err(DecodeSpecError::InvalidSpeakerDirection {
                speaker_id: s.id,
                field: "方位角",
                value: s.azimuth_deg,
            });
        }
        if !s.elevation_deg.is_finite() || s.elevation_deg.abs() > 90.0 {
            return Err(DecodeSpecError::InvalidSpeakerDirection {
                speaker_id: s.id,
                field: "仰角",
                value: s.elevation_deg,
            });
        }
        if !s.distance_m.is_finite() || s.distance_m <= 0.0 || s.distance_m > 100.0 {
            return Err(DecodeSpecError::InvalidSpeakerDirection {
                speaker_id: s.id,
                field: "距离",
                value: s.distance_m,
            });
        }
        if !s.quadrature_weight.is_finite() || s.quadrature_weight < 0.0 {
            return Err(DecodeSpecError::InvalidSpeakerDirection {
                speaker_id: s.id,
                field: "积分权重",
                value: s.quadrature_weight,
            });
        }
        if s.is_lfe {
            lfe_ids.insert(s.id);
        } else {
            active.push(s.clone());
        }
    }

    let minimum_required = match dimension {
        DimensionMode::Horizontal2D => 2,
        DimensionMode::Full3D => 4,
    };
    if active.len() < minimum_required {
        return Err(DecodeSpecError::InsufficientActiveSpeakers {
            active: active.len(),
            minimum_required,
        });
    }

    active.sort_by_key(|s| s.id);
    Ok((active, lfe_ids))
}

fn build_weighted_sampling_matrix(
    active_speakers: &[SpeakerDirection],
    acn_channels: &[AcnChannelSpec],
    order_weights: &[f64],
    scheme: NormalizationScheme,
    extra_gain: f64,
) -> DecoderMatrix {
    let spk_count = active_speakers.len();
    let total_weight: f64 = active_speakers.iter().map(|s| s.quadrature_weight).sum();
    let norm_denom = if total_weight > EPS_ZERO {
        total_weight
    } else {
        spk_count as f64
    };

    let speaker_ids = active_speakers.iter().map(|s| s.id).collect();
    let mut coefficients = Vec::with_capacity(spk_count);

    for spk_dir in active_speakers {
        let q_scale = if total_weight > EPS_ZERO {
            spk_dir.quadrature_weight / norm_denom
        } else {
            1.0 / norm_denom
        };
        let mut row = Vec::with_capacity(acn_channels.len());
        for ch in acn_channels {
            let sh_val = eval_real_sh(*ch, spk_dir.azimuth_deg, spk_dir.elevation_deg, scheme);
            let w_l = order_weights.get(ch.order).copied().unwrap_or(0.0);
            let coeff = sh_val * w_l * q_scale * extra_gain;
            row.push(clean_zero(coeff));
        }
        coefficients.push(row);
    }

    DecoderMatrix {
        speaker_ids,
        acn_channels: acn_channels.to_vec(),
        coefficients,
    }
}

fn compute_plan_fingerprint(
    config: &DecoderConfig,
    primary: &OrderWeightProfile,
    high: Option<&OrderWeightProfile>,
    low_matrix: &DecoderMatrix,
    high_matrix: Option<&DecoderMatrix>,
    lfe_ids: &BTreeSet<u16>,
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv_mix_u64(h, config.order.as_usize() as u64);
    h = fnv_mix_u64(h, config.dimension as u64);
    h = fnv_mix_u64(h, config.ordering as u64);
    h = fnv_mix_u64(h, config.normalization_scheme as u64);
    h = fnv_mix_u64(h, config.weighting_mode as u64);
    h = fnv_mix_u64(h, config.gain_normalization as u64);
    for &w in &primary.scaled_weights {
        h = fnv_mix_f64(h, w);
    }
    if let Some(hp) = high {
        for &w in &hp.scaled_weights {
            h = fnv_mix_f64(h, w);
        }
    }
    for &id in &low_matrix.speaker_ids {
        h = fnv_mix_u64(h, id as u64);
    }
    for row in &low_matrix.coefficients {
        for &v in row {
            h = fnv_mix_f64(h, v);
        }
    }
    if let Some(hm) = high_matrix {
        for row in &hm.coefficients {
            for &v in row {
                h = fnv_mix_f64(h, v);
            }
        }
    }
    for &id in lfe_ids {
        h = fnv_mix_u64(h, id as u64);
    }
    h
}

fn fnv_mix_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_mix_f64(hash: u64, value: f64) -> u64 {
    let bits = clean_zero(value).to_bits();
    fnv_mix_u64(hash, bits)
}

fn spk(
    id: u16,
    label: &str,
    azimuth_deg: f64,
    elevation_deg: f64,
    distance_m: f64,
    quadrature_weight: f64,
    is_lfe: bool,
) -> SpeakerDirection {
    SpeakerDirection {
        id,
        label: label.to_string(),
        azimuth_deg,
        elevation_deg,
        distance_m,
        quadrature_weight,
        is_lfe,
    }
}

fn normalize_azimuth_deg(az: f64) -> f64 {
    let mut a = az;
    while a > 180.0 {
        a -= 360.0;
    }
    while a <= -180.0 {
        a += 360.0;
    }
    clean_zero(a)
}

fn direction_unit_vector(azimuth_deg: f64, elevation_deg: f64) -> [f64; 3] {
    let az = azimuth_deg.to_radians();
    let el = elevation_deg.to_radians();
    let cos_el = el.cos();
    [
        clean_zero(cos_el * az.sin()),
        clean_zero(cos_el * az.cos()),
        clean_zero(el.sin()),
    ]
}

fn vec_norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn vec_angle_deg(a: [f64; 3], b: [f64; 3]) -> f64 {
    let na = vec_norm(a);
    let nb = vec_norm(b);
    if na < EPS_ZERO || nb < EPS_ZERO {
        return 180.0;
    }
    let dot = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / (na * nb);
    dot.clamp(-1.0, 1.0).acos().to_degrees()
}

fn clean_zero(v: f64) -> f64 {
    if v == 0.0 {
        0.0
    } else if v.abs() < 1e-15 {
        0.0
    } else {
        v
    }
}

#[cfg(test)]
mod tests;
