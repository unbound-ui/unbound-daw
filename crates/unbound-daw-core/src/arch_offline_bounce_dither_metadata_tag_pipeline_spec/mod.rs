use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const BEXT_FIXED_BYTES: usize = 602;
const BEXT_DESC_LEN: usize = 256;
const BEXT_ORIGINATOR_LEN: usize = 32;
const BEXT_ORIGINATOR_REF_LEN: usize = 32;
const BEXT_DATE_LEN: usize = 10;
const BEXT_TIME_LEN: usize = 8;
const BEXT_UMID_LEN: usize = 64;
const BEXT_RESERVED_LEN: usize = 180;
const MAX_CODING_HISTORY_BYTES: usize = 8192;
const MAX_NOISE_SHAPING_ORDER: usize = 8;
const MAX_ID3_FRAME_BYTES: usize = 16 * 1024 * 1024;
const MAX_CUE_MARKERS: usize = 4096;
const RF64_THRESHOLD_BYTES: u64 = 0xFFFF_FFF0;
const FNV1A_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01B3;
const DEFAULT_DITHER_SEED: u64 = 0x51A9_7C3E_2D4B_8F11;

pub type BounceMetadataResult<T> = Result<T, BounceMetadataError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BounceMetadataError {
    InvalidSampleRate(u32),
    InvalidBitDepth(String),
    InvalidChannelCount(u16),
    InvalidDitherConfig(String),
    InvalidNoiseShapingOrder(usize),
    InvalidLoudnessTarget(String),
    InvalidTruePeakCeiling(i32),
    InvalidBwfChunkField(String, String),
    InvalidBwfTimeReference(String),
    InvalidOriginationDate(String),
    InvalidOriginationTime(String),
    InvalidUmidFormat(String),
    InvalidIsrcFormat(String, String),
    InvalidUpcEanFormat(String, String),
    InvalidId3Version(u8),
    InvalidId3FrameId(String),
    InvalidId3FrameSize(String, usize),
    InvalidId3Compatibility(String),
    InvalidCueMarker(u32, String),
    EmptyPipelineInput(String),
    BufferLengthMismatch(usize, usize),
    NonFiniteSample(usize, usize),
    OverflowByteLength(String),
    ChecksumMismatch(String, String),
    StageOrderViolation(String),
    ArtifactCapacityExceeded(String, usize, usize),
    EncodingFailure(String),
    VerificationFailed(String),
}

impl fmt::Display for BounceMetadataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => write!(f, "采样率非法：{sr} Hz 不在受支持范围内"),
            Self::InvalidBitDepth(d) => write!(f, "位深配置非法：{d}"),
            Self::InvalidChannelCount(c) => write!(f, "声道数非法：{c} 不受支持"),
            Self::InvalidDitherConfig(d) => write!(f, "抖动参数非法：{d}"),
            Self::InvalidNoiseShapingOrder(o) => write!(
                f,
                "噪声整形阶数非法：{o}，最大 {MAX_NOISE_SHAPING_ORDER} 阶"
            ),
            Self::InvalidLoudnessTarget(d) => write!(f, "响度目标非法：{d}"),
            Self::InvalidTruePeakCeiling(x) => write!(
                f,
                "真峰值上限非法：{}.{:02} dBTP 超出范围",
                x / 100,
                (x % 100).abs()
            ),
            Self::InvalidBwfChunkField(k, d) => write!(f, "BWF 字段 {k} 非法：{d}"),
            Self::InvalidBwfTimeReference(d) => write!(f, "BWF 时间参考值非法：{d}"),
            Self::InvalidOriginationDate(v) => write!(f, "BWF 创建日期非法：{v}，需要 YYYY-MM-DD"),
            Self::InvalidOriginationTime(v) => write!(f, "BWF 创建时间非法：{v}，需要 HH:MM:SS"),
            Self::InvalidUmidFormat(d) => write!(f, "UMID 标识非法：{d}"),
            Self::InvalidIsrcFormat(v, d) => write!(f, "ISRC 编码 {v} 非法：{d}"),
            Self::InvalidUpcEanFormat(v, d) => write!(f, "UPC/EAN 条码 {v} 非法：{d}"),
            Self::InvalidId3Version(m) => write!(f, "ID3 主版本非法：v2.{m}，仅支持 v2.3 与 v2.4"),
            Self::InvalidId3FrameId(id) => write!(f, "ID3 帧标识非法：{id}"),
            Self::InvalidId3FrameSize(id, sz) => write!(f, "ID3 帧 {id} 长度非法：{sz} 字节"),
            Self::InvalidId3Compatibility(d) => write!(f, "ID3 版本兼容失败：{d}"),
            Self::InvalidCueMarker(id, d) => write!(f, "Cue 标记 {id} 非法：{d}"),
            Self::EmptyPipelineInput(d) => write!(f, "流水线输入为空：{d}"),
            Self::BufferLengthMismatch(e, a) => write!(f, "音频缓冲长度不匹配：需要 {e}，实际 {a}"),
            Self::NonFiniteSample(ch, fr) => write!(f, "检测到非有限采样值：声道 {ch}，帧 {fr}"),
            Self::OverflowByteLength(d) => write!(f, "字节长度计算溢出：{d}"),
            Self::ChecksumMismatch(e, a) => write!(f, "完整性摘要不匹配：需要 {e}，实际 {a}"),
            Self::StageOrderViolation(d) => write!(f, "流水线阶段顺序违反规范：{d}"),
            Self::ArtifactCapacityExceeded(a, l, act) => {
                write!(f, "产物 {a} 超出容量上限：{l}，实际 {act}")
            }
            Self::EncodingFailure(d) => write!(f, "编码失败：{d}"),
            Self::VerificationFailed(d) => write!(f, "回读校验失败：{d}"),
        }
    }
}

impl Error for BounceMetadataError {}

pub fn supported_sample_rates() -> &'static [u32] {
    &[44_100, 48_000, 88_200, 96_000, 176_400, 192_000]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetBitDepth {
    Int16,
    Int24,
    Int32Pcm,
    Float32,
    Float64,
}

impl TargetBitDepth {
    pub fn bits(self) -> u16 {
        match self {
            Self::Int16 => 16,
            Self::Int24 => 24,
            Self::Int32Pcm | Self::Float32 => 32,
            Self::Float64 => 64,
        }
    }
    pub fn bytes_per_sample(self) -> usize {
        usize::from(self.bits() / 8)
    }
    pub fn is_float(self) -> bool {
        matches!(self, Self::Float32 | Self::Float64)
    }
    pub fn requires_dither_from(self, source: Self) -> bool {
        !self.is_float() && (source.is_float() || self.bits() < source.bits())
    }
    pub fn full_scale_integer(self) -> f64 {
        match self {
            Self::Int16 => 32_767.0,
            Self::Int24 => 8_388_607.0,
            Self::Int32Pcm => 2_147_483_647.0,
            Self::Float32 | Self::Float64 => 1.0,
        }
    }
    pub fn noise_floor_dbfs(self) -> f64 {
        match self {
            Self::Float32 => -144.0,
            Self::Float64 => -313.0,
            Self::Int16 | Self::Int24 | Self::Int32Pcm => {
                -(6.0206 * f64::from(self.bits()) + 1.7609)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OutputContainerFormat {
    WavBwf,
    Rf64Bwf,
    AiffC,
    Flac,
    Mp3Id3,
    Mp4Aac,
}

impl OutputContainerFormat {
    pub fn supports_bwf(self) -> bool {
        matches!(self, Self::WavBwf | Self::Rf64Bwf)
    }
    pub fn supports_id3v2(self) -> bool {
        matches!(
            self,
            Self::Mp3Id3 | Self::AiffC | Self::WavBwf | Self::Rf64Bwf
        )
    }
    pub fn prefers_id3v2(self) -> bool {
        matches!(self, Self::Mp3Id3 | Self::AiffC)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::WavBwf => "WAV/BWF",
            Self::Rf64Bwf => "RF64/BWF",
            Self::AiffC => "AIFF-C",
            Self::Flac => "FLAC",
            Self::Mp3Id3 => "MP3 (ID3v2)",
            Self::Mp4Aac => "MP4/AAC",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
    Atmos714,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioBounceSpec {
    pub sample_rate_hz: u32,
    pub source_bit_depth: TargetBitDepth,
    pub target_bit_depth: TargetBitDepth,
    pub channel_layout: ChannelLayout,
    pub container: OutputContainerFormat,
    pub frame_count: u64,
    pub deterministic_seed: u64,
    pub embed_id3_in_wav_id3_chunk: bool,
}

impl AudioBounceSpec {
    pub fn new(
        sample_rate_hz: u32,
        source_bit_depth: TargetBitDepth,
        target_bit_depth: TargetBitDepth,
        channel_layout: ChannelLayout,
        container: OutputContainerFormat,
        frame_count: u64,
    ) -> Self {
        Self {
            sample_rate_hz,
            source_bit_depth,
            target_bit_depth,
            channel_layout,
            container,
            frame_count,
            deterministic_seed: DEFAULT_DITHER_SEED,
            embed_id3_in_wav_id3_chunk: false,
        }
    }
    pub fn validate(&self) -> BounceMetadataResult<()> {
        if !supported_sample_rates().contains(&self.sample_rate_hz) {
            return Err(BounceMetadataError::InvalidSampleRate(self.sample_rate_hz));
        }
        let ch = self.channel_layout.channel_count();
        if ch == 0 || ch > 16 {
            return Err(BounceMetadataError::InvalidChannelCount(ch));
        }
        if self.frame_count == 0 {
            return Err(BounceMetadataError::EmptyPipelineInput(
                "并轨总帧数必须大于 0".to_string(),
            ));
        }
        if self.container == OutputContainerFormat::Mp3Id3
            && (self.sample_rate_hz > 48_000 || ch > 2)
        {
            return Err(BounceMetadataError::InvalidBitDepth(
                "MP3 仅支持最高 48 kHz 且不超过 2 声道".to_string(),
            ));
        }
        Ok(())
    }
    pub fn pcm_byte_size_estimate(&self) -> BounceMetadataResult<u64> {
        self.frame_count
            .checked_mul(u64::from(self.channel_layout.channel_count()))
            .and_then(|v| v.checked_mul(self.target_bit_depth.bytes_per_sample() as u64))
            .ok_or_else(|| {
                BounceMetadataError::OverflowByteLength("PCM 预估字节数溢出".to_string())
            })
    }
    pub fn needs_rf64_promotion(&self) -> BounceMetadataResult<bool> {
        Ok(self.container == OutputContainerFormat::WavBwf
            && self.pcm_byte_size_estimate()? >= RF64_THRESHOLD_BYTES)
    }
    pub fn effective_container(&self) -> BounceMetadataResult<OutputContainerFormat> {
        Ok(if self.needs_rf64_promotion()? {
            OutputContainerFormat::Rf64Bwf
        } else {
            self.container
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DitherAlgorithm {
    None,
    Rpdf,
    Tpdf,
    HighPassTpdf,
    GaussianApprox,
}

impl DitherAlgorithm {
    pub fn noise_penalty_db(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Rpdf => 1.76,
            Self::Tpdf | Self::HighPassTpdf => 4.77,
            Self::GaussianApprox => 3.52,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoiseShapingCurve {
    Flat,
    FirstOrder,
    SecondOrder,
    FWeighting,
    PowR1,
    PowR2,
    PowR3,
}

impl NoiseShapingCurve {
    pub fn coefficients(self) -> &'static [f64] {
        match self {
            Self::Flat => &[],
            Self::FirstOrder => &[1.0],
            Self::SecondOrder => &[2.0, -1.0],
            Self::FWeighting => &[1.623, -0.982, 0.109],
            Self::PowR1 => &[1.0, -0.25],
            Self::PowR2 => &[1.74, -1.08, 0.19],
            Self::PowR3 => &[2.033, -2.165, 1.959, -1.59, 0.6149],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DitherPolicy {
    pub algorithm: DitherAlgorithm,
    pub shaping: NoiseShapingCurve,
    pub auto_bypass_on_float: bool,
    pub auto_bypass_on_silence: bool,
    pub silence_threshold_dbfs: f64,
    pub dither_level_lsb: f64,
    pub headroom_guard_db: f64,
}

impl Default for DitherPolicy {
    fn default() -> Self {
        Self {
            algorithm: DitherAlgorithm::Tpdf,
            shaping: NoiseShapingCurve::FirstOrder,
            auto_bypass_on_float: true,
            auto_bypass_on_silence: true,
            silence_threshold_dbfs: -120.0,
            dither_level_lsb: 1.0,
            headroom_guard_db: 0.25,
        }
    }
}

impl DitherPolicy {
    pub fn validate(&self) -> BounceMetadataResult<()> {
        if !self.dither_level_lsb.is_finite() || !(0.0..=2.0).contains(&self.dither_level_lsb) {
            return Err(BounceMetadataError::InvalidDitherConfig(
                "抖动幅度须在 0.0..=2.0 LSB".to_string(),
            ));
        }
        if !self.silence_threshold_dbfs.is_finite()
            || !(-180.0..=-40.0).contains(&self.silence_threshold_dbfs)
        {
            return Err(BounceMetadataError::InvalidDitherConfig(
                "静音阈值须在 -180..=-40 dBFS".to_string(),
            ));
        }
        if !self.headroom_guard_db.is_finite() || !(0.0..=6.0).contains(&self.headroom_guard_db) {
            return Err(BounceMetadataError::InvalidDitherConfig(
                "余量保护须在 0.0..=6.0 dB".to_string(),
            ));
        }
        let order = self.shaping.coefficients().len();
        if order > MAX_NOISE_SHAPING_ORDER {
            return Err(BounceMetadataError::InvalidNoiseShapingOrder(order));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DitherAction {
    Applied,
    BypassedFloatTarget,
    BypassedBitDepthUpgrade,
    BypassedSilenceGate,
    BypassedExplicitNone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DitherDecision {
    pub action: DitherAction,
    pub effective_algorithm: DitherAlgorithm,
    pub effective_shaping: NoiseShapingCurve,
    pub effective_lsb: f64,
    pub estimated_noise_penalty_db: f64,
    pub target_noise_floor_dbfs: f64,
    pub reason: String,
}

fn bypassed_decision(action: DitherAction, spec: &AudioBounceSpec, reason: &str) -> DitherDecision {
    DitherDecision {
        action,
        effective_algorithm: DitherAlgorithm::None,
        effective_shaping: NoiseShapingCurve::Flat,
        effective_lsb: 0.0,
        estimated_noise_penalty_db: 0.0,
        target_noise_floor_dbfs: spec.target_bit_depth.noise_floor_dbfs(),
        reason: reason.to_string(),
    }
}

pub fn evaluate_dither_policy(
    spec: &AudioBounceSpec,
    policy: &DitherPolicy,
    block_peak_dbfs: f64,
) -> BounceMetadataResult<DitherDecision> {
    spec.validate()?;
    policy.validate()?;
    if policy.algorithm == DitherAlgorithm::None || policy.dither_level_lsb == 0.0 {
        return Ok(bypassed_decision(
            DitherAction::BypassedExplicitNone,
            spec,
            "策略显式关闭抖动",
        ));
    }
    if spec.target_bit_depth.is_float() && policy.auto_bypass_on_float {
        return Ok(bypassed_decision(
            DitherAction::BypassedFloatTarget,
            spec,
            "目标为浮点格式，自动旁通",
        ));
    }
    if !spec
        .target_bit_depth
        .requires_dither_from(spec.source_bit_depth)
    {
        return Ok(bypassed_decision(
            DitherAction::BypassedBitDepthUpgrade,
            spec,
            "目标位深不低于源整型位深",
        ));
    }
    if policy.auto_bypass_on_silence
        && block_peak_dbfs.is_finite()
        && block_peak_dbfs <= policy.silence_threshold_dbfs
    {
        return Ok(bypassed_decision(
            DitherAction::BypassedSilenceGate,
            spec,
            "峰值低于静音门限，旁通抖动",
        ));
    }
    Ok(DitherDecision {
        action: DitherAction::Applied,
        effective_algorithm: policy.algorithm,
        effective_shaping: policy.shaping,
        effective_lsb: policy.dither_level_lsb,
        estimated_noise_penalty_db: policy.algorithm.noise_penalty_db(),
        target_noise_floor_dbfs: spec.target_bit_depth.noise_floor_dbfs(),
        reason: "执行确定性抖动与误差反馈噪声整形".to_string(),
    })
}

#[derive(Debug, Clone)]
pub struct DeterministicRng {
    state: u64,
    prev_uniform: f64,
}

impl DeterministicRng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { DEFAULT_DITHER_SEED } else { seed },
            prev_uniform: 0.5,
        }
    }
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn next_unit_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / ((1_u64 << 53) as f64))
    }
    pub fn next_dither_lsb(&mut self, algorithm: DitherAlgorithm) -> f64 {
        match algorithm {
            DitherAlgorithm::None => 0.0,
            DitherAlgorithm::Rpdf => self.next_unit_f64() - 0.5,
            DitherAlgorithm::Tpdf => self.next_unit_f64() - self.next_unit_f64(),
            DitherAlgorithm::HighPassTpdf => {
                let curr = self.next_unit_f64();
                let diff = curr - self.prev_uniform;
                self.prev_uniform = curr;
                diff
            }
            DitherAlgorithm::GaussianApprox => {
                let s = self.next_unit_f64()
                    + self.next_unit_f64()
                    + self.next_unit_f64()
                    + self.next_unit_f64();
                (s - 2.0) * 0.5
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct NoiseShaperState {
    coefficients: &'static [f64],
    history: [f64; MAX_NOISE_SHAPING_ORDER],
    cursor: usize,
}

impl NoiseShaperState {
    pub fn from_curve(curve: NoiseShapingCurve) -> Self {
        Self {
            coefficients: curve.coefficients(),
            history: [0.0; MAX_NOISE_SHAPING_ORDER],
            cursor: 0,
        }
    }
    pub fn feedback(&self) -> f64 {
        if self.coefficients.is_empty() {
            return 0.0;
        }
        let mut acc = 0.0;
        for (tap, &coeff) in self.coefficients.iter().enumerate() {
            let idx = (self.cursor + MAX_NOISE_SHAPING_ORDER - 1 - tap) % MAX_NOISE_SHAPING_ORDER;
            acc += coeff * self.history[idx];
        }
        acc.clamp(-4.0, 4.0)
    }
    pub fn push_error(&mut self, error_lsb: f64) {
        if !self.coefficients.is_empty() {
            self.history[self.cursor] = if error_lsb.is_finite() {
                error_lsb.clamp(-2.0, 2.0)
            } else {
                0.0
            };
            self.cursor = (self.cursor + 1) % MAX_NOISE_SHAPING_ORDER;
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizationStats {
    pub total_samples: usize,
    pub dithered_samples: usize,
    pub silent_bypassed_samples: usize,
    pub clipped_samples: usize,
    pub max_error_lsb: f64,
    pub rms_error_lsb: f64,
    pub peak_before_dbfs: f64,
    pub peak_after_dbfs: f64,
    pub dc_bias_estimate: f64,
}

pub fn amplitude_to_dbfs(amplitude: f64) -> f64 {
    let abs = amplitude.abs();
    if !abs.is_finite() || abs <= 1e-12 {
        -240.0
    } else {
        20.0 * abs.log10()
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn apply_dither_and_quantize_block(
    spec: &AudioBounceSpec,
    policy: &DitherPolicy,
    channels_in: &[Vec<f64>],
) -> BounceMetadataResult<(Vec<Vec<f64>>, DitherDecision, QuantizationStats)> {
    spec.validate()?;
    policy.validate()?;
    let ch_count = usize::from(spec.channel_layout.channel_count());
    if channels_in.len() != ch_count {
        return Err(BounceMetadataError::BufferLengthMismatch(
            ch_count,
            channels_in.len(),
        ));
    }
    let frames = channels_in.first().map_or(0, Vec::len);
    if frames == 0 {
        return Err(BounceMetadataError::EmptyPipelineInput(
            "待抖动音频块为空".to_string(),
        ));
    }
    let mut peak_before = 0.0_f64;
    for (ci, ch) in channels_in.iter().enumerate() {
        if ch.len() != frames {
            return Err(BounceMetadataError::BufferLengthMismatch(frames, ch.len()));
        }
        for (fi, &s) in ch.iter().enumerate() {
            if !s.is_finite() {
                return Err(BounceMetadataError::NonFiniteSample(ci, fi));
            }
            peak_before = peak_before.max(s.abs());
        }
    }
    let peak_before_dbfs = amplitude_to_dbfs(peak_before);
    let decision = evaluate_dither_policy(spec, policy, peak_before_dbfs)?;
    let fs = spec.target_bit_depth.full_scale_integer();
    let inv_fs = 1.0 / fs;
    let is_float = spec.target_bit_depth.is_float();
    let sil_amp = db_to_linear(policy.silence_threshold_dbfs);
    let mut out_channels = Vec::with_capacity(ch_count);
    let (mut total, mut dithered, mut silent_bp, mut clipped) = (0usize, 0usize, 0usize, 0usize);
    let (mut max_err, mut sum_sq, mut peak_after, mut sum_out) =
        (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);

    for (ci, ch) in channels_in.iter().enumerate() {
        let mut rng = DeterministicRng::new(
            spec.deterministic_seed
                .wrapping_add((ci as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93)),
        );
        let mut shaper = NoiseShaperState::from_curve(decision.effective_shaping);
        let mut out_ch = Vec::with_capacity(frames);
        for &s in ch {
            total += 1;
            if is_float {
                let y = if spec.target_bit_depth == TargetBitDepth::Float32 {
                    f64::from(s as f32)
                } else {
                    s
                };
                peak_after = peak_after.max(y.abs());
                sum_out += y;
                out_ch.push(y);
                continue;
            }
            if decision.action == DitherAction::Applied
                && policy.auto_bypass_on_silence
                && s.abs() <= sil_amp
            {
                silent_bp += 1;
                shaper.push_error(0.0);
                out_ch.push(0.0);
                continue;
            }
            let scaled = s * fs;
            let fb = if decision.action == DitherAction::Applied {
                shaper.feedback()
            } else {
                0.0
            };
            let dith = if decision.action == DitherAction::Applied {
                dithered += 1;
                rng.next_dither_lsb(decision.effective_algorithm) * decision.effective_lsb
            } else {
                0.0
            };
            let mut q = (scaled + fb + dith).round();
            if q > fs {
                q = fs;
                clipped += 1;
            } else if q < -fs {
                q = -fs;
                clipped += 1;
            }
            let err = scaled + fb - q;
            shaper.push_error(err);
            max_err = max_err.max(err.abs());
            sum_sq += err * err;
            let norm = q * inv_fs;
            peak_after = peak_after.max(norm.abs());
            sum_out += norm;
            out_ch.push(norm);
        }
        out_channels.push(out_ch);
    }
    Ok((
        out_channels,
        decision,
        QuantizationStats {
            total_samples: total,
            dithered_samples: dithered,
            silent_bypassed_samples: silent_bp,
            clipped_samples: clipped,
            max_error_lsb: max_err,
            rms_error_lsb: (sum_sq / total as f64).sqrt(),
            peak_before_dbfs,
            peak_after_dbfs: amplitude_to_dbfs(peak_after),
            dc_bias_estimate: sum_out / total as f64,
        },
    ))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoudnessComplianceProfile {
    StreamingMinus14,
    AppleMinus16,
    BroadcastEbuR128,
    BroadcastAtscA85,
    MasteringUnnormalized,
    Custom {
        integrated_lufs: f64,
        true_peak_dbtp: f64,
        lra_lu: f64,
    },
}

impl LoudnessComplianceProfile {
    pub fn targets(self) -> Option<(f64, f64, f64)> {
        match self {
            Self::StreamingMinus14 => Some((-14.0, -1.0, 11.0)),
            Self::AppleMinus16 => Some((-16.0, -1.0, 12.0)),
            Self::BroadcastEbuR128 => Some((-23.0, -1.0, 18.0)),
            Self::BroadcastAtscA85 => Some((-24.0, -2.0, 18.0)),
            Self::MasteringUnnormalized => None,
            Self::Custom {
                integrated_lufs,
                true_peak_dbtp,
                lra_lu,
            } => Some((integrated_lufs, true_peak_dbtp, lra_lu)),
        }
    }
    pub fn validate(self) -> BounceMetadataResult<()> {
        if let Some((lufs, dbtp, lra)) = self.targets() {
            if !lufs.is_finite() || !(-40.0..=-5.0).contains(&lufs) {
                return Err(BounceMetadataError::InvalidLoudnessTarget(
                    "积分响度目标须在 -40..=-5 LUFS".to_string(),
                ));
            }
            if !dbtp.is_finite() || !(-12.0..=0.0).contains(&dbtp) {
                return Err(BounceMetadataError::InvalidTruePeakCeiling(
                    (dbtp * 100.0).round() as i32,
                ));
            }
            if !lra.is_finite() || !(1.0..=40.0).contains(&lra) {
                return Err(BounceMetadataError::InvalidLoudnessTarget(
                    "响度范围须在 1..=40 LU".to_string(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessGuardReport {
    pub profile: LoudnessComplianceProfile,
    pub measured_lufs: f64,
    pub measured_true_peak_dbtp: f64,
    pub measured_lra_lu: f64,
    pub recommended_gain_db: f64,
    pub ceiling_clamp_needed: bool,
    pub dither_headroom_ok: bool,
    pub passed: bool,
    pub notes: Vec<String>,
}

pub fn evaluate_loudness_guard(
    profile: LoudnessComplianceProfile,
    policy: &DitherPolicy,
    measured_lufs: f64,
    measured_true_peak_dbtp: f64,
    measured_lra_lu: f64,
) -> BounceMetadataResult<LoudnessGuardReport> {
    profile.validate()?;
    policy.validate()?;
    if !measured_lufs.is_finite()
        || !measured_true_peak_dbtp.is_finite()
        || !measured_lra_lu.is_finite()
    {
        return Err(BounceMetadataError::InvalidLoudnessTarget(
            "测得响度或真峰值必须为有限值".to_string(),
        ));
    }
    let mut notes = Vec::new();
    let dither_headroom_ok = measured_true_peak_dbtp <= -policy.headroom_guard_db;
    if !dither_headroom_ok {
        notes.push("真峰值余量不足，抖动后可能削波".to_string());
    }
    let Some((target_lufs, ceiling_dbtp, target_lra)) = profile.targets() else {
        return Ok(LoudnessGuardReport {
            profile,
            measured_lufs,
            measured_true_peak_dbtp,
            measured_lra_lu,
            recommended_gain_db: 0.0,
            ceiling_clamp_needed: false,
            dither_headroom_ok,
            passed: dither_headroom_ok,
            notes,
        });
    };
    let gain_db = target_lufs - measured_lufs;
    let ceiling_clamp_needed =
        measured_true_peak_dbtp + gain_db > ceiling_dbtp - policy.headroom_guard_db;
    if ceiling_clamp_needed {
        notes.push("补偿后真峰值将突破上限".to_string());
    }
    if measured_lra_lu > target_lra {
        notes.push("响度动态范围高于推荐上限".to_string());
    }
    Ok(LoudnessGuardReport {
        profile,
        measured_lufs,
        measured_true_peak_dbtp,
        measured_lra_lu,
        recommended_gain_db: gain_db,
        ceiling_clamp_needed,
        dither_headroom_ok,
        passed: !ceiling_clamp_needed && dither_headroom_ok,
        notes,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IsrcCode {
    pub country: [u8; 2],
    pub registrant: [u8; 3],
    pub year: u8,
    pub designation: u32,
}

impl IsrcCode {
    pub fn parse(raw: &str) -> BounceMetadataResult<Self> {
        let cleaned: String = raw
            .trim()
            .chars()
            .filter(|&c| c != '-')
            .map(|c| c.to_ascii_uppercase())
            .collect();
        if cleaned.len() != 12 {
            return Err(BounceMetadataError::InvalidIsrcFormat(
                raw.to_string(),
                "去连字符后须为 12 位".to_string(),
            ));
        }
        let b = cleaned.as_bytes();
        if !b[0].is_ascii_uppercase() || !b[1].is_ascii_uppercase() {
            return Err(BounceMetadataError::InvalidIsrcFormat(
                raw.to_string(),
                "前 2 位须为大写字母".to_string(),
            ));
        }
        if !b[2..5]
            .iter()
            .all(|&c| c.is_ascii_uppercase() || c.is_ascii_digit())
        {
            return Err(BounceMetadataError::InvalidIsrcFormat(
                raw.to_string(),
                "注册者码须为字母或数字".to_string(),
            ));
        }
        let year = cleaned[5..7].parse::<u8>().map_err(|_| {
            BounceMetadataError::InvalidIsrcFormat(raw.to_string(), "年份非法".to_string())
        })?;
        let designation = cleaned[7..12].parse::<u32>().map_err(|_| {
            BounceMetadataError::InvalidIsrcFormat(raw.to_string(), "指派码非法".to_string())
        })?;
        Ok(Self {
            country: [b[0], b[1]],
            registrant: [b[2], b[3], b[4]],
            year,
            designation,
        })
    }
    pub fn format_compact(&self) -> String {
        format!(
            "{}{}{}{}{}{:02}{:05}",
            self.country[0] as char,
            self.country[1] as char,
            self.registrant[0] as char,
            self.registrant[1] as char,
            self.registrant[2] as char,
            self.year,
            self.designation
        )
    }
    pub fn format_hyphenated(&self) -> String {
        format!(
            "{}{}-{}{}{}-{:02}-{:05}",
            self.country[0] as char,
            self.country[1] as char,
            self.registrant[0] as char,
            self.registrant[1] as char,
            self.registrant[2] as char,
            self.year,
            self.designation
        )
    }
}

pub fn compute_gs1_check_digit(digits: &[u8]) -> BounceMetadataResult<u8> {
    if digits.is_empty() {
        return Err(BounceMetadataError::InvalidUpcEanFormat(
            String::new(),
            "条码为空".to_string(),
        ));
    }
    let mut sum = 0u32;
    for (idx, &b) in digits.iter().rev().enumerate() {
        if !b.is_ascii_digit() {
            return Err(BounceMetadataError::InvalidUpcEanFormat(
                String::from_utf8_lossy(digits).to_string(),
                "含非数字字符".to_string(),
            ));
        }
        sum += u32::from(b - b'0') * if idx % 2 == 0 { 3 } else { 1 };
    }
    Ok(((10 - (sum % 10)) % 10) as u8)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpcEanCode(String);

impl UpcEanCode {
    pub fn parse(raw: &str) -> BounceMetadataResult<Self> {
        let digits: String = raw
            .trim()
            .chars()
            .filter(|&c| c != '-' && c != ' ')
            .collect();
        if digits.len() != 12 && digits.len() != 13 {
            return Err(BounceMetadataError::InvalidUpcEanFormat(
                raw.to_string(),
                "仅支持 12 或 13 位".to_string(),
            ));
        }
        let bytes = digits.as_bytes();
        let check = compute_gs1_check_digit(&bytes[..bytes.len() - 1])?;
        if bytes[bytes.len() - 1] != b'0' + check {
            return Err(BounceMetadataError::InvalidUpcEanFormat(
                raw.to_string(),
                format!("校验位错误，预期 {check}"),
            ));
        }
        Ok(Self(digits))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
    pub fn is_ean13(&self) -> bool {
        self.0.len() == 13
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogIdentifier {
    pub isrc: Option<IsrcCode>,
    pub upc_ean: Option<UpcEanCode>,
    pub catalog_number: Option<String>,
}

fn push_ascii_padded(out: &mut Vec<u8>, value: &str, max_len: usize) {
    let bytes = value.as_bytes();
    let copy_len = bytes.len().min(max_len);
    out.extend_from_slice(&bytes[..copy_len]);
    if copy_len < max_len {
        out.resize(out.len() + (max_len - copy_len), 0);
    }
}

fn read_ascii_trimmed(slice: &[u8]) -> String {
    let end = match slice.iter().position(|&b| b == 0) {
        Some(i) => i,
        None => slice.len(),
    };
    String::from_utf8_lossy(&slice[..end])
        .trim_end()
        .to_string()
}

fn validate_ascii_field(field: &str, value: &str, max_len: usize) -> BounceMetadataResult<()> {
    if !value.is_ascii() {
        return Err(BounceMetadataError::InvalidBwfChunkField(
            field.to_string(),
            "须为 ASCII".to_string(),
        ));
    }
    if value.len() > max_len {
        return Err(BounceMetadataError::InvalidBwfChunkField(
            field.to_string(),
            format!("超过 {max_len} 字节"),
        ));
    }
    Ok(())
}

pub fn validate_bwf_date(value: &str) -> BounceMetadataResult<()> {
    let b = value.as_bytes();
    if b.len() != BEXT_DATE_LEN || b[4] != b'-' || b[7] != b'-' {
        return Err(BounceMetadataError::InvalidOriginationDate(
            value.to_string(),
        ));
    }
    let y = value[0..4]
        .parse::<u32>()
        .map_err(|_| BounceMetadataError::InvalidOriginationDate(value.to_string()))?;
    let m = value[5..7]
        .parse::<u32>()
        .map_err(|_| BounceMetadataError::InvalidOriginationDate(value.to_string()))?;
    let d = value[8..10]
        .parse::<u32>()
        .map_err(|_| BounceMetadataError::InvalidOriginationDate(value.to_string()))?;
    let leap = (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0);
    let max_d = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    if !(1900..=2999).contains(&y) || d < 1 || d > max_d {
        return Err(BounceMetadataError::InvalidOriginationDate(
            value.to_string(),
        ));
    }
    Ok(())
}

pub fn validate_bwf_time(value: &str) -> BounceMetadataResult<()> {
    let b = value.as_bytes();
    if b.len() != BEXT_TIME_LEN || b[2] != b':' || b[5] != b':' {
        return Err(BounceMetadataError::InvalidOriginationTime(
            value.to_string(),
        ));
    }
    let hh = value[0..2]
        .parse::<u32>()
        .map_err(|_| BounceMetadataError::InvalidOriginationTime(value.to_string()))?;
    let mm = value[3..5]
        .parse::<u32>()
        .map_err(|_| BounceMetadataError::InvalidOriginationTime(value.to_string()))?;
    let ss = value[6..8]
        .parse::<u32>()
        .map_err(|_| BounceMetadataError::InvalidOriginationTime(value.to_string()))?;
    if hh > 23 || mm > 59 || ss > 59 {
        return Err(BounceMetadataError::InvalidOriginationTime(
            value.to_string(),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BwfVersion {
    V0,
    V1,
    V2,
}

impl BwfVersion {
    pub fn to_u16(self) -> u16 {
        match self {
            Self::V0 => 0,
            Self::V1 => 1,
            Self::V2 => 2,
        }
    }
    pub fn from_u16(raw: u16) -> BounceMetadataResult<Self> {
        match raw {
            0 => Ok(Self::V0),
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),
            o => Err(BounceMetadataError::InvalidBwfChunkField(
                "version".to_string(),
                format!("未知版本 {o}"),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BwfTimeReference {
    pub low: u32,
    pub high: u32,
}

impl BwfTimeReference {
    pub fn from_u64(frames: u64) -> Self {
        Self {
            low: (frames & 0xFFFF_FFFF) as u32,
            high: (frames >> 32) as u32,
        }
    }
    pub fn to_u64(self) -> u64 {
        (u64::from(self.high) << 32) | u64::from(self.low)
    }
    pub fn to_timecode(self, sr: u32, fps: u32) -> BounceMetadataResult<String> {
        if sr == 0 || fps == 0 {
            return Err(BounceMetadataError::InvalidBwfTimeReference(
                "采样率与帧率须大于 0".to_string(),
            ));
        }
        let total = self.to_u64();
        let secs = total / u64::from(sr);
        let sub = ((total % u64::from(sr)) * u64::from(fps)) / u64::from(sr);
        Ok(format!(
            "{:02}:{:02}:{:02}:{:02}",
            (secs / 3600) % 24,
            (secs % 3600) / 60,
            secs % 60,
            sub
        ))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BwfLoudnessMetadata {
    pub loudness_value_x100: i16,
    pub loudness_range_x100: i16,
    pub max_true_peak_x100: i16,
    pub max_momentary_x100: i16,
    pub max_short_term_x100: i16,
}

impl BwfLoudnessMetadata {
    pub fn from_measurements(lufs: f64, lra: f64, tp: f64, mom: f64, st: f64) -> Self {
        let s = |v: f64| (v * 100.0).round().clamp(-32_768.0, 32_767.0) as i16;
        Self {
            loudness_value_x100: s(lufs),
            loudness_range_x100: s(lra),
            max_true_peak_x100: s(tp),
            max_momentary_x100: s(mom),
            max_short_term_x100: s(st),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwfBextChunk {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: String,
    pub origination_time: String,
    pub time_reference: BwfTimeReference,
    pub version: BwfVersion,
    pub umid: Vec<u8>,
    pub loudness: BwfLoudnessMetadata,
    pub coding_history: String,
}

impl BwfBextChunk {
    pub fn validate(&self) -> BounceMetadataResult<()> {
        validate_ascii_field("description", &self.description, BEXT_DESC_LEN)?;
        validate_ascii_field("originator", &self.originator, BEXT_ORIGINATOR_LEN)?;
        validate_ascii_field(
            "originator_reference",
            &self.originator_reference,
            BEXT_ORIGINATOR_REF_LEN,
        )?;
        validate_bwf_date(&self.origination_date)?;
        validate_bwf_time(&self.origination_time)?;
        if self.umid.len() > BEXT_UMID_LEN {
            return Err(BounceMetadataError::InvalidUmidFormat(format!(
                "UMID 超过 {BEXT_UMID_LEN} 字节"
            )));
        }
        if !self.coding_history.is_ascii() {
            return Err(BounceMetadataError::InvalidBwfChunkField(
                "coding_history".to_string(),
                "须为 ASCII".to_string(),
            ));
        }
        if self.coding_history.len() > MAX_CODING_HISTORY_BYTES {
            return Err(BounceMetadataError::ArtifactCapacityExceeded(
                "bext.coding_history".to_string(),
                MAX_CODING_HISTORY_BYTES,
                self.coding_history.len(),
            ));
        }
        Ok(())
    }
    pub fn encode_payload(&self) -> BounceMetadataResult<Vec<u8>> {
        self.validate()?;
        let mut out = Vec::with_capacity(BEXT_FIXED_BYTES + self.coding_history.len() + 1);
        push_ascii_padded(&mut out, &self.description, BEXT_DESC_LEN);
        push_ascii_padded(&mut out, &self.originator, BEXT_ORIGINATOR_LEN);
        push_ascii_padded(
            &mut out,
            &self.originator_reference,
            BEXT_ORIGINATOR_REF_LEN,
        );
        push_ascii_padded(&mut out, &self.origination_date, BEXT_DATE_LEN);
        push_ascii_padded(&mut out, &self.origination_time, BEXT_TIME_LEN);
        out.extend_from_slice(&self.time_reference.low.to_le_bytes());
        out.extend_from_slice(&self.time_reference.high.to_le_bytes());
        out.extend_from_slice(&self.version.to_u16().to_le_bytes());
        let ul = self.umid.len().min(BEXT_UMID_LEN);
        out.extend_from_slice(&self.umid[..ul]);
        if ul < BEXT_UMID_LEN {
            out.resize(out.len() + (BEXT_UMID_LEN - ul), 0);
        }
        for v in [
            self.loudness.loudness_value_x100,
            self.loudness.loudness_range_x100,
            self.loudness.max_true_peak_x100,
            self.loudness.max_momentary_x100,
            self.loudness.max_short_term_x100,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.resize(out.len() + BEXT_RESERVED_LEN, 0);
        out.extend_from_slice(self.coding_history.as_bytes());
        if out.len() % 2 == 1 {
            out.push(0);
        }
        Ok(out)
    }
    pub fn build_riff_chunk(&self) -> BounceMetadataResult<Vec<u8>> {
        let payload = self.encode_payload()?;
        let sz = u32::try_from(payload.len())
            .map_err(|_| BounceMetadataError::OverflowByteLength("bext 超出 u32".to_string()))?;
        let mut chunk = Vec::with_capacity(8 + payload.len());
        chunk.extend_from_slice(b"bext");
        chunk.extend_from_slice(&sz.to_le_bytes());
        chunk.extend_from_slice(&payload);
        Ok(chunk)
    }
    pub fn decode_payload(bytes: &[u8]) -> BounceMetadataResult<Self> {
        if bytes.len() < BEXT_FIXED_BYTES {
            return Err(BounceMetadataError::InvalidBwfChunkField(
                "payload".to_string(),
                format!("不足 {BEXT_FIXED_BYTES} 字节"),
            ));
        }
        let ri16 = |o: usize| i16::from_le_bytes([bytes[o], bytes[o + 1]]);
        let ru16 = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]);
        let ru32 =
            |o: usize| u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
        let c = Self {
            description: read_ascii_trimmed(&bytes[0..256]),
            originator: read_ascii_trimmed(&bytes[256..288]),
            originator_reference: read_ascii_trimmed(&bytes[288..320]),
            origination_date: read_ascii_trimmed(&bytes[320..330]),
            origination_time: read_ascii_trimmed(&bytes[330..338]),
            time_reference: BwfTimeReference {
                low: ru32(338),
                high: ru32(342),
            },
            version: BwfVersion::from_u16(ru16(346))?,
            umid: bytes[348..412].to_vec(),
            loudness: BwfLoudnessMetadata {
                loudness_value_x100: ri16(412),
                loudness_range_x100: ri16(414),
                max_true_peak_x100: ri16(416),
                max_momentary_x100: ri16(418),
                max_short_term_x100: ri16(420),
            },
            coding_history: read_ascii_trimmed(&bytes[602..]),
        };
        c.validate()?;
        Ok(c)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueMarker {
    pub id: u32,
    pub position_frames: u64,
    pub label: String,
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RiffInfoField {
    Title,
    Artist,
    Album,
    Date,
    Genre,
    Comment,
    Software,
    Copyright,
    Engineer,
    Keywords,
}

impl RiffInfoField {
    pub fn fourcc(self) -> &'static [u8; 4] {
        match self {
            Self::Title => b"INAM",
            Self::Artist => b"IART",
            Self::Album => b"IPRD",
            Self::Date => b"ICRD",
            Self::Genre => b"IGNR",
            Self::Comment => b"ICMT",
            Self::Software => b"ISFT",
            Self::Copyright => b"ICOP",
            Self::Engineer => b"IENG",
            Self::Keywords => b"IKEY",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IxmlMetadata {
    pub project: String,
    pub scene: String,
    pub take: String,
    pub tape: String,
    pub speed_numerator: u32,
    pub speed_denominator: u32,
    pub track_count: u16,
    pub note: String,
}

fn xml_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn encode_cue_chunk(markers: &[CueMarker], max_frames: u64) -> BounceMetadataResult<Vec<u8>> {
    if markers.is_empty() {
        return Ok(Vec::new());
    }
    if markers.len() > MAX_CUE_MARKERS {
        return Err(BounceMetadataError::ArtifactCapacityExceeded(
            "cue".to_string(),
            MAX_CUE_MARKERS,
            markers.len(),
        ));
    }
    let mut seen = BTreeSet::new();
    for m in markers {
        if !seen.insert(m.id) {
            return Err(BounceMetadataError::InvalidCueMarker(
                m.id,
                "重复编号".to_string(),
            ));
        }
        if m.position_frames > max_frames {
            return Err(BounceMetadataError::InvalidCueMarker(
                m.id,
                "超出总帧数".to_string(),
            ));
        }
    }
    let payload_len = 4 + markers.len() * 24;
    let mut chunk = Vec::with_capacity(8 + payload_len);
    chunk.extend_from_slice(b"cue ");
    chunk.extend_from_slice(&(payload_len as u32).to_le_bytes());
    chunk.extend_from_slice(&(markers.len() as u32).to_le_bytes());
    for m in markers {
        let pos = m.position_frames.min(u64::from(u32::MAX)) as u32;
        chunk.extend_from_slice(&m.id.to_le_bytes());
        chunk.extend_from_slice(&pos.to_le_bytes());
        chunk.extend_from_slice(b"data");
        chunk.extend_from_slice(&[0u8; 8]);
        chunk.extend_from_slice(&pos.to_le_bytes());
    }
    Ok(chunk)
}

pub fn encode_list_info_chunk(fields: &BTreeMap<RiffInfoField, String>) -> Vec<u8> {
    if fields.is_empty() {
        return Vec::new();
    }
    let mut body = b"INFO".to_vec();
    for (field, val) in fields {
        let mut data = val.as_bytes().to_vec();
        data.push(0);
        body.extend_from_slice(field.fourcc());
        body.extend_from_slice(&(data.len() as u32).to_le_bytes());
        body.extend_from_slice(&data);
        if data.len() % 2 == 1 {
            body.push(0);
        }
    }
    let mut chunk = Vec::with_capacity(8 + body.len());
    chunk.extend_from_slice(b"LIST");
    chunk.extend_from_slice(&(body.len() as u32).to_le_bytes());
    chunk.extend_from_slice(&body);
    chunk
}

pub fn encode_ixml_chunk(meta: &IxmlMetadata) -> Vec<u8> {
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><BWFXML><IXML_VERSION>1.5</IXML_VERSION><PROJECT>{}</PROJECT><SCENE>{}</SCENE><TAKE>{}</TAKE><TAPE>{}</TAPE><SPEED><MASTER_SPEED>{}/{}</MASTER_SPEED></SPEED><TRACK_LIST><TRACK_COUNT>{}</TRACK_COUNT></TRACK_LIST><NOTE>{}</NOTE></BWFXML>",
        xml_escape(&meta.project),
        xml_escape(&meta.scene),
        xml_escape(&meta.take),
        xml_escape(&meta.tape),
        meta.speed_numerator.max(1),
        meta.speed_denominator.max(1),
        meta.track_count,
        xml_escape(&meta.note)
    );
    let mut payload = xml.into_bytes();
    let logical_len = payload.len() as u32;
    if payload.len() % 2 == 1 {
        payload.push(0);
    }
    let mut chunk = Vec::with_capacity(8 + payload.len());
    chunk.extend_from_slice(b"iXML");
    chunk.extend_from_slice(&logical_len.to_le_bytes());
    chunk.extend_from_slice(&payload);
    chunk
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Id3Version {
    V2_3,
    V2_4,
}

impl Id3Version {
    pub fn major(self) -> u8 {
        match self {
            Self::V2_3 => 3,
            Self::V2_4 => 4,
        }
    }
    pub fn from_major(m: u8) -> BounceMetadataResult<Self> {
        match m {
            3 => Ok(Self::V2_3),
            4 => Ok(Self::V2_4),
            o => Err(BounceMetadataError::InvalidId3Version(o)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Id3TextEncoding {
    Iso8859_1,
    Utf16Bom,
    Utf8,
}

impl Id3TextEncoding {
    pub fn byte(self) -> u8 {
        match self {
            Self::Iso8859_1 => 0,
            Self::Utf16Bom => 1,
            Self::Utf8 => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id3Frame {
    pub id: [u8; 4],
    pub flags: u16,
    pub payload: Vec<u8>,
}

impl Id3Frame {
    pub fn new_text(id: &str, enc: Id3TextEncoding, text: &str) -> BounceMetadataResult<Self> {
        let fid = parse_id3_frame_id(id)?;
        let mut payload = Vec::with_capacity(1 + text.len() * 2 + 2);
        payload.push(enc.byte());
        if enc == Id3TextEncoding::Utf16Bom {
            payload.extend_from_slice(&[0xFF, 0xFE]);
            for u in text.encode_utf16() {
                payload.extend_from_slice(&u.to_le_bytes());
            }
        } else {
            payload.extend_from_slice(text.as_bytes());
        }
        Ok(Self {
            id: fid,
            flags: 0,
            payload,
        })
    }
    pub fn id_str(&self) -> String {
        String::from_utf8_lossy(&self.id).to_string()
    }
}

pub fn parse_id3_frame_id(raw: &str) -> BounceMetadataResult<[u8; 4]> {
    let b = raw.as_bytes();
    if b.len() != 4
        || !b
            .iter()
            .all(|&c| c.is_ascii_uppercase() || c.is_ascii_digit())
    {
        return Err(BounceMetadataError::InvalidId3FrameId(raw.to_string()));
    }
    Ok([b[0], b[1], b[2], b[3]])
}

pub fn encode_syncsafe_u32(value: u32) -> BounceMetadataResult<[u8; 4]> {
    if value > 0x0FFF_FFFF {
        return Err(BounceMetadataError::OverflowByteLength(
            "同步安全整数超出 28 位上限".to_string(),
        ));
    }
    Ok([
        ((value >> 21) & 0x7F) as u8,
        ((value >> 14) & 0x7F) as u8,
        ((value >> 7) & 0x7F) as u8,
        (value & 0x7F) as u8,
    ])
}

pub fn decode_syncsafe_u32(b: [u8; 4]) -> BounceMetadataResult<u32> {
    if b.iter().any(|&x| x & 0x80 != 0) {
        return Err(BounceMetadataError::EncodingFailure(
            "同步安全整数存在非法高位".to_string(),
        ));
    }
    Ok(
        (u32::from(b[0]) << 21)
            | (u32::from(b[1]) << 14)
            | (u32::from(b[2]) << 7)
            | u32::from(b[3]),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id3TagDocument {
    pub version: Id3Version,
    pub unsynchronisation: bool,
    pub footer: bool,
    pub frames: BTreeMap<String, Vec<Id3Frame>>,
}

impl Id3TagDocument {
    pub fn new(version: Id3Version) -> Self {
        Self {
            version,
            unsynchronisation: false,
            footer: false,
            frames: BTreeMap::new(),
        }
    }
    pub fn add_text_frame(
        &mut self,
        id: &str,
        enc: Id3TextEncoding,
        text: &str,
    ) -> BounceMetadataResult<()> {
        if self.version == Id3Version::V2_3 && enc == Id3TextEncoding::Utf8 {
            return Err(BounceMetadataError::InvalidId3Compatibility(
                "ID3v2.3 不支持 UTF-8".to_string(),
            ));
        }
        if self.version == Id3Version::V2_3 && id == "TDRC" {
            return Err(BounceMetadataError::InvalidId3Compatibility(
                "ID3v2.3 应使用 TYER".to_string(),
            ));
        }
        if self.version == Id3Version::V2_4 && id == "TYER" {
            return Err(BounceMetadataError::InvalidId3Compatibility(
                "ID3v2.4 应使用 TDRC".to_string(),
            ));
        }
        let frame = Id3Frame::new_text(id, enc, text)?;
        self.frames.entry(frame.id_str()).or_default().push(frame);
        Ok(())
    }
    pub fn add_isrc(&mut self, isrc: &IsrcCode) -> BounceMetadataResult<()> {
        let enc = if self.version == Id3Version::V2_4 {
            Id3TextEncoding::Utf8
        } else {
            Id3TextEncoding::Iso8859_1
        };
        self.add_text_frame("TSRC", enc, &isrc.format_compact())
    }
    pub fn frame_count(&self) -> usize {
        self.frames.values().map(Vec::len).sum()
    }
    pub fn encode(&self) -> BounceMetadataResult<Vec<u8>> {
        let mut body = Vec::new();
        for list in self.frames.values() {
            for f in list {
                if f.payload.len() > MAX_ID3_FRAME_BYTES {
                    return Err(BounceMetadataError::InvalidId3FrameSize(
                        f.id_str(),
                        f.payload.len(),
                    ));
                }
                body.extend_from_slice(&f.id);
                let sz = if self.version == Id3Version::V2_4 {
                    encode_syncsafe_u32(f.payload.len() as u32)?
                } else {
                    (f.payload.len() as u32).to_be_bytes()
                };
                body.extend_from_slice(&sz);
                body.extend_from_slice(&f.flags.to_be_bytes());
                body.extend_from_slice(&f.payload);
            }
        }
        let tag_sz = encode_syncsafe_u32(body.len() as u32)?;
        let flags = (u8::from(self.unsynchronisation) << 7)
            | (u8::from(self.footer && self.version == Id3Version::V2_4) << 4);
        let mut out = Vec::with_capacity(10 + body.len() + 10);
        out.extend_from_slice(b"ID3");
        out.extend_from_slice(&[self.version.major(), 0, flags]);
        out.extend_from_slice(&tag_sz);
        out.extend_from_slice(&body);
        if self.footer && self.version == Id3Version::V2_4 {
            out.extend_from_slice(b"3DI");
            out.extend_from_slice(&[self.version.major(), 0, flags]);
            out.extend_from_slice(&tag_sz);
        }
        Ok(out)
    }
    pub fn decode(bytes: &[u8]) -> BounceMetadataResult<Self> {
        if bytes.len() < 10 || &bytes[0..3] != b"ID3" {
            return Err(BounceMetadataError::VerificationFailed(
                "缺少有效 ID3v2 文件头".to_string(),
            ));
        }
        let version = Id3Version::from_major(bytes[3])?;
        let flags = bytes[5];
        let body_len = decode_syncsafe_u32([bytes[6], bytes[7], bytes[8], bytes[9]])? as usize;
        if bytes.len() < 10 + body_len {
            return Err(BounceMetadataError::VerificationFailed(
                "ID3v2 标签体截断".to_string(),
            ));
        }
        let mut doc = Self {
            version,
            unsynchronisation: (flags & 0x80) != 0,
            footer: (flags & 0x10) != 0,
            frames: BTreeMap::new(),
        };
        let (mut cur, end) = (10usize, 10 + body_len);
        while cur + 10 <= end {
            let id_s = &bytes[cur..cur + 4];
            if id_s == [0, 0, 0, 0] {
                break;
            }
            let raw_sz = [
                bytes[cur + 4],
                bytes[cur + 5],
                bytes[cur + 6],
                bytes[cur + 7],
            ];
            let sz = if version == Id3Version::V2_4 {
                decode_syncsafe_u32(raw_sz)? as usize
            } else {
                u32::from_be_bytes(raw_sz) as usize
            };
            let fflags = u16::from_be_bytes([bytes[cur + 8], bytes[cur + 9]]);
            cur += 10;
            if cur + sz > end {
                return Err(BounceMetadataError::VerificationFailed(
                    "ID3v2 帧越界".to_string(),
                ));
            }
            let f = Id3Frame {
                id: [id_s[0], id_s[1], id_s[2], id_s[3]],
                flags: fflags,
                payload: bytes[cur..cur + sz].to_vec(),
            };
            cur += sz;
            doc.frames.entry(f.id_str()).or_default().push(f);
        }
        Ok(doc)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PipelineStageKind {
    ValidateSpec,
    VerifyLoudnessGuard,
    ApplyDitherAndShape,
    ValidateCatalogIds,
    AssembleBwfBext,
    AssembleCueAndInfo,
    AssembleIxml,
    AssembleId3v2,
    ComputeIntegrityDigest,
    VerifyRoundTrip,
    CommitOutputManifest,
}

impl PipelineStageKind {
    pub fn canonical_order(self) -> usize {
        self as usize + 1
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::ValidateSpec => "校验并轨规格",
            Self::VerifyLoudnessGuard => "检查响度余量",
            Self::ApplyDitherAndShape => "抖动与噪声整形",
            Self::ValidateCatalogIds => "校验 ISRC/UPC",
            Self::AssembleBwfBext => "组装 BWF bext",
            Self::AssembleCueAndInfo => "组装 Cue/INFO",
            Self::AssembleIxml => "组装 iXML",
            Self::AssembleId3v2 => "组装 ID3v2",
            Self::ComputeIntegrityDigest => "计算 FNV-1a 摘要",
            Self::VerifyRoundTrip => "回读校验",
            Self::CommitOutputManifest => "提交输出清单",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageStatus {
    Pending,
    Running,
    Completed,
    Skipped,
    Failed,
}

impl StageStatus {
    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Pending, Self::Running | Self::Skipped)
                | (Self::Running, Self::Completed | Self::Failed)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineStageRecord {
    pub kind: PipelineStageKind,
    pub order: usize,
    pub status: StageStatus,
    pub bytes_emitted: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct BounceMetadataBundle {
    pub bext: Option<BwfBextChunk>,
    pub catalog: CatalogIdentifier,
    pub cues: Vec<CueMarker>,
    pub riff_info: BTreeMap<RiffInfoField, String>,
    pub ixml: Option<IxmlMetadata>,
    pub id3: Option<Id3TagDocument>,
    pub measured_lufs: Option<f64>,
    pub measured_true_peak_dbtp: Option<f64>,
    pub measured_lra_lu: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EncodedArtifactSet {
    pub bext_chunk: Vec<u8>,
    pub cue_chunk: Vec<u8>,
    pub info_chunk: Vec<u8>,
    pub ixml_chunk: Vec<u8>,
    pub id3_tag: Vec<u8>,
}

impl EncodedArtifactSet {
    pub fn total_bytes(&self) -> usize {
        self.bext_chunk.len()
            + self.cue_chunk.len()
            + self.info_chunk.len()
            + self.ixml_chunk.len()
            + self.id3_tag.len()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BounceOutputManifest {
    pub effective_container: OutputContainerFormat,
    pub rf64_promoted: bool,
    pub dither_decision: DitherDecision,
    pub quantization_stats: QuantizationStats,
    pub loudness_report: Option<LoudnessGuardReport>,
    pub total_metadata_bytes: usize,
    pub fnv1a_64_digest: u64,
    pub stage_records: Vec<PipelineStageRecord>,
    pub verified: bool,
}

pub fn fnv1a_64_digest(slices: &[&[u8]]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for slice in slices {
        for &b in *slice {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
    }
    hash
}

fn push_stage(
    records: &mut Vec<PipelineStageRecord>,
    kind: PipelineStageKind,
    status: StageStatus,
    bytes_emitted: usize,
    warnings: Vec<String>,
) {
    records.push(PipelineStageRecord {
        kind,
        order: kind.canonical_order(),
        status,
        bytes_emitted,
        warnings,
    });
}

pub fn run_bounce_metadata_pipeline(
    spec: &AudioBounceSpec,
    dither_policy: &DitherPolicy,
    loudness_profile: LoudnessComplianceProfile,
    channels_in: &[Vec<f64>],
    bundle: &BounceMetadataBundle,
) -> BounceMetadataResult<(Vec<Vec<f64>>, EncodedArtifactSet, BounceOutputManifest)> {
    let mut records = Vec::with_capacity(11);
    spec.validate()?;
    let eff = spec.effective_container()?;
    let promoted = spec.needs_rf64_promotion()?;
    push_stage(
        &mut records,
        PipelineStageKind::ValidateSpec,
        StageStatus::Completed,
        0,
        if promoted {
            vec!["自动升级 RF64/BWF".to_string()]
        } else {
            Vec::new()
        },
    );

    let loudness_report = match (
        bundle.measured_lufs,
        bundle.measured_true_peak_dbtp,
        bundle.measured_lra_lu,
    ) {
        (Some(l), Some(t), Some(r)) => Some(evaluate_loudness_guard(
            loudness_profile,
            dither_policy,
            l,
            t,
            r,
        )?),
        _ => None,
    };
    push_stage(
        &mut records,
        PipelineStageKind::VerifyLoudnessGuard,
        if loudness_report.is_some() {
            StageStatus::Completed
        } else {
            StageStatus::Skipped
        },
        0,
        loudness_report
            .as_ref()
            .map(|r| r.notes.clone())
            .unwrap_or_default(),
    );

    let (quantized, dither_decision, stats) =
        apply_dither_and_quantize_block(spec, dither_policy, channels_in)?;
    push_stage(
        &mut records,
        PipelineStageKind::ApplyDitherAndShape,
        StageStatus::Completed,
        stats.total_samples * spec.target_bit_depth.bytes_per_sample(),
        if stats.clipped_samples > 0 {
            vec![format!("削波钳位 {} 次", stats.clipped_samples)]
        } else {
            Vec::new()
        },
    );

    let has_cat = bundle.catalog.isrc.is_some() || bundle.catalog.upc_ean.is_some();
    push_stage(
        &mut records,
        PipelineStageKind::ValidateCatalogIds,
        if has_cat {
            StageStatus::Completed
        } else {
            StageStatus::Skipped
        },
        0,
        Vec::new(),
    );

    let mut art = EncodedArtifactSet::default();
    let bext_st = if eff.supports_bwf() {
        if let Some(b) = &bundle.bext {
            art.bext_chunk = b.build_riff_chunk()?;
            StageStatus::Completed
        } else {
            StageStatus::Skipped
        }
    } else {
        StageStatus::Skipped
    };
    push_stage(
        &mut records,
        PipelineStageKind::AssembleBwfBext,
        bext_st,
        art.bext_chunk.len(),
        Vec::new(),
    );

    let cue_st = if eff.supports_bwf() {
        art.cue_chunk = encode_cue_chunk(&bundle.cues, spec.frame_count)?;
        art.info_chunk = encode_list_info_chunk(&bundle.riff_info);
        if art.cue_chunk.is_empty() && art.info_chunk.is_empty() {
            StageStatus::Skipped
        } else {
            StageStatus::Completed
        }
    } else {
        StageStatus::Skipped
    };
    push_stage(
        &mut records,
        PipelineStageKind::AssembleCueAndInfo,
        cue_st,
        art.cue_chunk.len() + art.info_chunk.len(),
        Vec::new(),
    );

    let ixml_st = if eff.supports_bwf() {
        if let Some(ix) = &bundle.ixml {
            art.ixml_chunk = encode_ixml_chunk(ix);
            StageStatus::Completed
        } else {
            StageStatus::Skipped
        }
    } else {
        StageStatus::Skipped
    };
    push_stage(
        &mut records,
        PipelineStageKind::AssembleIxml,
        ixml_st,
        art.ixml_chunk.len(),
        Vec::new(),
    );

    let allow_id3 =
        eff.prefers_id3v2() || (eff.supports_id3v2() && spec.embed_id3_in_wav_id3_chunk);
    let id3_st = if allow_id3 {
        if let Some(id3) = &bundle.id3 {
            art.id3_tag = id3.encode()?;
            StageStatus::Completed
        } else {
            StageStatus::Skipped
        }
    } else {
        StageStatus::Skipped
    };
    push_stage(
        &mut records,
        PipelineStageKind::AssembleId3v2,
        id3_st,
        art.id3_tag.len(),
        Vec::new(),
    );

    let digest = fnv1a_64_digest(&[
        &art.bext_chunk,
        &art.cue_chunk,
        &art.info_chunk,
        &art.ixml_chunk,
        &art.id3_tag,
    ]);
    push_stage(
        &mut records,
        PipelineStageKind::ComputeIntegrityDigest,
        StageStatus::Completed,
        8,
        Vec::new(),
    );

    if !art.bext_chunk.is_empty() {
        let dec = BwfBextChunk::decode_payload(&art.bext_chunk[8..])?;
        if let Some(orig) = &bundle.bext
            && dec.origination_date != orig.origination_date
        {
            return Err(BounceMetadataError::VerificationFailed(
                "BWF 回读日期不一致".to_string(),
            ));
        }
    }
    if !art.id3_tag.is_empty() {
        let dec = Id3TagDocument::decode(&art.id3_tag)?;
        if let Some(orig) = &bundle.id3
            && dec.frame_count() != orig.frame_count()
        {
            return Err(BounceMetadataError::VerificationFailed(
                "ID3 回读帧数不一致".to_string(),
            ));
        }
    }
    push_stage(
        &mut records,
        PipelineStageKind::VerifyRoundTrip,
        StageStatus::Completed,
        0,
        Vec::new(),
    );
    push_stage(
        &mut records,
        PipelineStageKind::CommitOutputManifest,
        StageStatus::Completed,
        0,
        Vec::new(),
    );

    let manifest = BounceOutputManifest {
        effective_container: eff,
        rf64_promoted: promoted,
        dither_decision,
        quantization_stats: stats,
        loudness_report,
        total_metadata_bytes: art.total_bytes(),
        fnv1a_64_digest: digest,
        stage_records: records,
        verified: true,
    };
    Ok((quantized, art, manifest))
}

pub fn verify_manifest_integrity(
    manifest: &BounceOutputManifest,
    art: &EncodedArtifactSet,
) -> BounceMetadataResult<()> {
    let actual = fnv1a_64_digest(&[
        &art.bext_chunk,
        &art.cue_chunk,
        &art.info_chunk,
        &art.ixml_chunk,
        &art.id3_tag,
    ]);
    if actual != manifest.fnv1a_64_digest {
        return Err(BounceMetadataError::ChecksumMismatch(
            format!("{:016x}", manifest.fnv1a_64_digest),
            format!("{actual:016x}"),
        ));
    }
    let mut prev = 0usize;
    for rec in &manifest.stage_records {
        if rec.order <= prev {
            return Err(BounceMetadataError::StageOrderViolation(format!(
                "阶段 {} 顺序异常",
                rec.kind.label()
            )));
        }
        prev = rec.order;
        if rec.status == StageStatus::Failed {
            return Err(BounceMetadataError::VerificationFailed(format!(
                "存在失败阶段：{}",
                rec.kind.label()
            )));
        }
    }
    if art.total_bytes() != manifest.total_metadata_bytes {
        return Err(BounceMetadataError::VerificationFailed(
            "元数据总字节数不一致".to_string(),
        ));
    }
    Ok(())
}

pub fn format_audit_report(manifest: &BounceOutputManifest) -> String {
    format!(
        "容器={} | RF64={} | 抖动={:?} | 元数据={}字节 | 摘要={:016x} | 校验={}",
        manifest.effective_container.label(),
        manifest.rf64_promoted,
        manifest.dither_decision.action,
        manifest.total_metadata_bytes,
        manifest.fnv1a_64_digest,
        if manifest.verified {
            "通过"
        } else {
            "未通过"
        }
    )
}
