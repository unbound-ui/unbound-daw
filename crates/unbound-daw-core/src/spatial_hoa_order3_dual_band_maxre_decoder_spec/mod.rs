use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

const HOA_ORDER: usize = 3;
const HOA_CHANNELS: usize = 16;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 80.0;
const MAX_CROSSOVER_HZ: f64 = 4_000.0;
const DEFAULT_CROSSOVER_HZ: f64 = 450.0;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const DEFAULT_HEAD_RADIUS_M: f64 = 0.0875;
const MIN_SPEED_OF_SOUND_MPS: f64 = 300.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 380.0;
const MIN_SPEAKER_DISTANCE_M: f64 = 0.25;
const MAX_SPEAKER_DISTANCE_M: f64 = 50.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const MAX_SPEAKERS: usize = 64;
const MAX_REGULARIZATION: f64 = 10.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const EPS: f64 = 1.0e-12;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const MAX_DELAY_SAMPLES: usize = 4096;

pub fn hoa_order() -> usize {
    HOA_ORDER
}

pub fn hoa_channel_count() -> usize {
    HOA_CHANNELS
}

pub fn acn_index(degree: usize, order: isize) -> Result<usize, HoaDecoderError> {
    if degree > HOA_ORDER {
        return Err(HoaDecoderError::UnsupportedOrder {
            degree,
            max_degree: HOA_ORDER,
        });
    }
    let d_isize = degree as isize;
    if order < -d_isize || order > d_isize {
        return Err(HoaDecoderError::InvalidHarmonicOrder { degree, order });
    }
    Ok((d_isize * d_isize + d_isize + order) as usize)
}

pub fn acn_to_degree_order(acn: usize) -> Result<(usize, isize), HoaDecoderError> {
    if acn >= HOA_CHANNELS {
        return Err(HoaDecoderError::ChannelIndexOutOfRange {
            index: acn,
            max_channels: HOA_CHANNELS,
        });
    }
    let mut degree = 0usize;
    while (degree + 1) * (degree + 1) <= acn {
        degree += 1;
    }
    let center = (degree * degree + degree) as isize;
    let order = acn as isize - center;
    Ok((degree, order))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalizationConvention {
    Sn3d,
    N3d,
    Fuma,
}

impl NormalizationConvention {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sn3d => "SN3D（施密特半归一化）",
            Self::N3d => "N3D（三维全正交归一化）",
            Self::Fuma => "FuMa（传统傅里叶-马洛斯兼容）",
        }
    }

    pub fn degree_scale_from_sn3d(self, degree: usize) -> f64 {
        match self {
            Self::Sn3d => 1.0,
            Self::N3d => ((2 * degree + 1) as f64).sqrt(),
            Self::Fuma => match degree {
                0 => std::f64::consts::FRAC_1_SQRT_2,
                1 => 1.0,
                2 => 0.5_f64.sqrt(),
                3 => 0.4_f64.sqrt(),
                _ => 1.0,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BandWeightingMode {
    Basic,
    MaxReExact,
    MaxReZotterApprox,
    InPhase,
}

impl BandWeightingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Basic => "Basic（基础速度矢量优化）",
            Self::MaxReExact => "Max-rE 精确勒让德根权重",
            Self::MaxReZotterApprox => "Max-rE Zotter 余弦近似权重",
            Self::InPhase => "In-Phase（同相零旁瓣权重）",
        }
    }

    pub fn order_weights(self) -> [f64; HOA_ORDER + 1] {
        match self {
            Self::Basic => [1.0, 1.0, 1.0, 1.0],
            Self::MaxReExact => {
                let x0 = ((15.0 + 2.0 * 30.0_f64.sqrt()) / 35.0).sqrt();
                let p0 = 1.0;
                let p1 = x0;
                let p2 = 0.5 * (3.0 * x0 * x0 - 1.0);
                let p3 = 0.5 * (5.0 * x0 * x0 * x0 - 3.0 * x0);
                [p0, p1, p2, p3]
            }
            Self::MaxReZotterApprox => {
                let theta_e = (137.9 * PI / 180.0) / (HOA_ORDER as f64 + 1.51);
                let x = theta_e.cos();
                let p0 = 1.0;
                let p1 = x;
                let p2 = 0.5 * (3.0 * x * x - 1.0);
                let p3 = 0.5 * (5.0 * x * x * x - 3.0 * x);
                [p0, p1, p2, p3]
            }
            Self::InPhase => [1.0, 3.0 / 5.0, 1.0 / 5.0, 1.0 / 35.0],
        }
    }

    pub fn channel_weights(self) -> [f64; HOA_CHANNELS] {
        let per_order = self.order_weights();
        let mut out = [0.0; HOA_CHANNELS];
        let mut ch = 0usize;
        while ch < HOA_CHANNELS {
            let degree = match ch {
                0 => 0,
                1..=3 => 1,
                4..=8 => 2,
                _ => 3,
            };
            out[ch] = per_order[degree];
            ch += 1;
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossoverTopology {
    LinkwitzRiley4,
    LinkwitzRiley8,
    LinearPhaseFir,
}

impl CrossoverTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LinkwitzRiley4 => "Linkwitz-Riley 4 阶（24 dB/oct）",
            Self::LinkwitzRiley8 => "Linkwitz-Riley 8 阶（48 dB/oct）",
            Self::LinearPhaseFir => "线性相位 FIR 分频",
        }
    }

    pub fn biquad_stages(self) -> usize {
        match self {
            Self::LinkwitzRiley4 => 2,
            Self::LinkwitzRiley8 => 4,
            Self::LinearPhaseFir => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GainMatchingMode {
    PreserveEnergy,
    PreservePressure,
    None,
}

impl GainMatchingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreserveEnergy => "保持总能量一致",
            Self::PreservePressure => "保持正前声压一致",
            Self::None => "不进行频段增益补偿",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DecoderSolveMethod {
    Sampling,
    PseudoInverse,
    EnergyPreserving,
}

impl DecoderSolveMethod {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sampling => "球面采样转置法（Mode-Matching）",
            Self::PseudoInverse => "吉洪诺夫正则化伪逆法",
            Self::EnergyPreserving => "能量保持正交投影法（EPAD）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerLayoutPreset {
    Stereo20,
    Quad40,
    Surround51,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
    Octahedron6,
    Cube8,
    Icosahedron12,
    TDesign24,
    Custom,
}

impl SpeakerLayoutPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "2.0 立体声",
            Self::Quad40 => "4.0 四声道环绕",
            Self::Surround51 => "5.1 环绕声",
            Self::Atmos712 => "7.1.2 全景声",
            Self::Atmos714 => "7.1.4 全景声",
            Self::Atmos914 => "9.1.4 全景声",
            Self::Atmos916 => "9.1.6 全景声",
            Self::Octahedron6 => "正八面体 6 扬声器",
            Self::Cube8 => "立方体 8 扬声器",
            Self::Icosahedron12 => "正二十面体 12 扬声器",
            Self::TDesign24 => "球面 t-Design 24 扬声器（三阶精确）",
            Self::Custom => "自定义扬声器布局",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoaDecoderError {
    UnsupportedOrder {
        degree: usize,
        max_degree: usize,
    },
    InvalidHarmonicOrder {
        degree: usize,
        order: isize,
    },
    ChannelIndexOutOfRange {
        index: usize,
        max_channels: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: String,
    },
    InvalidCrossoverFrequency {
        crossover_hz: String,
        sample_rate_hz: String,
    },
    InvalidSpeedOfSound {
        speed_mps: String,
    },
    InvalidHeadRadius {
        radius_m: String,
    },
    InvalidRegularization {
        lambda: String,
    },
    InvalidSpeakerId {
        reason: &'static str,
    },
    DuplicateSpeakerId {
        speaker_id: String,
    },
    InvalidSpeakerCoordinate {
        speaker_id: String,
        field: &'static str,
    },
    InvalidSpeakerDistance {
        speaker_id: String,
        distance_m: String,
    },
    InvalidSpeakerTrimDb {
        speaker_id: String,
        trim_db: String,
    },
    InvalidSpeakerWeight {
        speaker_id: String,
    },
    EmptySpeakerLayout,
    TooManySpeakers {
        count: usize,
        max_allowed: usize,
    },
    SingularMatrix {
        pivot_index: usize,
    },
    EigenConvergenceFailed {
        max_iterations: usize,
    },
    DelayOutOfRange {
        speaker_id: String,
        delay_samples: usize,
        max_samples: usize,
    },
    SpeakerBufferLengthMismatch {
        expected: usize,
        actual: usize,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    PresetNotFound {
        preset_id: String,
    },
}

impl HoaDecoderError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::UnsupportedOrder { degree, max_degree } => {
                format!("球谐阶数 {degree} 超出支持上限（最大 {max_degree} 阶）")
            }
            Self::InvalidHarmonicOrder { degree, order } => {
                format!("球谐阶数 l={degree} 下级数 m={order} 非法，必须满足 -l <= m <= l")
            }
            Self::ChannelIndexOutOfRange {
                index,
                max_channels,
            } => {
                format!("HOA 通道索引 {index} 越界，三阶有效范围为 0..{max_channels}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!(
                    "采样率 {sample_rate_hz} Hz 非法，必须在 8000 至 384000 Hz 之间且为有限数值"
                )
            }
            Self::InvalidCrossoverFrequency {
                crossover_hz,
                sample_rate_hz,
            } => {
                format!(
                    "分频点 {crossover_hz} Hz 非法（采样率 {sample_rate_hz} Hz），必须在 80 至 4000 Hz 且低于奈奎斯特频率的 40%"
                )
            }
            Self::InvalidSpeedOfSound { speed_mps } => {
                format!("声速 {speed_mps} m/s 非法，必须在 300 至 380 m/s 之间且为有限数值")
            }
            Self::InvalidHeadRadius { radius_m } => {
                format!("人头等效半径 {radius_m} m 非法，必须在 0.04 至 0.15 m 之间且为有限数值")
            }
            Self::InvalidRegularization { lambda } => {
                format!("正则化系数 {lambda} 非法，必须在 0.0 至 10.0 之间且为有限数值")
            }
            Self::InvalidSpeakerId { reason } => {
                format!("扬声器标识非法：{reason}")
            }
            Self::DuplicateSpeakerId { speaker_id } => {
                format!("存在重复的扬声器标识：{speaker_id}")
            }
            Self::InvalidSpeakerCoordinate { speaker_id, field } => {
                format!("扬声器 {speaker_id} 的坐标字段 {field} 包含非法或越界数值")
            }
            Self::InvalidSpeakerDistance {
                speaker_id,
                distance_m,
            } => {
                format!(
                    "扬声器 {speaker_id} 的距离 {distance_m} m 非法，必须在 0.25 至 50.0 m 之间"
                )
            }
            Self::InvalidSpeakerTrimDb {
                speaker_id,
                trim_db,
            } => {
                format!(
                    "扬声器 {speaker_id} 的增益微调 {trim_db} dB 非法，必须在 -24.0 至 +24.0 dB 之间"
                )
            }
            Self::InvalidSpeakerWeight { speaker_id } => {
                format!("扬声器 {speaker_id} 的求解权重必须为有限正数")
            }
            Self::EmptySpeakerLayout => "扬声器布局为空，至少需要 1 只全频扬声器".to_string(),
            Self::TooManySpeakers { count, max_allowed } => {
                format!("扬声器数量 {count} 超出上限（最多支持 {max_allowed} 只）")
            }
            Self::SingularMatrix { pivot_index } => {
                format!("解码矩阵求解失败：第 {pivot_index} 个主元接近奇异，请增大正则化系数")
            }
            Self::EigenConvergenceFailed { max_iterations } => {
                format!("雅可比特征值分解在 {max_iterations} 次迭代内未收敛")
            }
            Self::DelayOutOfRange {
                speaker_id,
                delay_samples,
                max_samples,
            } => {
                format!(
                    "扬声器 {speaker_id} 距离补偿延迟 {delay_samples} 采样点超出缓冲上限 {max_samples}"
                )
            }
            Self::SpeakerBufferLengthMismatch { expected, actual } => {
                format!("输出扬声器缓冲长度不匹配：期望 {expected}，实际 {actual}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                format!("解码器规范校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")
            }
            Self::PresetNotFound { preset_id } => {
                format!("未找到指定的解码器预设：{preset_id}")
            }
        }
    }
}

impl fmt::Display for HoaDecoderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl std::error::Error for HoaDecoderError {}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerPosition {
    pub id: String,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
    pub weight: f64,
    pub trim_db: f64,
    pub invert_polarity: bool,
    pub is_lfe: bool,
}

impl SpeakerPosition {
    pub fn new(id: &str, azimuth_deg: f64, elevation_deg: f64, distance_m: f64) -> Self {
        Self {
            id: id.to_string(),
            azimuth_deg,
            elevation_deg,
            distance_m,
            weight: 1.0,
            trim_db: 0.0,
            invert_polarity: false,
            is_lfe: false,
        }
    }

    pub fn with_lfe(mut self, is_lfe: bool) -> Self {
        self.is_lfe = is_lfe;
        self
    }

    pub fn with_trim_db(mut self, trim_db: f64) -> Self {
        self.trim_db = trim_db;
        self
    }

    pub fn with_weight(mut self, weight: f64) -> Self {
        self.weight = weight;
        self
    }

    pub fn with_polarity_inverted(mut self, invert: bool) -> Self {
        self.invert_polarity = invert;
        self
    }

    pub fn validate(&self) -> Result<(), HoaDecoderError> {
        if self.id.trim().is_empty() {
            return Err(HoaDecoderError::InvalidSpeakerId {
                reason: "标识不能为空",
            });
        }
        if self.id.chars().any(|c| c.is_control()) {
            return Err(HoaDecoderError::InvalidSpeakerId {
                reason: "标识不能包含控制字符",
            });
        }
        if !self.azimuth_deg.is_finite() || self.azimuth_deg < -360.0 || self.azimuth_deg > 360.0 {
            return Err(HoaDecoderError::InvalidSpeakerCoordinate {
                speaker_id: self.id.clone(),
                field: "方位角（azimuth_deg）",
            });
        }
        if !self.elevation_deg.is_finite()
            || self.elevation_deg < -90.0
            || self.elevation_deg > 90.0
        {
            return Err(HoaDecoderError::InvalidSpeakerCoordinate {
                speaker_id: self.id.clone(),
                field: "仰角（elevation_deg）",
            });
        }
        if !self.distance_m.is_finite()
            || self.distance_m < MIN_SPEAKER_DISTANCE_M
            || self.distance_m > MAX_SPEAKER_DISTANCE_M
        {
            return Err(HoaDecoderError::InvalidSpeakerDistance {
                speaker_id: self.id.clone(),
                distance_m: format!("{:.3}", self.distance_m),
            });
        }
        if !self.trim_db.is_finite() || self.trim_db < MIN_TRIM_DB || self.trim_db > MAX_TRIM_DB {
            return Err(HoaDecoderError::InvalidSpeakerTrimDb {
                speaker_id: self.id.clone(),
                trim_db: format!("{:.2}", self.trim_db),
            });
        }
        if !self.weight.is_finite() || self.weight <= 0.0 {
            return Err(HoaDecoderError::InvalidSpeakerWeight {
                speaker_id: self.id.clone(),
            });
        }
        Ok(())
    }

    pub fn unit_vector(&self) -> [f64; 3] {
        let az = self.azimuth_deg * PI / 180.0;
        let el = self.elevation_deg * PI / 180.0;
        let cos_el = el.cos();
        [
            sanitize_zero(cos_el * az.cos()),
            sanitize_zero(cos_el * az.sin()),
            sanitize_zero(el.sin()),
        ]
    }
}

pub fn build_layout_speakers(preset: SpeakerLayoutPreset) -> Vec<SpeakerPosition> {
    match preset {
        SpeakerLayoutPreset::Stereo20 => vec![
            SpeakerPosition::new("L", 30.0, 0.0, 2.0),
            SpeakerPosition::new("R", -30.0, 0.0, 2.0),
        ],
        SpeakerLayoutPreset::Quad40 => vec![
            SpeakerPosition::new("FL", 45.0, 0.0, 2.0),
            SpeakerPosition::new("FR", -45.0, 0.0, 2.0),
            SpeakerPosition::new("BL", 135.0, 0.0, 2.0),
            SpeakerPosition::new("BR", -135.0, 0.0, 2.0),
        ],
        SpeakerLayoutPreset::Surround51 => vec![
            SpeakerPosition::new("L", 30.0, 0.0, 2.0),
            SpeakerPosition::new("R", -30.0, 0.0, 2.0),
            SpeakerPosition::new("C", 0.0, 0.0, 2.0),
            SpeakerPosition::new("LFE", 0.0, 0.0, 2.0).with_lfe(true),
            SpeakerPosition::new("Ls", 110.0, 0.0, 2.0),
            SpeakerPosition::new("Rs", -110.0, 0.0, 2.0),
        ],
        SpeakerLayoutPreset::Atmos712 => vec![
            SpeakerPosition::new("L", 30.0, 0.0, 2.5),
            SpeakerPosition::new("R", -30.0, 0.0, 2.5),
            SpeakerPosition::new("C", 0.0, 0.0, 2.5),
            SpeakerPosition::new("LFE", 0.0, 0.0, 2.5).with_lfe(true),
            SpeakerPosition::new("Lss", 90.0, 0.0, 2.5),
            SpeakerPosition::new("Rss", -90.0, 0.0, 2.5),
            SpeakerPosition::new("Lrs", 140.0, 0.0, 2.5),
            SpeakerPosition::new("Rrs", -140.0, 0.0, 2.5),
            SpeakerPosition::new("Ltm", 90.0, 45.0, 2.5),
            SpeakerPosition::new("Rtm", -90.0, 45.0, 2.5),
        ],
        SpeakerLayoutPreset::Atmos714 => vec![
            SpeakerPosition::new("L", 30.0, 0.0, 2.5),
            SpeakerPosition::new("R", -30.0, 0.0, 2.5),
            SpeakerPosition::new("C", 0.0, 0.0, 2.5),
            SpeakerPosition::new("LFE", 0.0, 0.0, 2.5).with_lfe(true),
            SpeakerPosition::new("Lss", 90.0, 0.0, 2.5),
            SpeakerPosition::new("Rss", -90.0, 0.0, 2.5),
            SpeakerPosition::new("Lrs", 140.0, 0.0, 2.5),
            SpeakerPosition::new("Rrs", -140.0, 0.0, 2.5),
            SpeakerPosition::new("Ltf", 45.0, 45.0, 2.5),
            SpeakerPosition::new("Rtf", -45.0, 45.0, 2.5),
            SpeakerPosition::new("Ltr", 135.0, 45.0, 2.5),
            SpeakerPosition::new("Rtr", -135.0, 45.0, 2.5),
        ],
        SpeakerLayoutPreset::Atmos914 => vec![
            SpeakerPosition::new("L", 30.0, 0.0, 2.5),
            SpeakerPosition::new("R", -30.0, 0.0, 2.5),
            SpeakerPosition::new("C", 0.0, 0.0, 2.5),
            SpeakerPosition::new("LFE", 0.0, 0.0, 2.5).with_lfe(true),
            SpeakerPosition::new("Lw", 60.0, 0.0, 2.5),
            SpeakerPosition::new("Rw", -60.0, 0.0, 2.5),
            SpeakerPosition::new("Lss", 90.0, 0.0, 2.5),
            SpeakerPosition::new("Rss", -90.0, 0.0, 2.5),
            SpeakerPosition::new("Lrs", 140.0, 0.0, 2.5),
            SpeakerPosition::new("Rrs", -140.0, 0.0, 2.5),
            SpeakerPosition::new("Ltf", 45.0, 45.0, 2.5),
            SpeakerPosition::new("Rtf", -45.0, 45.0, 2.5),
            SpeakerPosition::new("Ltr", 135.0, 45.0, 2.5),
            SpeakerPosition::new("Rtr", -135.0, 45.0, 2.5),
        ],
        SpeakerLayoutPreset::Atmos916 => vec![
            SpeakerPosition::new("L", 30.0, 0.0, 2.5),
            SpeakerPosition::new("R", -30.0, 0.0, 2.5),
            SpeakerPosition::new("C", 0.0, 0.0, 2.5),
            SpeakerPosition::new("LFE", 0.0, 0.0, 2.5).with_lfe(true),
            SpeakerPosition::new("Lw", 60.0, 0.0, 2.5),
            SpeakerPosition::new("Rw", -60.0, 0.0, 2.5),
            SpeakerPosition::new("Lss", 90.0, 0.0, 2.5),
            SpeakerPosition::new("Rss", -90.0, 0.0, 2.5),
            SpeakerPosition::new("Lrs", 140.0, 0.0, 2.5),
            SpeakerPosition::new("Rrs", -140.0, 0.0, 2.5),
            SpeakerPosition::new("Ltf", 45.0, 45.0, 2.5),
            SpeakerPosition::new("Rtf", -45.0, 45.0, 2.5),
            SpeakerPosition::new("Ltm", 90.0, 45.0, 2.5),
            SpeakerPosition::new("Rtm", -90.0, 45.0, 2.5),
            SpeakerPosition::new("Ltr", 135.0, 45.0, 2.5),
            SpeakerPosition::new("Rtr", -135.0, 45.0, 2.5),
        ],
        SpeakerLayoutPreset::Octahedron6 => vec![
            SpeakerPosition::new("Front", 0.0, 0.0, 2.0),
            SpeakerPosition::new("Left", 90.0, 0.0, 2.0),
            SpeakerPosition::new("Back", 180.0, 0.0, 2.0),
            SpeakerPosition::new("Right", -90.0, 0.0, 2.0),
            SpeakerPosition::new("Top", 0.0, 90.0, 2.0),
            SpeakerPosition::new("Bottom", 0.0, -90.0, 2.0),
        ],
        SpeakerLayoutPreset::Cube8 => {
            let el = (1.0_f64 / 3.0_f64.sqrt()).asin() * 180.0 / PI;
            vec![
                SpeakerPosition::new("UFL", 45.0, el, 2.0),
                SpeakerPosition::new("UFR", -45.0, el, 2.0),
                SpeakerPosition::new("UBL", 135.0, el, 2.0),
                SpeakerPosition::new("UBR", -135.0, el, 2.0),
                SpeakerPosition::new("LFL", 45.0, -el, 2.0),
                SpeakerPosition::new("LFR", -45.0, -el, 2.0),
                SpeakerPosition::new("LBL", 135.0, -el, 2.0),
                SpeakerPosition::new("LBR", -135.0, -el, 2.0),
            ]
        }
        SpeakerLayoutPreset::Icosahedron12 => {
            let phi = 0.5 * (1.0 + 5.0_f64.sqrt());
            let verts = [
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
            let mut list = Vec::with_capacity(12);
            for (idx, v) in verts.iter().enumerate() {
                let norm = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                let az = (v[1] / norm).atan2(v[0] / norm) * 180.0 / PI;
                let el = (v[2] / norm).asin() * 180.0 / PI;
                list.push(SpeakerPosition::new(
                    &format!("ICO_{:02}", idx + 1),
                    az,
                    el,
                    2.0,
                ));
            }
            list
        }
        SpeakerLayoutPreset::TDesign24 => {
            let points = fibonacci_sphere_points(24);
            points
                .iter()
                .enumerate()
                .map(|(idx, &(az, el))| {
                    SpeakerPosition::new(&format!("SPK_{:02}", idx + 1), az, el, 2.0)
                })
                .collect()
        }
        SpeakerLayoutPreset::Custom => Vec::new(),
    }
}

pub fn fibonacci_sphere_points(count: usize) -> Vec<(f64, f64)> {
    if count == 0 {
        return Vec::new();
    }
    let golden_angle = PI * (3.0 - 5.0_f64.sqrt());
    let mut out = Vec::with_capacity(count);
    let n_f = count as f64;
    let mut idx = 0usize;
    while idx < count {
        let z = 1.0 - 2.0 * (idx as f64 + 0.5) / n_f;
        let el = z.clamp(-1.0, 1.0).asin() * 180.0 / PI;
        let raw_az = (golden_angle * idx as f64) % (2.0 * PI);
        let mut az = raw_az * 180.0 / PI;
        if az > 180.0 {
            az -= 360.0;
        }
        out.push((sanitize_zero(az), sanitize_zero(el)));
        idx += 1;
    }
    out
}

pub fn evaluate_sh_sn3d(azimuth_deg: f64, elevation_deg: f64) -> [f64; HOA_CHANNELS] {
    let az = azimuth_deg * PI / 180.0;
    let el = elevation_deg * PI / 180.0;
    let cos_el = el.cos();
    let sin_el = el.sin();
    let x = cos_el * az.cos();
    let y = cos_el * az.sin();
    let z = sin_el;
    let x2 = x * x;
    let y2 = y * y;
    let z2 = z * z;
    let r2 = x2 + y2;

    let c_sqrt3_2 = 0.75_f64.sqrt();
    let c_sqrt15_2 = 3.75_f64.sqrt();
    let c_sqrt5_8 = 0.625_f64.sqrt();
    let c_sqrt3_8 = 0.375_f64.sqrt();

    let mut out = [0.0; HOA_CHANNELS];
    out[0] = 1.0;

    out[1] = y;
    out[2] = z;
    out[3] = x;

    out[4] = 3.0_f64.sqrt() * x * y;
    out[5] = 3.0_f64.sqrt() * y * z;
    out[6] = 0.5 * (3.0 * z2 - 1.0);
    out[7] = 3.0_f64.sqrt() * x * z;
    out[8] = c_sqrt3_2 * (x2 - y2);

    out[9] = c_sqrt5_8 * y * (3.0 * x2 - y2);
    out[10] = 15.0_f64.sqrt() * x * y * z;
    out[11] = c_sqrt3_8 * y * (5.0 * z2 - 1.0);
    out[12] = 0.5 * z * (5.0 * z2 - 3.0);
    out[13] = c_sqrt3_8 * x * (5.0 * z2 - 1.0);
    out[14] = c_sqrt15_2 * z * (x2 - y2);
    out[15] = c_sqrt5_8 * x * (x2 - 3.0 * y2);

    let _ = r2;
    for v in &mut out {
        *v = sanitize_zero(*v);
    }
    out
}

pub fn evaluate_sh_with_convention(
    azimuth_deg: f64,
    elevation_deg: f64,
    convention: NormalizationConvention,
) -> [f64; HOA_CHANNELS] {
    let mut vals = evaluate_sh_sn3d(azimuth_deg, elevation_deg);
    let mut ch = 0usize;
    while ch < HOA_CHANNELS {
        let degree = match ch {
            0 => 0,
            1..=3 => 1,
            4..=8 => 2,
            _ => 3,
        };
        vals[ch] *= convention.degree_scale_from_sn3d(degree);
        ch += 1;
    }
    vals
}

pub fn recommended_crossover_hz(speed_of_sound_mps: f64, head_radius_m: f64) -> f64 {
    let raw = (speed_of_sound_mps * HOA_ORDER as f64) / (2.0 * PI * head_radius_m);
    let scaled = raw * 0.24;
    scaled.clamp(MIN_CROSSOVER_HZ, MAX_CROSSOVER_HZ)
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualBandDecoderConfig {
    pub sample_rate_hz: f64,
    pub crossover_hz: f64,
    pub crossover_topology: CrossoverTopology,
    pub low_band_mode: BandWeightingMode,
    pub high_band_mode: BandWeightingMode,
    pub gain_matching: GainMatchingMode,
    pub solve_method: DecoderSolveMethod,
    pub input_convention: NormalizationConvention,
    pub regularization_lambda: f64,
    pub speed_of_sound_mps: f64,
    pub head_radius_m: f64,
    pub apply_distance_delay: bool,
    pub apply_distance_gain: bool,
    pub include_lfe_metadata: bool,
}

impl Default for DualBandDecoderConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            crossover_hz: DEFAULT_CROSSOVER_HZ,
            crossover_topology: CrossoverTopology::LinkwitzRiley4,
            low_band_mode: BandWeightingMode::Basic,
            high_band_mode: BandWeightingMode::MaxReExact,
            gain_matching: GainMatchingMode::PreserveEnergy,
            solve_method: DecoderSolveMethod::PseudoInverse,
            input_convention: NormalizationConvention::Sn3d,
            regularization_lambda: 0.05,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            head_radius_m: DEFAULT_HEAD_RADIUS_M,
            apply_distance_delay: true,
            apply_distance_gain: false,
            include_lfe_metadata: true,
        }
    }
}

impl DualBandDecoderConfig {
    pub fn validate(&self) -> Result<(), HoaDecoderError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(HoaDecoderError::InvalidSampleRate {
                sample_rate_hz: format!("{:.1}", self.sample_rate_hz),
            });
        }
        let nyquist_limit = self.sample_rate_hz * 0.4;
        if !self.crossover_hz.is_finite()
            || self.crossover_hz < MIN_CROSSOVER_HZ
            || self.crossover_hz > MAX_CROSSOVER_HZ
            || self.crossover_hz >= nyquist_limit
        {
            return Err(HoaDecoderError::InvalidCrossoverFrequency {
                crossover_hz: format!("{:.1}", self.crossover_hz),
                sample_rate_hz: format!("{:.1}", self.sample_rate_hz),
            });
        }
        if !self.speed_of_sound_mps.is_finite()
            || self.speed_of_sound_mps < MIN_SPEED_OF_SOUND_MPS
            || self.speed_of_sound_mps > MAX_SPEED_OF_SOUND_MPS
        {
            return Err(HoaDecoderError::InvalidSpeedOfSound {
                speed_mps: format!("{:.2}", self.speed_of_sound_mps),
            });
        }
        if !self.head_radius_m.is_finite() || self.head_radius_m < 0.04 || self.head_radius_m > 0.15
        {
            return Err(HoaDecoderError::InvalidHeadRadius {
                radius_m: format!("{:.4}", self.head_radius_m),
            });
        }
        if !self.regularization_lambda.is_finite()
            || self.regularization_lambda < 0.0
            || self.regularization_lambda > MAX_REGULARIZATION
        {
            return Err(HoaDecoderError::InvalidRegularization {
                lambda: format!("{:.4}", self.regularization_lambda),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn butterworth_lowpass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: (0.5 * (1.0 - cos_w0)) / a0,
            b1: (1.0 - cos_w0) / a0,
            b2: (0.5 * (1.0 - cos_w0)) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
        }
    }

    pub fn butterworth_highpass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: (0.5 * (1.0 + cos_w0)) / a0,
            b1: -(1.0 + cos_w0) / a0,
            b2: (0.5 * (1.0 + cos_w0)) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
        }
    }

    pub fn response_complex(self, freq_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
        let w = 2.0 * PI * freq_hz / sample_rate_hz;
        let c1 = w.cos();
        let s1 = -w.sin();
        let c2 = (2.0 * w).cos();
        let s2 = -(2.0 * w).sin();
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = self.b1 * s1 + self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = self.a1 * s1 + self.a2 * s2;
        let den_mag2 = den_re * den_re + den_im * den_im;
        if den_mag2 < EPS {
            return (0.0, 0.0);
        }
        (
            (num_re * den_re + num_im * den_im) / den_mag2,
            (num_im * den_re - num_re * den_im) / den_mag2,
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossoverFilterBankSpec {
    pub topology: CrossoverTopology,
    pub sample_rate_hz: f64,
    pub crossover_hz: f64,
    pub low_stages: Vec<BiquadCoeffs>,
    pub high_stages: Vec<BiquadCoeffs>,
}

impl CrossoverFilterBankSpec {
    pub fn build(topology: CrossoverTopology, sample_rate_hz: f64, crossover_hz: f64) -> Self {
        let (low_stages, high_stages) = match topology {
            CrossoverTopology::LinkwitzRiley4 => {
                let q = std::f64::consts::FRAC_1_SQRT_2;
                let lp = BiquadCoeffs::butterworth_lowpass(sample_rate_hz, crossover_hz, q);
                let hp = BiquadCoeffs::butterworth_highpass(sample_rate_hz, crossover_hz, q);
                (vec![lp, lp], vec![hp, hp])
            }
            CrossoverTopology::LinkwitzRiley8 => {
                let q1 = 0.5 / (PI / 8.0).cos();
                let q2 = 0.5 / (3.0 * PI / 8.0).cos();
                let lp1 = BiquadCoeffs::butterworth_lowpass(sample_rate_hz, crossover_hz, q1);
                let lp2 = BiquadCoeffs::butterworth_lowpass(sample_rate_hz, crossover_hz, q2);
                let hp1 = BiquadCoeffs::butterworth_highpass(sample_rate_hz, crossover_hz, q1);
                let hp2 = BiquadCoeffs::butterworth_highpass(sample_rate_hz, crossover_hz, q2);
                (vec![lp1, lp2, lp1, lp2], vec![hp1, hp2, hp1, hp2])
            }
            CrossoverTopology::LinearPhaseFir => (Vec::new(), Vec::new()),
        };
        Self {
            topology,
            sample_rate_hz,
            crossover_hz,
            low_stages,
            high_stages,
        }
    }

    pub fn low_response_mag(&self, freq_hz: f64) -> f64 {
        if self.topology == CrossoverTopology::LinearPhaseFir {
            let ratio = freq_hz / self.crossover_hz;
            return 1.0 / (1.0 + ratio.powi(8));
        }
        let (re, im) = cascade_response(&self.low_stages, freq_hz, self.sample_rate_hz);
        (re * re + im * im).sqrt()
    }

    pub fn high_response_mag(&self, freq_hz: f64) -> f64 {
        if self.topology == CrossoverTopology::LinearPhaseFir {
            let ratio = freq_hz / self.crossover_hz;
            let lp = 1.0 / (1.0 + ratio.powi(8));
            return 1.0 - lp;
        }
        let (re, im) = cascade_response(&self.high_stages, freq_hz, self.sample_rate_hz);
        (re * re + im * im).sqrt()
    }

    pub fn sum_response_mag(&self, freq_hz: f64) -> f64 {
        if self.topology == CrossoverTopology::LinearPhaseFir {
            return self.low_response_mag(freq_hz) + self.high_response_mag(freq_hz);
        }
        let (lr, li) = cascade_response(&self.low_stages, freq_hz, self.sample_rate_hz);
        let (hr, hi) = cascade_response(&self.high_stages, freq_hz, self.sample_rate_hz);
        let re = lr + hr;
        let im = li + hi;
        (re * re + im * im).sqrt()
    }

    pub fn phase_difference_deg(&self, freq_hz: f64) -> f64 {
        if self.topology == CrossoverTopology::LinearPhaseFir {
            return 0.0;
        }
        let (lr, li) = cascade_response(&self.low_stages, freq_hz, self.sample_rate_hz);
        let (hr, hi) = cascade_response(&self.high_stages, freq_hz, self.sample_rate_hz);
        let diff = (hi.atan2(hr) - li.atan2(lr)) * 180.0 / PI;
        normalize_angle_deg(diff)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerCompensation {
    pub speaker_id: String,
    pub delay_ms: f64,
    pub delay_samples: usize,
    pub distance_gain: f64,
    pub trim_gain: f64,
    pub combined_gain: f64,
    pub invert_polarity: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandMatrix {
    pub mode: BandWeightingMode,
    pub rows: Vec<[f64; HOA_CHANNELS]>,
    pub order_weights: [f64; HOA_ORDER + 1],
    pub band_gain_compensation: f64,
    pub frobenius_norm: f64,
}

impl BandMatrix {
    pub fn decode_frame(
        &self,
        hoa_frame: &[f64; HOA_CHANNELS],
        output: &mut [f64],
    ) -> Result<(), HoaDecoderError> {
        if output.len() != self.rows.len() {
            return Err(HoaDecoderError::SpeakerBufferLengthMismatch {
                expected: self.rows.len(),
                actual: output.len(),
            });
        }
        for (spk_idx, row) in self.rows.iter().enumerate() {
            let mut sum = 0.0;
            let mut ch = 0usize;
            while ch < HOA_CHANNELS {
                sum += row[ch] * sanitize_f64(hoa_frame[ch]);
                ch += 1;
            }
            output[spk_idx] = sanitize_f64(sum);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectionQualitySample {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub pressure: f64,
    pub energy: f64,
    pub rv_magnitude: f64,
    pub rv_angular_error_deg: f64,
    pub re_magnitude: f64,
    pub re_angular_error_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandQualityReport {
    pub band_label_zh: &'static str,
    pub mean_pressure: f64,
    pub pressure_ripple_db: f64,
    pub mean_energy: f64,
    pub energy_ripple_db: f64,
    pub mean_rv: f64,
    pub mean_re: f64,
    pub mean_rv_error_deg: f64,
    pub mean_re_error_deg: f64,
    pub max_re_error_deg: f64,
    pub samples_evaluated: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualBandQualityReport {
    pub low_band: BandQualityReport,
    pub high_band: BandQualityReport,
    pub energy_balance_ratio: f64,
    pub energy_balance_db: f64,
    pub crossover_sum_error_db: f64,
    pub condition_number: f64,
    pub min_singular_value: f64,
    pub max_singular_value: f64,
    pub effective_rank: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualBandHoaDecoderSpec {
    pub name: String,
    pub layout_preset: SpeakerLayoutPreset,
    pub config: DualBandDecoderConfig,
    pub full_range_speakers: Vec<SpeakerPosition>,
    pub lfe_speaker_ids: BTreeSet<String>,
    pub crossover: CrossoverFilterBankSpec,
    pub low_matrix: BandMatrix,
    pub high_matrix: BandMatrix,
    pub compensations: Vec<SpeakerCompensation>,
    pub speaker_index_by_id: BTreeMap<String, usize>,
    pub quality: DualBandQualityReport,
    pub checksum: u64,
}

impl DualBandHoaDecoderSpec {
    pub fn build(
        name: &str,
        layout_preset: SpeakerLayoutPreset,
        speakers: Vec<SpeakerPosition>,
        config: DualBandDecoderConfig,
    ) -> Result<Self, HoaDecoderError> {
        config.validate()?;
        if speakers.len() > MAX_SPEAKERS {
            return Err(HoaDecoderError::TooManySpeakers {
                count: speakers.len(),
                max_allowed: MAX_SPEAKERS,
            });
        }

        let mut seen_ids = BTreeSet::new();
        let mut full_range = Vec::new();
        let mut lfe_ids = BTreeSet::new();

        for spk in speakers {
            spk.validate()?;
            if !seen_ids.insert(spk.id.clone()) {
                return Err(HoaDecoderError::DuplicateSpeakerId { speaker_id: spk.id });
            }
            if spk.is_lfe {
                lfe_ids.insert(spk.id);
            } else {
                full_range.push(spk);
            }
        }

        if full_range.is_empty() {
            return Err(HoaDecoderError::EmptySpeakerLayout);
        }

        let spk_count = full_range.len();
        let mut speaker_index_by_id = BTreeMap::new();
        let mut encoding_matrix = Vec::with_capacity(spk_count);
        for (idx, spk) in full_range.iter().enumerate() {
            speaker_index_by_id.insert(spk.id.clone(), idx);
            let mut row = evaluate_sh_with_convention(
                spk.azimuth_deg,
                spk.elevation_deg,
                NormalizationConvention::Sn3d,
            );
            let w_sqrt = spk.weight.sqrt();
            for v in &mut row {
                *v *= w_sqrt;
            }
            encoding_matrix.push(row);
        }

        let gram = compute_gram_matrix(&encoding_matrix);
        let (eigenvalues, eigenvectors) = jacobi_eigen_symmetric_16(gram)?;
        let (min_sv, max_sv, cond, rank) = singular_metrics_from_eigenvalues(&eigenvalues);

        let base_rows = match config.solve_method {
            DecoderSolveMethod::Sampling => {
                let scale = 1.0 / (spk_count as f64);
                encoding_matrix
                    .iter()
                    .map(|row| {
                        let mut out = [0.0; HOA_CHANNELS];
                        for ch in 0..HOA_CHANNELS {
                            out[ch] = row[ch] * scale;
                        }
                        out
                    })
                    .collect()
            }
            DecoderSolveMethod::PseudoInverse => {
                solve_tikhonov_pinv(&encoding_matrix, config.regularization_lambda)?
            }
            DecoderSolveMethod::EnergyPreserving => solve_energy_preserving(
                &encoding_matrix,
                &eigenvalues,
                &eigenvectors,
                config.regularization_lambda,
            ),
        };

        let low_weights = config.low_band_mode.channel_weights();
        let high_weights = config.high_band_mode.channel_weights();
        let low_order_w = config.low_band_mode.order_weights();
        let high_order_w = config.high_band_mode.order_weights();

        let high_comp_gain =
            compute_band_gain_compensation(config.gain_matching, low_order_w, high_order_w);

        let conv_scales: [f64; HOA_CHANNELS] = {
            let mut arr = [1.0; HOA_CHANNELS];
            for ch in 0..HOA_CHANNELS {
                let deg = match ch {
                    0 => 0,
                    1..=3 => 1,
                    4..=8 => 2,
                    _ => 3,
                };
                let scale = config.input_convention.degree_scale_from_sn3d(deg);
                arr[ch] = if scale.abs() > EPS { 1.0 / scale } else { 1.0 };
            }
            arr
        };

        let mut low_rows = Vec::with_capacity(spk_count);
        let mut high_rows = Vec::with_capacity(spk_count);
        for (spk_idx, base) in base_rows.iter().enumerate() {
            let spk = &full_range[spk_idx];
            let trim = db_to_linear(spk.trim_db);
            let pol = if spk.invert_polarity { -1.0 } else { 1.0 };
            let mut l_row = [0.0; HOA_CHANNELS];
            let mut h_row = [0.0; HOA_CHANNELS];
            for ch in 0..HOA_CHANNELS {
                l_row[ch] =
                    sanitize_zero(base[ch] * low_weights[ch] * conv_scales[ch] * trim * pol);
                h_row[ch] = sanitize_zero(
                    base[ch] * high_weights[ch] * high_comp_gain * conv_scales[ch] * trim * pol,
                );
            }
            low_rows.push(l_row);
            high_rows.push(h_row);
        }

        let max_dist = full_range
            .iter()
            .map(|s| s.distance_m)
            .fold(0.0_f64, f64::max);
        let min_dist = full_range
            .iter()
            .map(|s| s.distance_m)
            .fold(f64::INFINITY, f64::min);

        let mut compensations = Vec::with_capacity(spk_count);
        for spk in &full_range {
            let delay_ms = if config.apply_distance_delay {
                ((max_dist - spk.distance_m) / config.speed_of_sound_mps) * 1000.0
            } else {
                0.0
            };
            let delay_samples = ((delay_ms / 1000.0) * config.sample_rate_hz).round() as usize;
            if delay_samples >= MAX_DELAY_SAMPLES {
                return Err(HoaDecoderError::DelayOutOfRange {
                    speaker_id: spk.id.clone(),
                    delay_samples,
                    max_samples: MAX_DELAY_SAMPLES - 1,
                });
            }
            let distance_gain = if config.apply_distance_gain && min_dist > 0.0 {
                spk.distance_m / max_dist.max(EPS)
            } else {
                1.0
            };
            let trim_gain = db_to_linear(spk.trim_db);
            let pol = if spk.invert_polarity { -1.0 } else { 1.0 };
            compensations.push(SpeakerCompensation {
                speaker_id: spk.id.clone(),
                delay_ms: sanitize_zero(delay_ms),
                delay_samples,
                distance_gain,
                trim_gain,
                combined_gain: distance_gain * trim_gain * pol,
                invert_polarity: spk.invert_polarity,
            });
        }

        let low_matrix = BandMatrix {
            mode: config.low_band_mode,
            frobenius_norm: frobenius_norm(&low_rows),
            rows: low_rows,
            order_weights: low_order_w,
            band_gain_compensation: 1.0,
        };
        let high_matrix = BandMatrix {
            mode: config.high_band_mode,
            frobenius_norm: frobenius_norm(&high_rows),
            rows: high_rows,
            order_weights: high_order_w,
            band_gain_compensation: high_comp_gain,
        };

        let crossover = CrossoverFilterBankSpec::build(
            config.crossover_topology,
            config.sample_rate_hz,
            config.crossover_hz,
        );

        let eval_points = fibonacci_sphere_points(72);
        let low_quality = evaluate_band_quality(
            "低频段解码矩阵",
            &low_matrix,
            &full_range,
            config.input_convention,
            &eval_points,
        );
        let high_quality = evaluate_band_quality(
            "高频段解码矩阵",
            &high_matrix,
            &full_range,
            config.input_convention,
            &eval_points,
        );

        let energy_balance_ratio = if low_quality.mean_energy > EPS {
            high_quality.mean_energy / low_quality.mean_energy
        } else {
            0.0
        };
        let energy_balance_db = linear_to_db(energy_balance_ratio.sqrt());
        let crossover_sum_mag = crossover.sum_response_mag(config.crossover_hz);
        let crossover_sum_error_db = linear_to_db(crossover_sum_mag).abs();

        let quality = DualBandQualityReport {
            low_band: low_quality,
            high_band: high_quality,
            energy_balance_ratio,
            energy_balance_db,
            crossover_sum_error_db,
            condition_number: cond,
            min_singular_value: min_sv,
            max_singular_value: max_sv,
            effective_rank: rank,
        };

        let mut spec = Self {
            name: name.to_string(),
            layout_preset,
            config,
            full_range_speakers: full_range,
            lfe_speaker_ids: lfe_ids,
            crossover,
            low_matrix,
            high_matrix,
            compensations,
            speaker_index_by_id,
            quality,
            checksum: 0,
        };
        spec.checksum = spec.compute_checksum();
        Ok(spec)
    }

    pub fn from_preset(
        preset: SpeakerLayoutPreset,
        config: DualBandDecoderConfig,
    ) -> Result<Self, HoaDecoderError> {
        let speakers = build_layout_speakers(preset);
        Self::build(preset.label_zh(), preset, speakers, config)
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = fnv1a_bytes(h, self.name.as_bytes());
        h = fnv1a_u64(h, self.layout_preset as u64);
        h = fnv1a_f64(h, self.config.sample_rate_hz);
        h = fnv1a_f64(h, self.config.crossover_hz);
        h = fnv1a_u64(h, self.config.crossover_topology as u64);
        h = fnv1a_u64(h, self.config.low_band_mode as u64);
        h = fnv1a_u64(h, self.config.high_band_mode as u64);
        h = fnv1a_u64(h, self.config.gain_matching as u64);
        h = fnv1a_u64(h, self.config.solve_method as u64);
        h = fnv1a_u64(h, self.config.input_convention as u64);
        h = fnv1a_f64(h, self.config.regularization_lambda);
        h = fnv1a_u64(h, self.full_range_speakers.len() as u64);
        for spk in &self.full_range_speakers {
            h = fnv1a_bytes(h, spk.id.as_bytes());
            h = fnv1a_f64(h, spk.azimuth_deg);
            h = fnv1a_f64(h, spk.elevation_deg);
            h = fnv1a_f64(h, spk.distance_m);
            h = fnv1a_f64(h, spk.trim_db);
            h = fnv1a_u64(h, u64::from(spk.invert_polarity));
        }
        for row in &self.low_matrix.rows {
            for &v in row {
                h = fnv1a_f64(h, v);
            }
        }
        for row in &self.high_matrix.rows {
            for &v in row {
                h = fnv1a_f64(h, v);
            }
        }
        h
    }

    pub fn verify_checksum(&self) -> Result<(), HoaDecoderError> {
        let actual = self.compute_checksum();
        if actual != self.checksum {
            return Err(HoaDecoderError::ChecksumMismatch {
                expected: self.checksum,
                actual,
            });
        }
        Ok(())
    }

    pub fn speaker_compensation(&self, speaker_id: &str) -> Option<&SpeakerCompensation> {
        let &idx = self.speaker_index_by_id.get(speaker_id)?;
        self.compensations.get(idx)
    }

    pub fn format_summary_zh(&self) -> String {
        format!(
            "三阶 HOA 双频段 Max-rE 解码器规范 [{}]\n布局：{}\n全频扬声器：{} 只，独立 LFE：{} 只\n采样率：{:.0} Hz，分频点：{:.1} Hz（{}）\n低频模式：{} | 高频模式：{}\n增益匹配：{}（高频补偿系数 {:.4}）\n求解方法：{}（条件数 {:.2}，有效秩 {}）\n低频平均 rV={:.4}，平均方向误差={:.2}°\n高频平均 rE={:.4}，平均方向误差={:.2}°\n频段能量平衡：{:.2} dB | 分频点叠加误差：{:.4} dB\n校验和：{:#018x}",
            self.name,
            self.layout_preset.label_zh(),
            self.full_range_speakers.len(),
            self.lfe_speaker_ids.len(),
            self.config.sample_rate_hz,
            self.config.crossover_hz,
            self.config.crossover_topology.label_zh(),
            self.config.low_band_mode.label_zh(),
            self.config.high_band_mode.label_zh(),
            self.config.gain_matching.label_zh(),
            self.high_matrix.band_gain_compensation,
            self.config.solve_method.label_zh(),
            self.quality.condition_number,
            self.quality.effective_rank,
            self.quality.low_band.mean_rv,
            self.quality.low_band.mean_rv_error_deg,
            self.quality.high_band.mean_re,
            self.quality.high_band.mean_re_error_deg,
            self.quality.energy_balance_db,
            self.quality.crossover_sum_error_db,
            self.checksum,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn tick(&mut self, coeffs: BiquadCoeffs, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = coeffs.b0 * x + self.z1;
        let next_z1 = coeffs.b1 * x - coeffs.a1 * y + self.z2;
        let next_z2 = coeffs.b2 * x - coeffs.a2 * y;
        self.z1 = sanitize_denormal(sanitize_f64(next_z1));
        self.z2 = sanitize_denormal(sanitize_f64(next_z2));
        sanitize_denormal(sanitize_f64(y))
    }
}

pub struct DualBandHoaDecoderRt {
    low_coeffs: Vec<BiquadCoeffs>,
    high_coeffs: Vec<BiquadCoeffs>,
    low_states: Vec<Vec<BiquadState>>,
    high_states: Vec<Vec<BiquadState>>,
    low_rows: Vec<[f64; HOA_CHANNELS]>,
    high_rows: Vec<[f64; HOA_CHANNELS]>,
    delay_lines: Vec<Vec<f64>>,
    delay_offsets: Vec<usize>,
    delay_write_pos: Vec<usize>,
    low_scratch: [f64; HOA_CHANNELS],
    high_scratch: [f64; HOA_CHANNELS],
    distance_gains: Vec<f64>,
    sanitized_count: u64,
}

impl DualBandHoaDecoderRt {
    pub fn from_spec(spec: &DualBandHoaDecoderSpec) -> Self {
        let spk_count = spec.full_range_speakers.len();
        let low_coeffs = if spec.crossover.low_stages.is_empty() {
            let q = std::f64::consts::FRAC_1_SQRT_2;
            let lp = BiquadCoeffs::butterworth_lowpass(
                spec.config.sample_rate_hz,
                spec.config.crossover_hz,
                q,
            );
            vec![lp, lp]
        } else {
            spec.crossover.low_stages.clone()
        };
        let high_coeffs = if spec.crossover.high_stages.is_empty() {
            let q = std::f64::consts::FRAC_1_SQRT_2;
            let hp = BiquadCoeffs::butterworth_highpass(
                spec.config.sample_rate_hz,
                spec.config.crossover_hz,
                q,
            );
            vec![hp, hp]
        } else {
            spec.crossover.high_stages.clone()
        };

        let low_stages_len = low_coeffs.len();
        let high_stages_len = high_coeffs.len();
        let low_states = (0..HOA_CHANNELS)
            .map(|_| vec![BiquadState::new(); low_stages_len])
            .collect();
        let high_states = (0..HOA_CHANNELS)
            .map(|_| vec![BiquadState::new(); high_stages_len])
            .collect();

        let mut delay_lines = Vec::with_capacity(spk_count);
        let mut delay_offsets = Vec::with_capacity(spk_count);
        let mut delay_write_pos = Vec::with_capacity(spk_count);
        let mut distance_gains = Vec::with_capacity(spk_count);

        for comp in &spec.compensations {
            let line_len = (comp.delay_samples + 1).max(1);
            delay_lines.push(vec![0.0; line_len]);
            delay_offsets.push(comp.delay_samples);
            delay_write_pos.push(0);
            distance_gains.push(comp.distance_gain);
        }

        Self {
            low_coeffs,
            high_coeffs,
            low_states,
            high_states,
            low_rows: spec.low_matrix.rows.clone(),
            high_rows: spec.high_matrix.rows.clone(),
            delay_lines,
            delay_offsets,
            delay_write_pos,
            low_scratch: [0.0; HOA_CHANNELS],
            high_scratch: [0.0; HOA_CHANNELS],
            distance_gains,
            sanitized_count: 0,
        }
    }

    pub fn reset(&mut self) {
        for ch_states in &mut self.low_states {
            for s in ch_states {
                s.reset();
            }
        }
        for ch_states in &mut self.high_states {
            for s in ch_states {
                s.reset();
            }
        }
        for line in &mut self.delay_lines {
            for v in line {
                *v = 0.0;
            }
        }
        for pos in &mut self.delay_write_pos {
            *pos = 0;
        }
        self.low_scratch = [0.0; HOA_CHANNELS];
        self.high_scratch = [0.0; HOA_CHANNELS];
        self.sanitized_count = 0;
    }

    pub fn sanitized_sample_count(&self) -> u64 {
        self.sanitized_count
    }

    pub fn process_frame(
        &mut self,
        hoa_in: &[f64; HOA_CHANNELS],
        speakers_out: &mut [f64],
    ) -> Result<(), HoaDecoderError> {
        let spk_count = self.low_rows.len();
        if speakers_out.len() != spk_count {
            return Err(HoaDecoderError::SpeakerBufferLengthMismatch {
                expected: spk_count,
                actual: speakers_out.len(),
            });
        }

        let mut ch = 0usize;
        while ch < HOA_CHANNELS {
            let raw = hoa_in[ch];
            let x = if raw.is_finite() {
                sanitize_denormal(raw)
            } else {
                self.sanitized_count += 1;
                0.0
            };

            let mut lo = x;
            for (stage_idx, &coeff) in self.low_coeffs.iter().enumerate() {
                lo = self.low_states[ch][stage_idx].tick(coeff, lo);
            }
            let mut hi = x;
            for (stage_idx, &coeff) in self.high_coeffs.iter().enumerate() {
                hi = self.high_states[ch][stage_idx].tick(coeff, hi);
            }
            self.low_scratch[ch] = lo;
            self.high_scratch[ch] = hi;
            ch += 1;
        }

        let mut spk = 0usize;
        while spk < spk_count {
            let mut sum = 0.0;
            let l_row = &self.low_rows[spk];
            let h_row = &self.high_rows[spk];
            let mut c = 0usize;
            while c < HOA_CHANNELS {
                sum += l_row[c] * self.low_scratch[c] + h_row[c] * self.high_scratch[c];
                c += 1;
            }
            let sample = sanitize_denormal(sanitize_f64(sum * self.distance_gains[spk]));
            let line = &mut self.delay_lines[spk];
            let line_len = line.len();
            let write_idx = self.delay_write_pos[spk];
            line[write_idx] = sample;
            let delay = self.delay_offsets[spk];
            let read_idx = (write_idx + line_len - delay) % line_len;
            speakers_out[spk] = line[read_idx];
            self.delay_write_pos[spk] = (write_idx + 1) % line_len;
            spk += 1;
        }

        Ok(())
    }
}

pub struct DecoderSpecRegistry {
    entries: BTreeMap<String, DualBandHoaDecoderSpec>,
}

impl Default for DecoderSpecRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl DecoderSpecRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, key: &str, spec: DualBandHoaDecoderSpec) {
        self.entries.insert(key.to_string(), spec);
    }

    pub fn get(&self, key: &str) -> Result<&DualBandHoaDecoderSpec, HoaDecoderError> {
        self.entries
            .get(key)
            .ok_or_else(|| HoaDecoderError::PresetNotFound {
                preset_id: key.to_string(),
            })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn keys(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }
}

pub fn evaluate_single_direction(
    matrix: &BandMatrix,
    speakers: &[SpeakerPosition],
    convention: NormalizationConvention,
    azimuth_deg: f64,
    elevation_deg: f64,
) -> DirectionQualitySample {
    let sh = evaluate_sh_with_convention(azimuth_deg, elevation_deg, convention);
    let target_dir = SpeakerPosition::new("target", azimuth_deg, elevation_deg, 1.0).unit_vector();

    let mut pressure = 0.0;
    let mut energy = 0.0;
    let mut rv = [0.0; 3];
    let mut re = [0.0; 3];

    for (spk_idx, row) in matrix.rows.iter().enumerate() {
        let mut g = 0.0;
        for ch in 0..HOA_CHANNELS {
            g += row[ch] * sh[ch];
        }
        let g2 = g * g;
        let u = speakers[spk_idx].unit_vector();
        pressure += g;
        energy += g2;
        rv[0] += g * u[0];
        rv[1] += g * u[1];
        rv[2] += g * u[2];
        re[0] += g2 * u[0];
        re[1] += g2 * u[1];
        re[2] += g2 * u[2];
    }

    let (rv_mag, rv_err) = vector_metrics(rv, pressure, target_dir);
    let (re_mag, re_err) = vector_metrics(re, energy, target_dir);

    DirectionQualitySample {
        azimuth_deg,
        elevation_deg,
        pressure,
        energy,
        rv_magnitude: rv_mag,
        rv_angular_error_deg: rv_err,
        re_magnitude: re_mag,
        re_angular_error_deg: re_err,
    }
}

fn evaluate_band_quality(
    label: &'static str,
    matrix: &BandMatrix,
    speakers: &[SpeakerPosition],
    convention: NormalizationConvention,
    points: &[(f64, f64)],
) -> BandQualityReport {
    let n = points.len();
    if n == 0 {
        return BandQualityReport {
            band_label_zh: label,
            mean_pressure: 0.0,
            pressure_ripple_db: 0.0,
            mean_energy: 0.0,
            energy_ripple_db: 0.0,
            mean_rv: 0.0,
            mean_re: 0.0,
            mean_rv_error_deg: 0.0,
            mean_re_error_deg: 0.0,
            max_re_error_deg: 0.0,
            samples_evaluated: 0,
        };
    }

    let mut sum_p = 0.0;
    let mut sum_e = 0.0;
    let mut sum_rv = 0.0;
    let mut sum_re = 0.0;
    let mut sum_rv_err = 0.0;
    let mut sum_re_err = 0.0;
    let mut max_re_err = 0.0_f64;
    let mut min_p = f64::INFINITY;
    let mut max_p = f64::NEG_INFINITY;
    let mut min_e = f64::INFINITY;
    let mut max_e = f64::NEG_INFINITY;

    for &(az, el) in points {
        let s = evaluate_single_direction(matrix, speakers, convention, az, el);
        sum_p += s.pressure;
        sum_e += s.energy;
        sum_rv += s.rv_magnitude;
        sum_re += s.re_magnitude;
        sum_rv_err += s.rv_angular_error_deg;
        sum_re_err += s.re_angular_error_deg;
        max_re_err = max_re_err.max(s.re_angular_error_deg);
        min_p = min_p.min(s.pressure.abs());
        max_p = max_p.max(s.pressure.abs());
        min_e = min_e.min(s.energy);
        max_e = max_e.max(s.energy);
    }

    let inv_n = 1.0 / (n as f64);
    let pressure_ripple_db = if min_p > EPS {
        linear_to_db(max_p / min_p)
    } else {
        60.0
    };
    let energy_ripple_db = if min_e > EPS {
        10.0 * (max_e / min_e).log10()
    } else {
        60.0
    };

    BandQualityReport {
        band_label_zh: label,
        mean_pressure: sum_p * inv_n,
        pressure_ripple_db,
        mean_energy: sum_e * inv_n,
        energy_ripple_db,
        mean_rv: sum_rv * inv_n,
        mean_re: sum_re * inv_n,
        mean_rv_error_deg: sum_rv_err * inv_n,
        mean_re_error_deg: sum_re_err * inv_n,
        max_re_error_deg: max_re_err,
        samples_evaluated: n,
    }
}

fn vector_metrics(vec: [f64; 3], norm_denom: f64, target: [f64; 3]) -> (f64, f64) {
    if norm_denom.abs() < EPS {
        return (0.0, 180.0);
    }
    let nx = vec[0] / norm_denom;
    let ny = vec[1] / norm_denom;
    let nz = vec[2] / norm_denom;
    let mag = (nx * nx + ny * ny + nz * nz).sqrt();
    if mag < EPS {
        return (0.0, 180.0);
    }
    let dot = ((nx * target[0] + ny * target[1] + nz * target[2]) / mag).clamp(-1.0, 1.0);
    let err_deg = dot.acos() * 180.0 / PI;
    (mag, err_deg)
}

fn compute_band_gain_compensation(
    mode: GainMatchingMode,
    low_order_w: [f64; HOA_ORDER + 1],
    high_order_w: [f64; HOA_ORDER + 1],
) -> f64 {
    match mode {
        GainMatchingMode::None => 1.0,
        GainMatchingMode::PreserveEnergy => {
            let mut e_low = 0.0;
            let mut e_high = 0.0;
            for l in 0..=HOA_ORDER {
                let mult = (2 * l + 1) as f64;
                e_low += mult * low_order_w[l] * low_order_w[l];
                e_high += mult * high_order_w[l] * high_order_w[l];
            }
            if e_high > EPS {
                (e_low / e_high).sqrt()
            } else {
                1.0
            }
        }
        GainMatchingMode::PreservePressure => {
            let mut p_low = 0.0;
            let mut p_high = 0.0;
            for l in 0..=HOA_ORDER {
                let mult = (2 * l + 1) as f64;
                p_low += mult * low_order_w[l];
                p_high += mult * high_order_w[l];
            }
            if p_high > EPS { p_low / p_high } else { 1.0 }
        }
    }
}

fn compute_gram_matrix(y: &[[f64; HOA_CHANNELS]]) -> [[f64; HOA_CHANNELS]; HOA_CHANNELS] {
    let mut g = [[0.0; HOA_CHANNELS]; HOA_CHANNELS];
    for row in y {
        for i in 0..HOA_CHANNELS {
            let ri = row[i];
            for j in i..HOA_CHANNELS {
                g[i][j] += ri * row[j];
            }
        }
    }
    for i in 0..HOA_CHANNELS {
        for j in 0..i {
            g[i][j] = g[j][i];
        }
    }
    g
}

fn solve_tikhonov_pinv(
    y: &[[f64; HOA_CHANNELS]],
    lambda: f64,
) -> Result<Vec<[f64; HOA_CHANNELS]>, HoaDecoderError> {
    let mut a = compute_gram_matrix(y);
    let mut rhs = [[0.0; HOA_CHANNELS]; HOA_CHANNELS];
    let reg = lambda * lambda;
    for i in 0..HOA_CHANNELS {
        a[i][i] += reg;
        rhs[i][i] = 1.0;
    }

    for col in 0..HOA_CHANNELS {
        let mut pivot_row = col;
        let mut max_abs = a[col][col].abs();
        for r in (col + 1)..HOA_CHANNELS {
            let cand = a[r][col].abs();
            if cand > max_abs {
                max_abs = cand;
                pivot_row = r;
            }
        }
        if max_abs < 1.0e-11 {
            return Err(HoaDecoderError::SingularMatrix { pivot_index: col });
        }
        if pivot_row != col {
            a.swap(col, pivot_row);
            rhs.swap(col, pivot_row);
        }
        let inv_pivot = 1.0 / a[col][col];
        for c in col..HOA_CHANNELS {
            a[col][c] *= inv_pivot;
        }
        for c in 0..HOA_CHANNELS {
            rhs[col][c] *= inv_pivot;
        }
        for r in 0..HOA_CHANNELS {
            if r == col {
                continue;
            }
            let factor = a[r][col];
            if factor.abs() < 1.0e-15 {
                continue;
            }
            for c in col..HOA_CHANNELS {
                a[r][c] -= factor * a[col][c];
            }
            for c in 0..HOA_CHANNELS {
                rhs[r][c] -= factor * rhs[col][c];
            }
        }
    }

    let mut d = Vec::with_capacity(y.len());
    for row in y {
        let mut out = [0.0; HOA_CHANNELS];
        for j in 0..HOA_CHANNELS {
            let mut sum = 0.0;
            for k in 0..HOA_CHANNELS {
                sum += row[k] * rhs[k][j];
            }
            out[j] = sum;
        }
        d.push(out);
    }
    Ok(d)
}

fn solve_energy_preserving(
    y: &[[f64; HOA_CHANNELS]],
    eigenvalues: &[f64; HOA_CHANNELS],
    eigenvectors: &[[f64; HOA_CHANNELS]; HOA_CHANNELS],
    lambda: f64,
) -> Vec<[f64; HOA_CHANNELS]> {
    let mut inv_sqrt = [[0.0; HOA_CHANNELS]; HOA_CHANNELS];
    let reg = lambda * lambda;
    for k in 0..HOA_CHANNELS {
        let ev = eigenvalues[k];
        if ev <= 1.0e-10 {
            continue;
        }
        let w = 1.0 / (ev + reg).sqrt();
        for i in 0..HOA_CHANNELS {
            let vik = eigenvectors[i][k] * w;
            for j in i..HOA_CHANNELS {
                inv_sqrt[i][j] += vik * eigenvectors[j][k];
            }
        }
    }
    for i in 0..HOA_CHANNELS {
        for j in 0..i {
            inv_sqrt[i][j] = inv_sqrt[j][i];
        }
    }

    let mut d = Vec::with_capacity(y.len());
    for row in y {
        let mut out = [0.0; HOA_CHANNELS];
        for j in 0..HOA_CHANNELS {
            let mut sum = 0.0;
            for k in 0..HOA_CHANNELS {
                sum += row[k] * inv_sqrt[k][j];
            }
            out[j] = sum;
        }
        d.push(out);
    }
    d
}

fn jacobi_eigen_symmetric_16(
    mut a: [[f64; HOA_CHANNELS]; HOA_CHANNELS],
) -> Result<([f64; HOA_CHANNELS], [[f64; HOA_CHANNELS]; HOA_CHANNELS]), HoaDecoderError> {
    let mut v = [[0.0; HOA_CHANNELS]; HOA_CHANNELS];
    for i in 0..HOA_CHANNELS {
        v[i][i] = 1.0;
    }

    let max_iterations = 2000;
    let mut iter = 0usize;
    while iter < max_iterations {
        let mut p = 0usize;
        let mut q = 1usize;
        let mut max_off = 0.0_f64;
        for i in 0..HOA_CHANNELS {
            for j in (i + 1)..HOA_CHANNELS {
                let val = a[i][j].abs();
                if val > max_off {
                    max_off = val;
                    p = i;
                    q = j;
                }
            }
        }
        if max_off < 1.0e-11 {
            let mut evals = [0.0; HOA_CHANNELS];
            for i in 0..HOA_CHANNELS {
                evals[i] = a[i][i].max(0.0);
            }
            return Ok((evals, v));
        }

        let app = a[p][p];
        let aqq = a[q][q];
        let apq = a[p][q];
        let tau = (aqq - app) / (2.0 * apq);
        let t = if tau >= 0.0 {
            1.0 / (tau + (1.0 + tau * tau).sqrt())
        } else {
            -1.0 / (-tau + (1.0 + tau * tau).sqrt())
        };
        let c = 1.0 / (1.0 + t * t).sqrt();
        let s = t * c;

        a[p][p] = app - t * apq;
        a[q][q] = aqq + t * apq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;

        for r in 0..HOA_CHANNELS {
            if r == p || r == q {
                continue;
            }
            let arp = a[r][p];
            let arq = a[r][q];
            a[r][p] = c * arp - s * arq;
            a[p][r] = a[r][p];
            a[r][q] = s * arp + c * arq;
            a[q][r] = a[r][q];
        }

        for r in 0..HOA_CHANNELS {
            let vrp = v[r][p];
            let vrq = v[r][q];
            v[r][p] = c * vrp - s * vrq;
            v[r][q] = s * vrp + c * vrq;
        }
        iter += 1;
    }

    Err(HoaDecoderError::EigenConvergenceFailed { max_iterations })
}

fn singular_metrics_from_eigenvalues(eigenvalues: &[f64; HOA_CHANNELS]) -> (f64, f64, f64, usize) {
    let mut max_sv = 0.0_f64;
    let mut min_sv = f64::INFINITY;
    let mut rank = 0usize;
    for &ev in eigenvalues {
        let sv = ev.max(0.0).sqrt();
        max_sv = max_sv.max(sv);
        if sv > 1.0e-6 {
            min_sv = min_sv.min(sv);
            rank += 1;
        }
    }
    if rank == 0 || !min_sv.is_finite() {
        return (0.0, max_sv, f64::INFINITY, 0);
    }
    (min_sv, max_sv, max_sv / min_sv, rank)
}

fn cascade_response(stages: &[BiquadCoeffs], freq_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
    let mut re = 1.0;
    let mut im = 0.0;
    for &s in stages {
        let (sr, si) = s.response_complex(freq_hz, sample_rate_hz);
        let next_re = re * sr - im * si;
        let next_im = re * si + im * sr;
        re = next_re;
        im = next_im;
    }
    (re, im)
}

fn frobenius_norm(rows: &[[f64; HOA_CHANNELS]]) -> f64 {
    let mut sum = 0.0;
    for row in rows {
        for &v in row {
            sum += v * v;
        }
    }
    sum.sqrt()
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    20.0 * linear.abs().max(EPS).log10()
}

fn normalize_angle_deg(angle_deg: f64) -> f64 {
    let mut a = angle_deg % 360.0;
    if a > 180.0 {
        a -= 360.0;
    } else if a < -180.0 {
        a += 360.0;
    }
    a
}

fn sanitize_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

fn sanitize_f64(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

fn sanitize_denormal(v: f64) -> f64 {
    if v.abs() < DENORMAL_THRESHOLD { 0.0 } else { v }
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_f64(hash: u64, value: f64) -> u64 {
    fnv1a_bytes(hash, &sanitize_zero(value).to_bits().to_le_bytes())
}

#[cfg(test)]
mod tests;
