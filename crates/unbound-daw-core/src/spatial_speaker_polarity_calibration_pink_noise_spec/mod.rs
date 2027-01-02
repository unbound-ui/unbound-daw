use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const EPSILON_POWER: f64 = 1.0e-18;

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update(hash, &normalized.to_le_bytes())
}

fn normalize_signed_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn ms_to_frames(ms: u32, sample_rate_hz: u32) -> Result<u64, CalibrationError> {
    let numer = u64::from(ms).checked_mul(u64::from(sample_rate_hz)).ok_or(
        CalibrationError::ArithmeticOverflow {
            context: "毫秒转采样帧数时发生溢出",
        },
    )?;
    Ok((numer + 999) / 1000)
}

fn linear_rms_to_dbfs(rms: f64) -> f64 {
    let clamped = if rms > EPSILON_POWER {
        rms
    } else {
        EPSILON_POWER
    };
    normalize_signed_zero(20.0 * clamped.log10())
}

fn dbfs_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

#[derive(Debug, Clone, PartialEq)]
pub enum CalibrationError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidDuration {
        field: &'static str,
        value_ms: u32,
    },
    InvalidFadeDuration {
        fade_ms: u32,
        step_duration_ms: u32,
    },
    InvalidRepeatCount {
        repeat_count: u32,
    },
    InvalidSplTarget {
        target_spl_db: f64,
    },
    InvalidGeneratorLevel {
        generator_rms_dbfs: f64,
    },
    InvalidTolerance {
        tolerance_db: f64,
    },
    InvalidMaxTrim {
        max_trim_db: f64,
    },
    InvalidPolarityThreshold {
        threshold: f64,
    },
    EmptyChannelList,
    DuplicateChannelIndex {
        channel_index: usize,
    },
    ChannelNotFound {
        channel_index: usize,
    },
    InvalidChannelOrder {
        channel_index: usize,
    },
    InvalidNoiseSeed,
    InvalidBurstLength {
        frames: usize,
    },
    InvalidMeasurementValue {
        field: &'static str,
        value: f64,
    },
    SignalLengthMismatch {
        reference_len: usize,
        captured_len: usize,
    },
    EmptySignalBuffer,
    SessionAlreadyActive,
    SessionNotActive,
    SessionCompleted,
    ReferenceAlreadyLatched,
    ReferenceNotLatched,
    IncompleteMeasurements {
        missing_channels: Vec<usize>,
    },
    SplOutOfTolerance {
        channel_index: usize,
        deviation_db: f64,
        tolerance_db: f64,
    },
    PolarityInvertedDetected {
        channel_index: usize,
        correlation: f64,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl CalibrationError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!("采样率无效：{sample_rate_hz} Hz，必须在 8000 至 384000 Hz 之间")
            }
            Self::InvalidDuration { field, value_ms } => {
                format!("时长参数无效：{field}={value_ms} ms，必须大于 0")
            }
            Self::InvalidFadeDuration {
                fade_ms,
                step_duration_ms,
            } => {
                format!(
                    "淡入淡出时长无效：{fade_ms} ms 的两倍超过单步校准时长 {step_duration_ms} ms"
                )
            }
            Self::InvalidRepeatCount { repeat_count } => {
                format!("轮询重复次数无效：{repeat_count}，必须大于 0")
            }
            Self::InvalidSplTarget { target_spl_db } => {
                format!("目标声压级无效：{target_spl_db} dB SPL，必须在 40.0 至 110.0 之间")
            }
            Self::InvalidGeneratorLevel { generator_rms_dbfs } => {
                format!(
                    "粉红噪声参考电平无效：{generator_rms_dbfs} dBFS，必须在 -60.0 至 -3.0 之间"
                )
            }
            Self::InvalidTolerance { tolerance_db } => {
                format!("容差范围无效：{tolerance_db} dB，必须在 0.1 至 6.0 之间")
            }
            Self::InvalidMaxTrim { max_trim_db } => {
                format!("最大补偿增益上限无效：{max_trim_db} dB，必须在 0.5 至 24.0 之间")
            }
            Self::InvalidPolarityThreshold { threshold } => {
                format!("极性相关系数判定阈值无效：{threshold}，必须在 0.1 至 0.99 之间")
            }
            Self::EmptyChannelList => "校准通道列表为空，至少需要一个监听声道".to_string(),
            Self::DuplicateChannelIndex { channel_index } => {
                format!("检测到重复的声道索引：{channel_index}")
            }
            Self::ChannelNotFound { channel_index } => {
                format!("未找到指定的监听声道索引：{channel_index}")
            }
            Self::InvalidChannelOrder { channel_index } => {
                format!("自定义轮询列表包含未定义的声道索引：{channel_index}")
            }
            Self::InvalidNoiseSeed => "粉红噪声发生器随机种子不能为 0".to_string(),
            Self::InvalidBurstLength { frames } => {
                format!("粉红噪声突发帧数无效：{frames}，必须在 64 至 480000 之间")
            }
            Self::InvalidMeasurementValue { field, value } => {
                format!("测量数值无效或非有限值：{field}={value}")
            }
            Self::SignalLengthMismatch {
                reference_len,
                captured_len,
            } => {
                format!("参考信号与采集信号长度不一致：参考 {reference_len}，采集 {captured_len}")
            }
            Self::EmptySignalBuffer => "极性检测输入信号缓冲区为空".to_string(),
            Self::SessionAlreadyActive => "校准会话已处于运行状态，请先中止或重置".to_string(),
            Self::SessionNotActive => "校准会话尚未启动或已结束".to_string(),
            Self::SessionCompleted => "校准序列已全部完成，无法继续步进".to_string(),
            Self::ReferenceAlreadyLatched => "参考电平已锁存，请先解锁后再重新校准".to_string(),
            Self::ReferenceNotLatched => "当前尚未锁存参考电平".to_string(),
            Self::IncompleteMeasurements { missing_channels } => {
                format!("存在尚未完成测量的声道，无法锁存：{missing_channels:?}")
            }
            Self::SplOutOfTolerance {
                channel_index,
                deviation_db,
                tolerance_db,
            } => {
                format!(
                    "声道 {channel_index} 声压级偏差 {deviation_db:.2} dB 超出允许容差 ±{tolerance_db:.2} dB"
                )
            }
            Self::PolarityInvertedDetected {
                channel_index,
                correlation,
            } => {
                format!("声道 {channel_index} 检测到反相极性（相关系数 {correlation:.3}）")
            }
            Self::ArithmeticOverflow { context } => format!("算术计算溢出：{context}"),
        }
    }
}

impl fmt::Display for CalibrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for CalibrationError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerChannelRole {
    Mono,
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRear,
    RightRear,
    LeftTopFront,
    RightTopFront,
    LeftTopRear,
    RightTopRear,
    LeftWide,
    RightWide,
}

impl SpeakerChannelRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Left => "左前",
            Self::Right => "右前",
            Self::Center => "中置",
            Self::Lfe => "低频效果",
            Self::LeftSurround => "左环绕",
            Self::RightSurround => "右环绕",
            Self::LeftRear => "左后环绕",
            Self::RightRear => "右后环绕",
            Self::LeftTopFront => "左顶前",
            Self::RightTopFront => "右顶前",
            Self::LeftTopRear => "左顶后",
            Self::RightTopRear => "右顶后",
            Self::LeftWide => "左宽声道",
            Self::RightWide => "右宽声道",
        }
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeakerLayoutPreset {
    Stereo20,
    Lcr30,
    Quad40,
    Surround51,
    Surround71,
    Atmos514,
    Atmos714,
    Atmos914,
}

impl SpeakerLayoutPreset {
    pub fn roles(self) -> Vec<SpeakerChannelRole> {
        match self {
            Self::Stereo20 => vec![SpeakerChannelRole::Left, SpeakerChannelRole::Right],
            Self::Lcr30 => vec![
                SpeakerChannelRole::Left,
                SpeakerChannelRole::Right,
                SpeakerChannelRole::Center,
            ],
            Self::Quad40 => vec![
                SpeakerChannelRole::Left,
                SpeakerChannelRole::Right,
                SpeakerChannelRole::LeftSurround,
                SpeakerChannelRole::RightSurround,
            ],
            Self::Surround51 => vec![
                SpeakerChannelRole::Left,
                SpeakerChannelRole::Right,
                SpeakerChannelRole::Center,
                SpeakerChannelRole::Lfe,
                SpeakerChannelRole::LeftSurround,
                SpeakerChannelRole::RightSurround,
            ],
            Self::Surround71 => vec![
                SpeakerChannelRole::Left,
                SpeakerChannelRole::Right,
                SpeakerChannelRole::Center,
                SpeakerChannelRole::Lfe,
                SpeakerChannelRole::LeftSurround,
                SpeakerChannelRole::RightSurround,
                SpeakerChannelRole::LeftRear,
                SpeakerChannelRole::RightRear,
            ],
            Self::Atmos514 => vec![
                SpeakerChannelRole::Left,
                SpeakerChannelRole::Right,
                SpeakerChannelRole::Center,
                SpeakerChannelRole::Lfe,
                SpeakerChannelRole::LeftSurround,
                SpeakerChannelRole::RightSurround,
                SpeakerChannelRole::LeftTopFront,
                SpeakerChannelRole::RightTopFront,
                SpeakerChannelRole::LeftTopRear,
                SpeakerChannelRole::RightTopRear,
            ],
            Self::Atmos714 => vec![
                SpeakerChannelRole::Left,
                SpeakerChannelRole::Right,
                SpeakerChannelRole::Center,
                SpeakerChannelRole::Lfe,
                SpeakerChannelRole::LeftSurround,
                SpeakerChannelRole::RightSurround,
                SpeakerChannelRole::LeftRear,
                SpeakerChannelRole::RightRear,
                SpeakerChannelRole::LeftTopFront,
                SpeakerChannelRole::RightTopFront,
                SpeakerChannelRole::LeftTopRear,
                SpeakerChannelRole::RightTopRear,
            ],
            Self::Atmos914 => vec![
                SpeakerChannelRole::Left,
                SpeakerChannelRole::Right,
                SpeakerChannelRole::Center,
                SpeakerChannelRole::Lfe,
                SpeakerChannelRole::LeftWide,
                SpeakerChannelRole::RightWide,
                SpeakerChannelRole::LeftSurround,
                SpeakerChannelRole::RightSurround,
                SpeakerChannelRole::LeftRear,
                SpeakerChannelRole::RightRear,
                SpeakerChannelRole::LeftTopFront,
                SpeakerChannelRole::RightTopFront,
                SpeakerChannelRole::LeftTopRear,
                SpeakerChannelRole::RightTopRear,
            ],
        }
    }

    pub fn build_descriptors(self) -> Vec<SpeakerChannelDescriptor> {
        self.roles()
            .into_iter()
            .enumerate()
            .map(|(channel_index, role)| SpeakerChannelDescriptor {
                channel_index,
                role,
                label_zh: role.label_zh(),
                is_lfe: role.is_lfe(),
            })
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeakerChannelDescriptor {
    pub channel_index: usize,
    pub role: SpeakerChannelRole,
    pub label_zh: &'static str,
    pub is_lfe: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationStandard {
    KSystemK20,
    KSystemK14,
    KSystemK12,
    DolbyFilm85DbSpl,
    DolbyNearfield79DbSpl,
    EbuR128Monitor78DbSpl,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeightingCurve {
    CWeightedSlow,
    AWeightedSlow,
    FlatZWeighted,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceLevelConfig {
    pub standard: CalibrationStandard,
    pub target_spl_db: f64,
    pub generator_rms_dbfs: f64,
    pub lfe_in_band_boost_db: f64,
    pub tolerance_db: f64,
    pub polarity_warn_correlation: f64,
    pub max_trim_db: f64,
    pub weighting: WeightingCurve,
}

impl ReferenceLevelConfig {
    pub fn from_standard(standard: CalibrationStandard) -> Self {
        match standard {
            CalibrationStandard::KSystemK20 => Self {
                standard,
                target_spl_db: 83.0,
                generator_rms_dbfs: -20.0,
                lfe_in_band_boost_db: 10.0,
                tolerance_db: 0.5,
                polarity_warn_correlation: 0.5,
                max_trim_db: 12.0,
                weighting: WeightingCurve::CWeightedSlow,
            },
            CalibrationStandard::KSystemK14 => Self {
                standard,
                target_spl_db: 77.0,
                generator_rms_dbfs: -14.0,
                lfe_in_band_boost_db: 10.0,
                tolerance_db: 0.5,
                polarity_warn_correlation: 0.5,
                max_trim_db: 12.0,
                weighting: WeightingCurve::CWeightedSlow,
            },
            CalibrationStandard::KSystemK12 => Self {
                standard,
                target_spl_db: 75.0,
                generator_rms_dbfs: -12.0,
                lfe_in_band_boost_db: 10.0,
                tolerance_db: 0.5,
                polarity_warn_correlation: 0.5,
                max_trim_db: 12.0,
                weighting: WeightingCurve::CWeightedSlow,
            },
            CalibrationStandard::DolbyFilm85DbSpl => Self {
                standard,
                target_spl_db: 85.0,
                generator_rms_dbfs: -20.0,
                lfe_in_band_boost_db: 10.0,
                tolerance_db: 0.5,
                polarity_warn_correlation: 0.6,
                max_trim_db: 12.0,
                weighting: WeightingCurve::CWeightedSlow,
            },
            CalibrationStandard::DolbyNearfield79DbSpl => Self {
                standard,
                target_spl_db: 79.0,
                generator_rms_dbfs: -20.0,
                lfe_in_band_boost_db: 10.0,
                tolerance_db: 0.5,
                polarity_warn_correlation: 0.6,
                max_trim_db: 12.0,
                weighting: WeightingCurve::CWeightedSlow,
            },
            CalibrationStandard::EbuR128Monitor78DbSpl | CalibrationStandard::Custom => Self {
                standard,
                target_spl_db: 78.0,
                generator_rms_dbfs: -20.0,
                lfe_in_band_boost_db: 10.0,
                tolerance_db: 0.5,
                polarity_warn_correlation: 0.5,
                max_trim_db: 12.0,
                weighting: WeightingCurve::CWeightedSlow,
            },
        }
    }

    pub fn validate(&self) -> Result<(), CalibrationError> {
        if !self.target_spl_db.is_finite() || !(40.0..=110.0).contains(&self.target_spl_db) {
            return Err(CalibrationError::InvalidSplTarget {
                target_spl_db: self.target_spl_db,
            });
        }
        if !self.generator_rms_dbfs.is_finite()
            || !(-60.0..=-3.0).contains(&self.generator_rms_dbfs)
        {
            return Err(CalibrationError::InvalidGeneratorLevel {
                generator_rms_dbfs: self.generator_rms_dbfs,
            });
        }
        if !self.lfe_in_band_boost_db.is_finite()
            || !(0.0..=20.0).contains(&self.lfe_in_band_boost_db)
        {
            return Err(CalibrationError::InvalidMeasurementValue {
                field: "lfe_in_band_boost_db",
                value: self.lfe_in_band_boost_db,
            });
        }
        if !self.tolerance_db.is_finite() || !(0.1..=6.0).contains(&self.tolerance_db) {
            return Err(CalibrationError::InvalidTolerance {
                tolerance_db: self.tolerance_db,
            });
        }
        if !self.polarity_warn_correlation.is_finite()
            || !(0.1..=0.99).contains(&self.polarity_warn_correlation)
        {
            return Err(CalibrationError::InvalidPolarityThreshold {
                threshold: self.polarity_warn_correlation,
            });
        }
        if !self.max_trim_db.is_finite() || !(0.5..=24.0).contains(&self.max_trim_db) {
            return Err(CalibrationError::InvalidMaxTrim {
                max_trim_db: self.max_trim_db,
            });
        }
        Ok(())
    }

    pub fn target_spl_for_channel(&self, is_lfe: bool) -> f64 {
        if is_lfe {
            self.target_spl_db + self.lfe_in_band_boost_db
        } else {
            self.target_spl_db
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinkNoiseConfig {
    pub seed: u64,
    pub target_rms_dbfs: f64,
    pub peak_ceiling_dbfs: f64,
    pub correlated_channels: bool,
}

impl PinkNoiseConfig {
    pub fn validate(&self) -> Result<(), CalibrationError> {
        if self.seed == 0 {
            return Err(CalibrationError::InvalidNoiseSeed);
        }
        if !self.target_rms_dbfs.is_finite() || !(-60.0..=-3.0).contains(&self.target_rms_dbfs) {
            return Err(CalibrationError::InvalidGeneratorLevel {
                generator_rms_dbfs: self.target_rms_dbfs,
            });
        }
        if !self.peak_ceiling_dbfs.is_finite() || !(-24.0..=0.0).contains(&self.peak_ceiling_dbfs) {
            return Err(CalibrationError::InvalidMeasurementValue {
                field: "peak_ceiling_dbfs",
                value: self.peak_ceiling_dbfs,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PinkNoiseBurst {
    pub samples: Vec<f64>,
    pub measured_rms_dbfs: f64,
    pub measured_peak_dbfs: f64,
    pub crest_factor_db: f64,
    pub fingerprint: u64,
}

#[derive(Debug, Clone)]
pub struct PinkNoiseGenerator {
    state: u64,
    b0: f64,
    b1: f64,
    b2: f64,
    b3: f64,
    b4: f64,
    b5: f64,
    b6: f64,
    config: PinkNoiseConfig,
}

impl PinkNoiseGenerator {
    pub fn new(config: PinkNoiseConfig) -> Result<Self, CalibrationError> {
        config.validate()?;
        Ok(Self {
            state: config.seed,
            b0: 0.0,
            b1: 0.0,
            b2: 0.0,
            b3: 0.0,
            b4: 0.0,
            b5: 0.0,
            b6: 0.0,
            config,
        })
    }

    pub fn for_channel(
        config: PinkNoiseConfig,
        channel_index: usize,
    ) -> Result<Self, CalibrationError> {
        config.validate()?;
        let effective_seed = if config.correlated_channels {
            config.seed
        } else {
            let mix = (channel_index as u64)
                .wrapping_add(1)
                .wrapping_mul(0x9e37_79b9_7f4a_7c15);
            let combined = config.seed ^ mix;
            if combined == 0 {
                0x6a09_e667_f3bc_c909
            } else {
                combined
            }
        };
        Ok(Self {
            state: effective_seed,
            b0: 0.0,
            b1: 0.0,
            b2: 0.0,
            b3: 0.0,
            b4: 0.0,
            b5: 0.0,
            b6: 0.0,
            config,
        })
    }

    fn next_white(&mut self) -> f64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        let scaled = x.wrapping_mul(0x2545_f491_4f6c_dd1d);
        let unit = (scaled >> 11) as f64 / ((1u64 << 53) as f64);
        unit * 2.0 - 1.0
    }

    pub fn next_sample(&mut self) -> f64 {
        let white = self.next_white();
        self.b0 = 0.99886 * self.b0 + white * 0.0555179;
        self.b1 = 0.99332 * self.b1 + white * 0.0750759;
        self.b2 = 0.96900 * self.b2 + white * 0.1538520;
        self.b3 = 0.86650 * self.b3 + white * 0.3104856;
        self.b4 = 0.55000 * self.b4 + white * 0.5329522;
        self.b5 = -0.7616 * self.b5 - white * 0.0168980;
        let pink =
            self.b0 + self.b1 + self.b2 + self.b3 + self.b4 + self.b5 + self.b6 + white * 0.5362;
        self.b6 = white * 0.115926;
        pink * 0.11
    }

    pub fn render_burst(&mut self, frames: usize) -> Result<PinkNoiseBurst, CalibrationError> {
        if !(64..=480_000).contains(&frames) {
            return Err(CalibrationError::InvalidBurstLength { frames });
        }
        let mut samples = Vec::with_capacity(frames);
        let mut sum_sq = 0.0;
        for _ in 0..frames {
            let s = self.next_sample();
            sum_sq += s * s;
            samples.push(s);
        }
        let raw_rms = (sum_sq / frames as f64).sqrt();
        let target_rms = dbfs_to_linear(self.config.target_rms_dbfs);
        let ceiling = dbfs_to_linear(self.config.peak_ceiling_dbfs);
        let scale = if raw_rms > EPSILON_POWER {
            target_rms / raw_rms
        } else {
            0.0
        };
        let mut final_sum_sq = 0.0;
        let mut peak = 0.0_f64;
        let mut hash = FNV_OFFSET_BASIS;
        for sample in &mut samples {
            let scaled = *sample * scale;
            let clamped = if scaled > ceiling {
                ceiling
            } else if scaled < -ceiling {
                -ceiling
            } else {
                scaled
            };
            let normalized = normalize_signed_zero(clamped);
            *sample = normalized;
            final_sum_sq += normalized * normalized;
            let abs_val = normalized.abs();
            if abs_val > peak {
                peak = abs_val;
            }
            hash = fnv1a_update_f64(hash, normalized);
        }
        let measured_rms = (final_sum_sq / frames as f64).sqrt();
        let measured_rms_dbfs = linear_rms_to_dbfs(measured_rms);
        let measured_peak_dbfs = linear_rms_to_dbfs(peak);
        let crest_factor_db = normalize_signed_zero(measured_peak_dbfs - measured_rms_dbfs);
        Ok(PinkNoiseBurst {
            samples,
            measured_rms_dbfs,
            measured_peak_dbfs,
            crest_factor_db,
            fingerprint: hash,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolarityState {
    Unmeasured,
    InPhase,
    Inverted,
    Ambiguous,
}

impl PolarityState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unmeasured => "未测量",
            Self::InPhase => "正相",
            Self::Inverted => "反相",
            Self::Ambiguous => "不确定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolarityMeasurement {
    pub correlation: f64,
    pub state: PolarityState,
    pub recommend_invert: bool,
}

pub fn evaluate_polarity(
    reference: &[f64],
    captured: &[f64],
    threshold: f64,
) -> Result<PolarityMeasurement, CalibrationError> {
    if !threshold.is_finite() || !(0.1..=0.99).contains(&threshold) {
        return Err(CalibrationError::InvalidPolarityThreshold { threshold });
    }
    if reference.is_empty() || captured.is_empty() {
        return Err(CalibrationError::EmptySignalBuffer);
    }
    if reference.len() != captured.len() {
        return Err(CalibrationError::SignalLengthMismatch {
            reference_len: reference.len(),
            captured_len: captured.len(),
        });
    }
    let mut dot = 0.0_f64;
    let mut ref_energy = 0.0_f64;
    let mut cap_energy = 0.0_f64;
    for (&r, &c) in reference.iter().zip(captured.iter()) {
        if !r.is_finite() {
            return Err(CalibrationError::InvalidMeasurementValue {
                field: "reference_sample",
                value: r,
            });
        }
        if !c.is_finite() {
            return Err(CalibrationError::InvalidMeasurementValue {
                field: "captured_sample",
                value: c,
            });
        }
        dot += r * c;
        ref_energy += r * r;
        cap_energy += c * c;
    }
    let denom = (ref_energy * cap_energy).sqrt();
    let correlation = if denom > EPSILON_POWER {
        normalize_signed_zero((dot / denom).clamp(-1.0, 1.0))
    } else {
        0.0
    };
    let (state, recommend_invert) = if correlation >= threshold {
        (PolarityState::InPhase, false)
    } else if correlation <= -threshold {
        (PolarityState::Inverted, true)
    } else {
        (PolarityState::Ambiguous, false)
    };
    Ok(PolarityMeasurement {
        correlation,
        state,
        recommend_invert,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepMode {
    ManualStep,
    AutoTimedCycle,
    SingleChannelHold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationPhase {
    Idle,
    WarmupSilence,
    SplPinkNoise,
    PolarityImpulse,
    InterChannelGap,
    Completed,
    Aborted,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationSequenceConfig {
    pub sample_rate_hz: u32,
    pub warmup_ms: u32,
    pub step_duration_ms: u32,
    pub polarity_impulse_ms: u32,
    pub gap_ms: u32,
    pub fade_ms: u32,
    pub step_mode: StepMode,
    pub repeat_count: u32,
    pub include_lfe: bool,
    pub active_channels_override: Option<Vec<usize>>,
}

impl CalibrationSequenceConfig {
    pub fn default_auto(sample_rate_hz: u32) -> Self {
        Self {
            sample_rate_hz,
            warmup_ms: 250,
            step_duration_ms: 2000,
            polarity_impulse_ms: 500,
            gap_ms: 300,
            fade_ms: 50,
            step_mode: StepMode::AutoTimedCycle,
            repeat_count: 1,
            include_lfe: true,
            active_channels_override: None,
        }
    }

    pub fn validate(&self) -> Result<(), CalibrationError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(CalibrationError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.step_duration_ms == 0 {
            return Err(CalibrationError::InvalidDuration {
                field: "step_duration_ms",
                value_ms: self.step_duration_ms,
            });
        }
        if self.polarity_impulse_ms == 0 {
            return Err(CalibrationError::InvalidDuration {
                field: "polarity_impulse_ms",
                value_ms: self.polarity_impulse_ms,
            });
        }
        if self.fade_ms.saturating_mul(2) > self.step_duration_ms {
            return Err(CalibrationError::InvalidFadeDuration {
                fade_ms: self.fade_ms,
                step_duration_ms: self.step_duration_ms,
            });
        }
        if self.repeat_count == 0 {
            return Err(CalibrationError::InvalidRepeatCount {
                repeat_count: self.repeat_count,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationStep {
    pub step_index: usize,
    pub cycle_index: u32,
    pub channel_index: usize,
    pub role: SpeakerChannelRole,
    pub phase: CalibrationPhase,
    pub duration_frames: u64,
    pub fade_frames: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SplMeasurement {
    pub measured_spl_db: f64,
    pub target_spl_db: f64,
    pub deviation_db: f64,
    pub in_tolerance: bool,
    pub recommended_trim_db: f64,
    pub trim_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelCalibrationResult {
    pub channel_index: usize,
    pub role: SpeakerChannelRole,
    pub spl: Option<SplMeasurement>,
    pub polarity: PolarityMeasurement,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SequenceAuditEvent {
    pub at_frame: u64,
    pub from_phase: CalibrationPhase,
    pub to_phase: CalibrationPhase,
    pub channel_index: Option<usize>,
    pub detail_zh: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReferenceLatchState {
    Unlocked,
    Latched { revision: u64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceLatchSnapshot {
    pub revision: u64,
    pub standard: CalibrationStandard,
    pub target_spl_db: f64,
    pub generator_rms_dbfs: f64,
    pub weighting: WeightingCurve,
    pub latched_trims_db: BTreeMap<usize, f64>,
    pub latched_inverts: BTreeSet<usize>,
    pub measured_channels: BTreeSet<usize>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatchPolicy {
    pub require_all_channels_measured: bool,
    pub require_in_tolerance: bool,
    pub require_in_phase: bool,
}

impl LatchPolicy {
    pub fn strict() -> Self {
        Self {
            require_all_channels_measured: true,
            require_in_tolerance: true,
            require_in_phase: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CalibrationSession {
    channels: BTreeMap<usize, SpeakerChannelDescriptor>,
    poll_order: Vec<usize>,
    seq_config: CalibrationSequenceConfig,
    ref_config: ReferenceLevelConfig,
    steps: Vec<CalibrationStep>,
    current_step_pos: Option<usize>,
    frame_in_step: u64,
    total_frames_elapsed: u64,
    phase: CalibrationPhase,
    results: BTreeMap<usize, ChannelCalibrationResult>,
    audit_log: Vec<SequenceAuditEvent>,
    latch_state: ReferenceLatchState,
    latch_revision: u64,
    last_snapshot: Option<ReferenceLatchSnapshot>,
}

impl CalibrationSession {
    pub fn new(
        descriptors: Vec<SpeakerChannelDescriptor>,
        seq_config: CalibrationSequenceConfig,
        ref_config: ReferenceLevelConfig,
    ) -> Result<Self, CalibrationError> {
        if descriptors.is_empty() {
            return Err(CalibrationError::EmptyChannelList);
        }
        seq_config.validate()?;
        ref_config.validate()?;

        let mut channels = BTreeMap::new();
        let mut default_order = Vec::new();
        for desc in descriptors {
            if channels.contains_key(&desc.channel_index) {
                return Err(CalibrationError::DuplicateChannelIndex {
                    channel_index: desc.channel_index,
                });
            }
            if seq_config.include_lfe || !desc.is_lfe {
                default_order.push(desc.channel_index);
            }
            channels.insert(desc.channel_index, desc);
        }

        let poll_order = if let Some(ref custom) = seq_config.active_channels_override {
            let mut seen = BTreeSet::new();
            let mut validated = Vec::with_capacity(custom.len());
            for &ch in custom {
                if !channels.contains_key(&ch) {
                    return Err(CalibrationError::InvalidChannelOrder { channel_index: ch });
                }
                if seen.insert(ch) {
                    validated.push(ch);
                }
            }
            validated
        } else {
            default_order
        };

        if poll_order.is_empty() {
            return Err(CalibrationError::EmptyChannelList);
        }

        let warmup_frames = ms_to_frames(seq_config.warmup_ms, seq_config.sample_rate_hz)?;
        let pink_frames = ms_to_frames(seq_config.step_duration_ms, seq_config.sample_rate_hz)?;
        let impulse_frames =
            ms_to_frames(seq_config.polarity_impulse_ms, seq_config.sample_rate_hz)?;
        let gap_frames = ms_to_frames(seq_config.gap_ms, seq_config.sample_rate_hz)?;
        let fade_frames = ms_to_frames(seq_config.fade_ms, seq_config.sample_rate_hz)?;

        let mut steps = Vec::new();
        if warmup_frames > 0 {
            let first_ch = poll_order[0];
            let first_role = channels[&first_ch].role;
            steps.push(CalibrationStep {
                step_index: steps.len(),
                cycle_index: 0,
                channel_index: first_ch,
                role: first_role,
                phase: CalibrationPhase::WarmupSilence,
                duration_frames: warmup_frames,
                fade_frames: 0,
            });
        }

        for cycle in 0..seq_config.repeat_count {
            for (pos, &ch) in poll_order.iter().enumerate() {
                let role = channels[&ch].role;
                steps.push(CalibrationStep {
                    step_index: steps.len(),
                    cycle_index: cycle,
                    channel_index: ch,
                    role,
                    phase: CalibrationPhase::SplPinkNoise,
                    duration_frames: pink_frames,
                    fade_frames,
                });
                steps.push(CalibrationStep {
                    step_index: steps.len(),
                    cycle_index: cycle,
                    channel_index: ch,
                    role,
                    phase: CalibrationPhase::PolarityImpulse,
                    duration_frames: impulse_frames,
                    fade_frames: 0,
                });
                let is_very_last =
                    cycle + 1 == seq_config.repeat_count && pos + 1 == poll_order.len();
                if gap_frames > 0 && !is_very_last {
                    steps.push(CalibrationStep {
                        step_index: steps.len(),
                        cycle_index: cycle,
                        channel_index: ch,
                        role,
                        phase: CalibrationPhase::InterChannelGap,
                        duration_frames: gap_frames,
                        fade_frames: 0,
                    });
                }
            }
        }

        let mut results = BTreeMap::new();
        for (&ch, desc) in &channels {
            results.insert(
                ch,
                ChannelCalibrationResult {
                    channel_index: ch,
                    role: desc.role,
                    spl: None,
                    polarity: PolarityMeasurement {
                        correlation: 0.0,
                        state: PolarityState::Unmeasured,
                        recommend_invert: false,
                    },
                },
            );
        }

        Ok(Self {
            channels,
            poll_order,
            seq_config,
            ref_config,
            steps,
            current_step_pos: None,
            frame_in_step: 0,
            total_frames_elapsed: 0,
            phase: CalibrationPhase::Idle,
            results,
            audit_log: Vec::new(),
            latch_state: ReferenceLatchState::Unlocked,
            latch_revision: 0,
            last_snapshot: None,
        })
    }

    pub fn poll_order(&self) -> &[usize] {
        &self.poll_order
    }

    pub fn steps(&self) -> &[CalibrationStep] {
        &self.steps
    }

    pub fn phase(&self) -> CalibrationPhase {
        self.phase
    }

    pub fn latch_state(&self) -> &ReferenceLatchState {
        &self.latch_state
    }

    pub fn audit_log(&self) -> &[SequenceAuditEvent] {
        &self.audit_log
    }

    pub fn current_step(&self) -> Option<&CalibrationStep> {
        self.current_step_pos.and_then(|idx| self.steps.get(idx))
    }

    pub fn channel_result(&self, channel_index: usize) -> Option<&ChannelCalibrationResult> {
        self.results.get(&channel_index)
    }

    pub fn start(&mut self) -> Result<&CalibrationStep, CalibrationError> {
        if matches!(
            self.phase,
            CalibrationPhase::WarmupSilence
                | CalibrationPhase::SplPinkNoise
                | CalibrationPhase::PolarityImpulse
                | CalibrationPhase::InterChannelGap
        ) {
            return Err(CalibrationError::SessionAlreadyActive);
        }
        let first_phase = self.steps[0].phase;
        let first_ch = self.steps[0].channel_index;
        let from_phase = self.phase;
        self.current_step_pos = Some(0);
        self.frame_in_step = 0;
        self.phase = first_phase;
        self.audit_log.push(SequenceAuditEvent {
            at_frame: self.total_frames_elapsed,
            from_phase,
            to_phase: first_phase,
            channel_index: Some(first_ch),
            detail_zh: "启动多声道校准序列",
        });
        Ok(&self.steps[0])
    }

    pub fn abort(&mut self) -> Result<(), CalibrationError> {
        if matches!(
            self.phase,
            CalibrationPhase::Idle | CalibrationPhase::Completed | CalibrationPhase::Aborted
        ) {
            return Err(CalibrationError::SessionNotActive);
        }
        let from_phase = self.phase;
        let active_ch = self.current_step().map(|s| s.channel_index);
        self.phase = CalibrationPhase::Aborted;
        self.current_step_pos = None;
        self.frame_in_step = 0;
        self.audit_log.push(SequenceAuditEvent {
            at_frame: self.total_frames_elapsed,
            from_phase,
            to_phase: CalibrationPhase::Aborted,
            channel_index: active_ch,
            detail_zh: "用户中止校准序列",
        });
        Ok(())
    }

    pub fn reset(&mut self) {
        let from_phase = self.phase;
        self.current_step_pos = None;
        self.frame_in_step = 0;
        self.total_frames_elapsed = 0;
        self.phase = CalibrationPhase::Idle;
        self.audit_log.push(SequenceAuditEvent {
            at_frame: 0,
            from_phase,
            to_phase: CalibrationPhase::Idle,
            channel_index: None,
            detail_zh: "重置校准会话状态",
        });
    }

    pub fn step_next(&mut self) -> Result<CalibrationPhase, CalibrationError> {
        let pos = match self.current_step_pos {
            Some(p) => p,
            None => {
                if self.phase == CalibrationPhase::Completed {
                    return Err(CalibrationError::SessionCompleted);
                }
                return Err(CalibrationError::SessionNotActive);
            }
        };
        let from_phase = self.phase;
        if pos + 1 >= self.steps.len() {
            self.current_step_pos = None;
            self.frame_in_step = 0;
            self.phase = CalibrationPhase::Completed;
            self.audit_log.push(SequenceAuditEvent {
                at_frame: self.total_frames_elapsed,
                from_phase,
                to_phase: CalibrationPhase::Completed,
                channel_index: None,
                detail_zh: "校准序列全部步进完成",
            });
            return Ok(CalibrationPhase::Completed);
        }
        let next_pos = pos + 1;
        let next_phase = self.steps[next_pos].phase;
        let next_ch = self.steps[next_pos].channel_index;
        self.current_step_pos = Some(next_pos);
        self.frame_in_step = 0;
        self.phase = next_phase;
        self.audit_log.push(SequenceAuditEvent {
            at_frame: self.total_frames_elapsed,
            from_phase,
            to_phase: next_phase,
            channel_index: Some(next_ch),
            detail_zh: "步进至下一校准步骤",
        });
        Ok(next_phase)
    }

    pub fn step_prev(&mut self) -> Result<CalibrationPhase, CalibrationError> {
        let pos = self
            .current_step_pos
            .ok_or(CalibrationError::SessionNotActive)?;
        if pos == 0 {
            self.frame_in_step = 0;
            return Ok(self.phase);
        }
        let from_phase = self.phase;
        let prev_pos = pos - 1;
        let prev_phase = self.steps[prev_pos].phase;
        let prev_ch = self.steps[prev_pos].channel_index;
        self.current_step_pos = Some(prev_pos);
        self.frame_in_step = 0;
        self.phase = prev_phase;
        self.audit_log.push(SequenceAuditEvent {
            at_frame: self.total_frames_elapsed,
            from_phase,
            to_phase: prev_phase,
            channel_index: Some(prev_ch),
            detail_zh: "回退至上一校准步骤",
        });
        Ok(prev_phase)
    }

    pub fn jump_to_channel(
        &mut self,
        channel_index: usize,
    ) -> Result<&CalibrationStep, CalibrationError> {
        if !self.channels.contains_key(&channel_index) {
            return Err(CalibrationError::ChannelNotFound { channel_index });
        }
        let target_pos = self
            .steps
            .iter()
            .position(|s| {
                s.channel_index == channel_index && s.phase == CalibrationPhase::SplPinkNoise
            })
            .ok_or(CalibrationError::ChannelNotFound { channel_index })?;
        let from_phase = self.phase;
        let target_phase = self.steps[target_pos].phase;
        self.current_step_pos = Some(target_pos);
        self.frame_in_step = 0;
        self.phase = target_phase;
        self.audit_log.push(SequenceAuditEvent {
            at_frame: self.total_frames_elapsed,
            from_phase,
            to_phase: target_phase,
            channel_index: Some(channel_index),
            detail_zh: "跳转至指定声道粉红噪声校准",
        });
        Ok(&self.steps[target_pos])
    }

    pub fn advance_frames(&mut self, frames: u64) -> Result<CalibrationPhase, CalibrationError> {
        if self.current_step_pos.is_none() {
            return Err(CalibrationError::SessionNotActive);
        }
        self.total_frames_elapsed = self.total_frames_elapsed.checked_add(frames).ok_or(
            CalibrationError::ArithmeticOverflow {
                context: "累计校准帧数溢出",
            },
        )?;
        if self.seq_config.step_mode != StepMode::AutoTimedCycle {
            self.frame_in_step = self.frame_in_step.saturating_add(frames);
            return Ok(self.phase);
        }
        let mut remaining = frames;
        while let Some(pos) = self.current_step_pos {
            let step_len = self.steps[pos].duration_frames;
            let left_in_step = step_len.saturating_sub(self.frame_in_step);
            if remaining < left_in_step {
                self.frame_in_step = self.frame_in_step.saturating_add(remaining);
                return Ok(self.phase);
            }
            remaining = remaining.saturating_sub(left_in_step);
            let next_phase = self.step_next()?;
            if next_phase == CalibrationPhase::Completed {
                return Ok(CalibrationPhase::Completed);
            }
        }
        Ok(self.phase)
    }

    pub fn record_spl_measurement(
        &mut self,
        channel_index: usize,
        measured_spl_db: f64,
    ) -> Result<SplMeasurement, CalibrationError> {
        if matches!(self.latch_state, ReferenceLatchState::Latched { .. }) {
            return Err(CalibrationError::ReferenceAlreadyLatched);
        }
        if !measured_spl_db.is_finite() {
            return Err(CalibrationError::InvalidMeasurementValue {
                field: "measured_spl_db",
                value: measured_spl_db,
            });
        }
        let desc = self
            .channels
            .get(&channel_index)
            .ok_or(CalibrationError::ChannelNotFound { channel_index })?;
        let target_spl_db = self.ref_config.target_spl_for_channel(desc.is_lfe);
        let deviation_db = normalize_signed_zero(measured_spl_db - target_spl_db);
        let in_tolerance = deviation_db.abs() <= self.ref_config.tolerance_db;
        let raw_trim = normalize_signed_zero(-deviation_db);
        let max_trim = self.ref_config.max_trim_db;
        let (recommended_trim_db, trim_clamped) = if raw_trim > max_trim {
            (max_trim, true)
        } else if raw_trim < -max_trim {
            (-max_trim, true)
        } else {
            (raw_trim, false)
        };
        let measurement = SplMeasurement {
            measured_spl_db,
            target_spl_db,
            deviation_db,
            in_tolerance,
            recommended_trim_db,
            trim_clamped,
        };
        if let Some(entry) = self.results.get_mut(&channel_index) {
            entry.spl = Some(measurement.clone());
        }
        Ok(measurement)
    }

    pub fn record_polarity_measurement(
        &mut self,
        channel_index: usize,
        reference: &[f64],
        captured: &[f64],
    ) -> Result<PolarityMeasurement, CalibrationError> {
        if matches!(self.latch_state, ReferenceLatchState::Latched { .. }) {
            return Err(CalibrationError::ReferenceAlreadyLatched);
        }
        if !self.channels.contains_key(&channel_index) {
            return Err(CalibrationError::ChannelNotFound { channel_index });
        }
        let result = evaluate_polarity(
            reference,
            captured,
            self.ref_config.polarity_warn_correlation,
        )?;
        if let Some(entry) = self.results.get_mut(&channel_index) {
            entry.polarity = result;
        }
        Ok(result)
    }

    pub fn latch_reference_level(
        &mut self,
        policy: LatchPolicy,
    ) -> Result<ReferenceLatchSnapshot, CalibrationError> {
        if matches!(self.latch_state, ReferenceLatchState::Latched { .. }) {
            return Err(CalibrationError::ReferenceAlreadyLatched);
        }

        let mut missing_channels = Vec::new();
        let mut latched_trims_db = BTreeMap::new();
        let mut latched_inverts = BTreeSet::new();
        let mut measured_channels = BTreeSet::new();

        for &ch in &self.poll_order {
            let entry = &self.results[&ch];
            let spl_opt = &entry.spl;
            let pol = &entry.polarity;
            if spl_opt.is_none() || pol.state == PolarityState::Unmeasured {
                missing_channels.push(ch);
                continue;
            }
            if let Some(spl) = spl_opt {
                if policy.require_in_tolerance && !spl.in_tolerance {
                    return Err(CalibrationError::SplOutOfTolerance {
                        channel_index: ch,
                        deviation_db: spl.deviation_db,
                        tolerance_db: self.ref_config.tolerance_db,
                    });
                }
                latched_trims_db.insert(ch, spl.recommended_trim_db);
                measured_channels.insert(ch);
            }
            if policy.require_in_phase && pol.state == PolarityState::Inverted {
                return Err(CalibrationError::PolarityInvertedDetected {
                    channel_index: ch,
                    correlation: pol.correlation,
                });
            }
            if pol.recommend_invert {
                latched_inverts.insert(ch);
            }
        }

        if policy.require_all_channels_measured && !missing_channels.is_empty() {
            return Err(CalibrationError::IncompleteMeasurements { missing_channels });
        }

        self.latch_revision =
            self.latch_revision
                .checked_add(1)
                .ok_or(CalibrationError::ArithmeticOverflow {
                    context: "参考电平锁存版本号溢出",
                })?;

        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_update(hash, &self.latch_revision.to_le_bytes());
        hash = fnv1a_update_f64(hash, self.ref_config.target_spl_db);
        hash = fnv1a_update_f64(hash, self.ref_config.generator_rms_dbfs);
        for (&ch, &trim) in &latched_trims_db {
            hash = fnv1a_update(hash, &(ch as u64).to_le_bytes());
            hash = fnv1a_update_f64(hash, trim);
        }
        for &ch in &latched_inverts {
            hash = fnv1a_update(hash, &(ch as u64).to_le_bytes());
            hash = fnv1a_update(hash, &[1]);
        }

        let snapshot = ReferenceLatchSnapshot {
            revision: self.latch_revision,
            standard: self.ref_config.standard,
            target_spl_db: self.ref_config.target_spl_db,
            generator_rms_dbfs: self.ref_config.generator_rms_dbfs,
            weighting: self.ref_config.weighting,
            latched_trims_db,
            latched_inverts,
            measured_channels,
            fingerprint: hash,
        };
        self.latch_state = ReferenceLatchState::Latched {
            revision: self.latch_revision,
        };
        self.last_snapshot = Some(snapshot.clone());
        self.audit_log.push(SequenceAuditEvent {
            at_frame: self.total_frames_elapsed,
            from_phase: self.phase,
            to_phase: self.phase,
            channel_index: None,
            detail_zh: "已锁存多声道参考电平与补偿增益",
        });
        Ok(snapshot)
    }

    pub fn unlock_reference(&mut self) -> Result<(), CalibrationError> {
        if !matches!(self.latch_state, ReferenceLatchState::Latched { .. }) {
            return Err(CalibrationError::ReferenceNotLatched);
        }
        self.latch_state = ReferenceLatchState::Unlocked;
        self.audit_log.push(SequenceAuditEvent {
            at_frame: self.total_frames_elapsed,
            from_phase: self.phase,
            to_phase: self.phase,
            channel_index: None,
            detail_zh: "已解锁参考电平以允许重新校准",
        });
        Ok(())
    }

    pub fn last_snapshot(&self) -> Option<&ReferenceLatchSnapshot> {
        self.last_snapshot.as_ref()
    }
}

#[cfg(test)]
mod tests;
