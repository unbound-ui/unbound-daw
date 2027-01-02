use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetBitDepth {
    Int16,
    Int24,
    Float32,
}

impl TargetBitDepth {
    pub fn bits(&self) -> u8 {
        match self {
            Self::Int16 => 16,
            Self::Int24 => 24,
            Self::Float32 => 32,
        }
    }

    pub fn is_float(&self) -> bool {
        matches!(self, Self::Float32)
    }

    pub fn is_integer(&self) -> bool {
        !self.is_float()
    }

    pub fn lsb_amplitude(&self) -> f64 {
        match self {
            Self::Int16 => 1.0 / 32_768.0,
            Self::Int24 => 1.0 / 8_388_608.0,
            Self::Float32 => 0.0,
        }
    }

    pub fn default_silence_threshold_db(&self) -> f64 {
        match self {
            Self::Int16 => -96.0,
            Self::Int24 => -140.0,
            Self::Float32 => -160.0,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Int16 => "16位整数",
            Self::Int24 => "24位整数",
            Self::Float32 => "32位浮点",
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Int16 => "16i",
            Self::Int24 => "24i",
            Self::Float32 => "32f",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DitherAlgorithm {
    None,
    Rpdf,
    Tpdf,
    Gaussian,
}

impl DitherAlgorithm {
    pub fn is_enabled(&self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn requires_prng(&self) -> bool {
        self.is_enabled()
    }

    pub fn peak_lsb(&self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Rpdf => 0.5,
            Self::Tpdf => 1.0,
            Self::Gaussian => 1.5,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "关闭抖动",
            Self::Rpdf => "矩形概率分布(RPDF)",
            Self::Tpdf => "三角概率分布(TPDF)",
            Self::Gaussian => "高斯近似抖动",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoiseShapingCurve {
    None,
    FirstOrder,
    SecondOrder,
    ThirdOrder,
    PsychoacousticLight,
    PsychoacousticHeavy,
}

impl NoiseShapingCurve {
    pub fn is_enabled(&self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn order(&self) -> u8 {
        match self {
            Self::None => 0,
            Self::FirstOrder => 1,
            Self::SecondOrder => 2,
            Self::ThirdOrder => 3,
            Self::PsychoacousticLight => 5,
            Self::PsychoacousticHeavy => 9,
        }
    }

    pub fn coefficients(&self) -> &'static [f64] {
        match self {
            Self::None => &[],
            Self::FirstOrder => &[1.0],
            Self::SecondOrder => &[2.0, -1.0],
            Self::ThirdOrder => &[1.623, -0.982, 0.109],
            Self::PsychoacousticLight => &[1.81, -1.49, 0.62, -0.18, 0.03],
            Self::PsychoacousticHeavy => &[
                2.033, -2.165, 1.959, -1.59, 0.6149, -0.34, 0.12, -0.04, 0.01,
            ],
        }
    }

    pub fn recommended_min_sample_rate_hz(&self) -> u32 {
        match self {
            Self::None | Self::FirstOrder | Self::SecondOrder => 22_050,
            Self::ThirdOrder => 44_100,
            Self::PsychoacousticLight => 44_100,
            Self::PsychoacousticHeavy => 48_000,
        }
    }

    pub fn estimated_snr_gain_db(&self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::FirstOrder => 4.2,
            Self::SecondOrder => 8.5,
            Self::ThirdOrder => 11.8,
            Self::PsychoacousticLight => 14.5,
            Self::PsychoacousticHeavy => 18.0,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "无噪声整形",
            Self::FirstOrder => "一阶整形",
            Self::SecondOrder => "二阶整形",
            Self::ThirdOrder => "三阶整形",
            Self::PsychoacousticLight => "轻度心理声学整形",
            Self::PsychoacousticHeavy => "重度心理声学整形",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExportFormat {
    Wav,
    Flac,
    Aiff,
    Ogg,
    Mp3,
    Aac,
}

impl ExportFormat {
    pub fn is_lossy(&self) -> bool {
        matches!(self, Self::Ogg | Self::Mp3 | Self::Aac)
    }

    pub fn supported_bit_depths(&self) -> &'static [TargetBitDepth] {
        match self {
            Self::Wav | Self::Aiff => &[
                TargetBitDepth::Int16,
                TargetBitDepth::Int24,
                TargetBitDepth::Float32,
            ],
            Self::Flac => &[TargetBitDepth::Int16, TargetBitDepth::Int24],
            Self::Ogg | Self::Mp3 | Self::Aac => &[TargetBitDepth::Int16],
        }
    }

    pub fn supports_bit_depth(&self, depth: TargetBitDepth) -> bool {
        self.supported_bit_depths().contains(&depth)
    }

    pub fn max_channels(&self) -> u16 {
        match self {
            Self::Wav | Self::Aiff => 32,
            Self::Flac | Self::Ogg | Self::Aac => 8,
            Self::Mp3 => 2,
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Aiff => "aiff",
            Self::Ogg => "ogg",
            Self::Mp3 => "mp3",
            Self::Aac => "aac",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Wav => "WAV",
            Self::Flac => "FLAC",
            Self::Aiff => "AIFF",
            Self::Ogg => "OGG",
            Self::Mp3 => "MP3",
            Self::Aac => "AAC",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SourceDitherState {
    UnprocessedFloat,
    AlreadyDithered,
    AlreadyQuantizedInt16,
    AlreadyQuantizedInt24,
}

impl SourceDitherState {
    pub fn blocks_new_dither(&self, target: TargetBitDepth) -> bool {
        match self {
            Self::UnprocessedFloat => false,
            Self::AlreadyDithered => true,
            Self::AlreadyQuantizedInt16 => target.is_integer(),
            Self::AlreadyQuantizedInt24 => matches!(target, TargetBitDepth::Int24),
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::UnprocessedFloat => "未抖动浮点源",
            Self::AlreadyDithered => "已抖动音频源",
            Self::AlreadyQuantizedInt16 => "已量化16位源",
            Self::AlreadyQuantizedInt24 => "已量化24位源",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BouncePlanError {
    UnsupportedFormatBitDepth {
        format: ExportFormat,
        bit_depth: TargetBitDepth,
    },
    DoubleDitherRisk {
        source_state: SourceDitherState,
        target_depth: TargetBitDepth,
    },
    DitherOnFloatTarget,
    ShapingWithoutDither,
    LossyFormatWithDither {
        format: ExportFormat,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    SampleRateTooLowForCurve {
        curve: NoiseShapingCurve,
        sample_rate_hz: u32,
        min_required_hz: u32,
    },
    InvalidChannelCount {
        format: ExportFormat,
        channels: u16,
    },
    InvalidSilenceThreshold {
        threshold_db: f64,
    },
    InvalidSilenceHoldSamples {
        hold_samples: u32,
    },
    InvalidDitherAmplitude {
        amplitude_lsb: f64,
    },
    EmptyFormatMatrix,
    DuplicateMatrixEntry {
        entry_key: String,
    },
    InvalidOutputName {
        reason: &'static str,
    },
    MissingMatrixEntry {
        entry_key: String,
    },
    InvalidSampleInput {
        index: usize,
    },
}

impl fmt::Display for BouncePlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedFormatBitDepth { format, bit_depth } => {
                write!(
                    f,
                    "导出格式{}不支持目标位深{}",
                    format.label(),
                    bit_depth.label()
                )
            }
            Self::DoubleDitherRisk {
                source_state,
                target_depth,
            } => {
                write!(
                    f,
                    "检测到二次抖动风险：源状态为{}，目标位深为{}",
                    source_state.label(),
                    target_depth.label()
                )
            }
            Self::DitherOnFloatTarget => write!(f, "32位浮点目标禁止启用抖动或噪声整形"),
            Self::ShapingWithoutDither => write!(f, "启用噪声整形前必须先启用抖动算法"),
            Self::LossyFormatWithDither { format } => {
                write!(f, "有损压缩格式{}不允许叠加抖动阶段", format.label())
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{}赫兹，必须在8000到384000之间",
                    sample_rate_hz
                )
            }
            Self::SampleRateTooLowForCurve {
                curve,
                sample_rate_hz,
                min_required_hz,
            } => {
                write!(
                    f,
                    "噪声整形曲线{}要求采样率至少{}赫兹，当前为{}赫兹",
                    curve.label(),
                    min_required_hz,
                    sample_rate_hz
                )
            }
            Self::InvalidChannelCount { format, channels } => {
                write!(
                    f,
                    "导出格式{}不支持{}声道，允许范围为1到{}",
                    format.label(),
                    channels,
                    format.max_channels()
                )
            }
            Self::InvalidSilenceThreshold { threshold_db } => {
                write!(
                    f,
                    "自静音门限无效：{}分贝，必须在-180到-24之间",
                    threshold_db
                )
            }
            Self::InvalidSilenceHoldSamples { hold_samples } => {
                write!(f, "自静音保持采样数无效：{}，上限为48000", hold_samples)
            }
            Self::InvalidDitherAmplitude { amplitude_lsb } => {
                write!(
                    f,
                    "抖动幅度无效：{}最低有效位，必须在0.0到2.0之间",
                    amplitude_lsb
                )
            }
            Self::EmptyFormatMatrix => write!(f, "多格式导出矩阵不能为空"),
            Self::DuplicateMatrixEntry { entry_key } => {
                write!(f, "导出矩阵存在重复条目：{}", entry_key)
            }
            Self::InvalidOutputName { reason } => write!(f, "输出标识无效：{}", reason),
            Self::MissingMatrixEntry { entry_key } => {
                write!(f, "导出矩阵缺少必需条目：{}", entry_key)
            }
            Self::InvalidSampleInput { index } => {
                write!(f, "输入音频采样包含非有限数值，位置索引：{}", index)
            }
        }
    }
}

impl Error for BouncePlanError {}

#[derive(Debug, Clone, PartialEq)]
pub struct SilenceGateConfig {
    pub enabled: bool,
    pub threshold_db: f64,
    pub hold_samples: u32,
}

impl SilenceGateConfig {
    pub fn default_for(target_depth: TargetBitDepth) -> Self {
        Self {
            enabled: target_depth.is_integer(),
            threshold_db: target_depth.default_silence_threshold_db(),
            hold_samples: 64,
        }
    }

    pub fn validate(&self) -> Result<(), BouncePlanError> {
        if !self.threshold_db.is_finite() || self.threshold_db < -180.0 || self.threshold_db > -24.0
        {
            return Err(BouncePlanError::InvalidSilenceThreshold {
                threshold_db: self.threshold_db,
            });
        }
        if self.hold_samples > 48_000 {
            return Err(BouncePlanError::InvalidSilenceHoldSamples {
                hold_samples: self.hold_samples,
            });
        }
        Ok(())
    }

    pub fn threshold_linear(&self) -> f64 {
        if !self.enabled {
            0.0
        } else {
            10.0_f64.powf(self.threshold_db / 20.0)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BounceDitherSpec {
    pub target_depth: TargetBitDepth,
    pub dither: DitherAlgorithm,
    pub noise_shaping: NoiseShapingCurve,
    pub amplitude_lsb: f64,
    pub source_state: SourceDitherState,
    pub allow_forced_redither: bool,
    pub silence_gate: SilenceGateConfig,
    pub sample_rate_hz: u32,
    pub channels: u16,
}

impl BounceDitherSpec {
    pub fn default_for(target_depth: TargetBitDepth, sample_rate_hz: u32, channels: u16) -> Self {
        let (dither, noise_shaping, amplitude_lsb) = match target_depth {
            TargetBitDepth::Int16 => (DitherAlgorithm::Tpdf, NoiseShapingCurve::ThirdOrder, 1.0),
            TargetBitDepth::Int24 => (DitherAlgorithm::Tpdf, NoiseShapingCurve::None, 1.0),
            TargetBitDepth::Float32 => (DitherAlgorithm::None, NoiseShapingCurve::None, 0.0),
        };
        Self {
            target_depth,
            dither,
            noise_shaping,
            amplitude_lsb,
            source_state: SourceDitherState::UnprocessedFloat,
            allow_forced_redither: false,
            silence_gate: SilenceGateConfig::default_for(target_depth),
            sample_rate_hz,
            channels,
        }
    }

    pub fn validate_core(&self) -> Result<(), BouncePlanError> {
        if self.sample_rate_hz < 8_000 || self.sample_rate_hz > 384_000 {
            return Err(BouncePlanError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        self.silence_gate.validate()?;

        if !self.amplitude_lsb.is_finite() || self.amplitude_lsb < 0.0 || self.amplitude_lsb > 2.0 {
            return Err(BouncePlanError::InvalidDitherAmplitude {
                amplitude_lsb: self.amplitude_lsb,
            });
        }

        if self.target_depth.is_float() {
            if self.dither.is_enabled() || self.noise_shaping.is_enabled() {
                return Err(BouncePlanError::DitherOnFloatTarget);
            }
            return Ok(());
        }

        if self.noise_shaping.is_enabled() && !self.dither.is_enabled() {
            return Err(BouncePlanError::ShapingWithoutDither);
        }

        if self.dither.is_enabled()
            && self.source_state.blocks_new_dither(self.target_depth)
            && !self.allow_forced_redither
        {
            return Err(BouncePlanError::DoubleDitherRisk {
                source_state: self.source_state,
                target_depth: self.target_depth,
            });
        }

        if self.noise_shaping.is_enabled() {
            let min_required_hz = self.noise_shaping.recommended_min_sample_rate_hz();
            if self.sample_rate_hz < min_required_hz {
                return Err(BouncePlanError::SampleRateTooLowForCurve {
                    curve: self.noise_shaping,
                    sample_rate_hz: self.sample_rate_hz,
                    min_required_hz,
                });
            }
        }

        Ok(())
    }

    pub fn validate_for_format(&self, format: ExportFormat) -> Result<(), BouncePlanError> {
        if !format.supports_bit_depth(self.target_depth) {
            return Err(BouncePlanError::UnsupportedFormatBitDepth {
                format,
                bit_depth: self.target_depth,
            });
        }
        if self.channels == 0 || self.channels > format.max_channels() {
            return Err(BouncePlanError::InvalidChannelCount {
                format,
                channels: self.channels,
            });
        }
        if format.is_lossy() && (self.dither.is_enabled() || self.noise_shaping.is_enabled()) {
            return Err(BouncePlanError::LossyFormatWithDither { format });
        }
        self.validate_core()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportMatrixTarget {
    pub output_key: String,
    pub format: ExportFormat,
    pub spec: BounceDitherSpec,
}

impl ExportMatrixTarget {
    pub fn matrix_key(&self) -> String {
        format!(
            "{}:{}:{}",
            self.output_key,
            self.format.extension(),
            self.spec.target_depth.code()
        )
    }

    fn validate_output_key(&self) -> Result<(), BouncePlanError> {
        let trimmed = self.output_key.trim();
        if trimmed.is_empty() {
            return Err(BouncePlanError::InvalidOutputName {
                reason: "名称不能为空",
            });
        }
        if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains(':') {
            return Err(BouncePlanError::InvalidOutputName {
                reason: "名称不能包含路径分隔符或冒号",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportPlanEntry {
    pub output_key: String,
    pub format: ExportFormat,
    pub target_depth: TargetBitDepth,
    pub dither: DitherAlgorithm,
    pub noise_shaping: NoiseShapingCurve,
    pub effective_lsb_step: f64,
    pub silence_threshold_linear: f64,
    pub redither_guard_active: bool,
    pub estimated_snr_gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BounceDitherPlan {
    pub entries: BTreeMap<String, ExportPlanEntry>,
    pub format_counts: BTreeMap<String, usize>,
    pub depth_coverage: BTreeSet<String>,
    pub shaping_curves_used: BTreeSet<String>,
    pub has_double_dither_override: bool,
}

impl BounceDitherPlan {
    pub fn build(targets: &[ExportMatrixTarget]) -> Result<Self, BouncePlanError> {
        if targets.is_empty() {
            return Err(BouncePlanError::EmptyFormatMatrix);
        }

        let mut entries = BTreeMap::new();
        let mut format_counts = BTreeMap::new();
        let mut depth_coverage = BTreeSet::new();
        let mut shaping_curves_used = BTreeSet::new();
        let mut has_double_dither_override = false;

        for target in targets {
            target.validate_output_key()?;
            target.spec.validate_for_format(target.format)?;
            let key = target.matrix_key();
            if entries.contains_key(&key) {
                return Err(BouncePlanError::DuplicateMatrixEntry { entry_key: key });
            }

            let redither_guard_active = target
                .spec
                .source_state
                .blocks_new_dither(target.spec.target_depth)
                && target.spec.allow_forced_redither;
            if redither_guard_active {
                has_double_dither_override = true;
            }

            let entry = ExportPlanEntry {
                output_key: target.output_key.clone(),
                format: target.format,
                target_depth: target.spec.target_depth,
                dither: target.spec.dither,
                noise_shaping: target.spec.noise_shaping,
                effective_lsb_step: target.spec.target_depth.lsb_amplitude()
                    * target.spec.amplitude_lsb,
                silence_threshold_linear: target.spec.silence_gate.threshold_linear(),
                redither_guard_active,
                estimated_snr_gain_db: target.spec.noise_shaping.estimated_snr_gain_db(),
            };

            *format_counts
                .entry(target.format.extension().to_string())
                .or_insert(0) += 1;
            depth_coverage.insert(target.spec.target_depth.code().to_string());
            if target.spec.noise_shaping.is_enabled() {
                shaping_curves_used.insert(target.spec.noise_shaping.label().to_string());
            }
            entries.insert(key, entry);
        }

        Ok(Self {
            entries,
            format_counts,
            depth_coverage,
            shaping_curves_used,
            has_double_dither_override,
        })
    }

    pub fn validate_matrix_completeness(
        &self,
        required_keys: &BTreeSet<String>,
    ) -> Result<(), BouncePlanError> {
        for key in required_keys {
            if !self.entries.contains_key(key) {
                return Err(BouncePlanError::MissingMatrixEntry {
                    entry_key: key.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn entry(&self, matrix_key: &str) -> Option<&ExportPlanEntry> {
        self.entries.get(matrix_key)
    }
}

#[derive(Debug, Clone)]
pub struct DeterministicNoiseSource {
    state: u64,
}

impl DeterministicNoiseSource {
    pub fn new(seed: u64) -> Self {
        let initial = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self { state: initial }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn next_unit_bipolar(&mut self) -> f64 {
        let top = (self.next_u64() >> 11) as f64;
        let norm = top / ((1_u64 << 53) as f64);
        norm - 0.5
    }

    pub fn sample_dither(&mut self, algorithm: DitherAlgorithm) -> f64 {
        match algorithm {
            DitherAlgorithm::None => 0.0,
            DitherAlgorithm::Rpdf => self.next_unit_bipolar(),
            DitherAlgorithm::Tpdf => self.next_unit_bipolar() + self.next_unit_bipolar(),
            DitherAlgorithm::Gaussian => {
                let sum =
                    self.next_unit_bipolar() + self.next_unit_bipolar() + self.next_unit_bipolar();
                sum.clamp(-1.5, 1.5)
            }
        }
    }
}

pub fn quantize_with_plan(
    samples: &[f64],
    spec: &BounceDitherSpec,
    seed: u64,
) -> Result<Vec<f64>, BouncePlanError> {
    spec.validate_core()?;

    let mut out = Vec::with_capacity(samples.len());
    let lsb = spec.target_depth.lsb_amplitude();
    let coeffs = spec.noise_shaping.coefficients();
    let mut error_history = vec![0.0_f64; coeffs.len()];
    let mut noise = DeterministicNoiseSource::new(seed);
    let silence_linear = spec.silence_gate.threshold_linear();
    let mut silence_count: u32 = 0;

    for (index, &sample) in samples.iter().enumerate() {
        if !sample.is_finite() {
            return Err(BouncePlanError::InvalidSampleInput { index });
        }

        if spec.target_depth.is_float() {
            out.push(sample);
            continue;
        }

        if spec.silence_gate.enabled && sample.abs() <= silence_linear {
            silence_count = silence_count.saturating_add(1);
            if silence_count >= spec.silence_gate.hold_samples || sample == 0.0 {
                for slot in &mut error_history {
                    *slot = 0.0;
                }
                out.push(0.0);
                continue;
            }
        } else {
            silence_count = 0;
        }

        let mut feedback = 0.0;
        for (coeff, &err) in coeffs.iter().zip(error_history.iter()) {
            feedback += coeff * err;
        }

        let dither_offset = noise.sample_dither(spec.dither) * spec.amplitude_lsb * lsb;
        let shaped = sample + feedback * lsb + dither_offset;
        let scaled = (shaped / lsb).round();
        let max_code = match spec.target_depth {
            TargetBitDepth::Int16 => 32_767.0,
            TargetBitDepth::Int24 => 8_388_607.0,
            TargetBitDepth::Float32 => 0.0,
        };
        let min_code = match spec.target_depth {
            TargetBitDepth::Int16 => -32_768.0,
            TargetBitDepth::Int24 => -8_388_608.0,
            TargetBitDepth::Float32 => 0.0,
        };
        let quantized = scaled.clamp(min_code, max_code) * lsb;
        let q_err = (shaped - quantized) / lsb;

        if !error_history.is_empty() {
            error_history.rotate_right(1);
            error_history[0] = q_err.clamp(-4.0, 4.0);
        }

        out.push(quantized);
    }

    Ok(out)
}

#[cfg(test)]
mod tests;
