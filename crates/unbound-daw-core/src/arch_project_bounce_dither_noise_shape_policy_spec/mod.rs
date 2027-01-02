use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_SUPPORTED_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_SUPPORTED_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SUPPORTED_CHANNELS: u16 = 128;
const MAX_DITHER_LEVEL_LSB: f64 = 2.0;
const MAX_ERROR_FEEDBACK_TAPS: usize = 5;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BitDepth {
    Int8,
    Int16,
    Int24,
    Int32,
    Float32,
    Float64,
}

impl BitDepth {
    pub fn bits(&self) -> u8 {
        match self {
            Self::Int8 => 8,
            Self::Int16 => 16,
            Self::Int24 => 24,
            Self::Int32 => 32,
            Self::Float32 => 32,
            Self::Float64 => 64,
        }
    }

    pub fn is_integer(&self) -> bool {
        matches!(self, Self::Int8 | Self::Int16 | Self::Int24 | Self::Int32)
    }

    pub fn is_float(&self) -> bool {
        !self.is_integer()
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Int8 => "8 位整数",
            Self::Int16 => "16 位整数",
            Self::Int24 => "24 位整数",
            Self::Int32 => "32 位整数",
            Self::Float32 => "32 位浮点",
            Self::Float64 => "64 位浮点",
        }
    }

    pub fn quantization_levels(&self) -> Option<f64> {
        match self {
            Self::Int8 => Some(128.0),
            Self::Int16 => Some(32_768.0),
            Self::Int24 => Some(8_388_608.0),
            Self::Int32 => Some(2_147_483_648.0),
            Self::Float32 | Self::Float64 => None,
        }
    }

    pub fn lsb_step(&self) -> Option<f64> {
        self.quantization_levels().map(|levels| 1.0 / levels)
    }

    pub fn dynamic_range_db(&self) -> f64 {
        match self {
            Self::Int8 => 48.16,
            Self::Int16 => 96.33,
            Self::Int24 => 144.49,
            Self::Int32 => 192.66,
            Self::Float32 => 1528.0,
            Self::Float64 => 6168.0,
        }
    }

    pub fn min_integer_bound(&self) -> Option<f64> {
        self.quantization_levels().map(|levels| -levels)
    }

    pub fn max_integer_bound(&self) -> Option<f64> {
        self.quantization_levels().map(|levels| levels - 1.0)
    }

    pub fn requires_dither_from(&self, source: Self) -> bool {
        if !self.is_integer() {
            return false;
        }
        if source.is_float() {
            return true;
        }
        source.bits() > self.bits()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DitherAlgorithm {
    None,
    Rpdf,
    Tpdf,
    HighPassTpdf,
    Gaussian,
}

impl DitherAlgorithm {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::None => "无抖动（直通截断/舍入）",
            Self::Rpdf => "矩形分布抖动（RPDF）",
            Self::Tpdf => "三角分布抖动（TPDF）",
            Self::HighPassTpdf => "高通三角抖动（HP-TPDF）",
            Self::Gaussian => "近似高斯抖动（Gaussian）",
        }
    }

    pub fn noise_floor_offset_db(&self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Rpdf => 3.01,
            Self::Tpdf => 4.77,
            Self::HighPassTpdf => 4.77,
            Self::Gaussian => 6.02,
        }
    }

    pub fn peak_amplitude_lsb(&self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Rpdf => 0.5,
            Self::Tpdf => 1.0,
            Self::HighPassTpdf => 1.0,
            Self::Gaussian => 1.5,
        }
    }

    pub fn eliminates_error_modulation(&self) -> bool {
        matches!(self, Self::Tpdf | Self::HighPassTpdf | Self::Gaussian)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoiseShapingCurve {
    None,
    FirstOrder,
    SecondOrder,
    PsychoacousticSimple,
    AggressiveMastering,
}

impl NoiseShapingCurve {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::None => "无噪声整形（平坦）",
            Self::FirstOrder => "一阶高通整形",
            Self::SecondOrder => "二阶高通整形",
            Self::PsychoacousticSimple => "简明心理声学整形",
            Self::AggressiveMastering => "强母带高阶整形",
        }
    }

    pub fn order(&self) -> usize {
        match self {
            Self::None => 0,
            Self::FirstOrder => 1,
            Self::SecondOrder => 2,
            Self::PsychoacousticSimple => 3,
            Self::AggressiveMastering => 5,
        }
    }

    pub fn feedback_coeffs(&self) -> [f64; MAX_ERROR_FEEDBACK_TAPS] {
        match self {
            Self::None => [0.0, 0.0, 0.0, 0.0, 0.0],
            Self::FirstOrder => [1.0, 0.0, 0.0, 0.0, 0.0],
            Self::SecondOrder => [2.0, -1.0, 0.0, 0.0, 0.0],
            Self::PsychoacousticSimple => [1.623, -0.982, 0.109, 0.0, 0.0],
            Self::AggressiveMastering => [2.033, -2.165, 1.959, -1.590, 0.614],
        }
    }

    pub fn is_psychoacoustic(&self) -> bool {
        matches!(self, Self::PsychoacousticSimple | Self::AggressiveMastering)
    }

    pub fn supports_high_sample_rate_cleanly(&self) -> bool {
        !matches!(self, Self::AggressiveMastering)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoundingMode {
    RoundNearestEven,
    RoundNearestAway,
    Truncate,
}

impl RoundingMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::RoundNearestEven => "四舍六入五成双",
            Self::RoundNearestAway => "四舍五入远离零",
            Self::Truncate => "向零截断",
        }
    }

    pub fn apply(&self, value: f64) -> f64 {
        match self {
            Self::RoundNearestEven => value.round_ties_even(),
            Self::RoundNearestAway => value.round(),
            Self::Truncate => value.trunc(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OverflowPolicy {
    SaturateClamp,
    WrapForbiddenError,
    AutoHeadroomAttenuate,
}

impl OverflowPolicy {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::SaturateClamp => "饱和钳位",
            Self::WrapForbiddenError => "禁止回绕并报错",
            Self::AutoHeadroomAttenuate => "自动安全余量衰减",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DitherGainStage {
    PreLimiter,
    PostLimiterFinal,
    BypassWhenBitTransparent,
}

impl DitherGainStage {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::PreLimiter => "限幅器前（不合规）",
            Self::PostLimiterFinal => "限幅器后最终级",
            Self::BypassWhenBitTransparent => "位透明时自动旁路",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BounceStage {
    MasterFinalDelivery,
    StemExportForMixing,
    IntermediateFreeze,
    ArchiveLossless,
    PreviewLossySource,
}

impl BounceStage {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::MasterFinalDelivery => "母带最终交付",
            Self::StemExportForMixing => "分轨混音导出",
            Self::IntermediateFreeze => "中间冻结渲染",
            Self::ArchiveLossless => "无损工程归档",
            Self::PreviewLossySource => "有损预览源导出",
        }
    }

    pub fn recommends_noise_shaping(&self) -> bool {
        matches!(self, Self::MasterFinalDelivery)
    }

    pub fn forbids_aggressive_shaping(&self) -> bool {
        matches!(self, Self::StemExportForMixing | Self::IntermediateFreeze)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BounceContext {
    pub source_depth: BitDepth,
    pub target_depth: BitDepth,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub stage: BounceStage,
    pub is_chained_bounce: bool,
    pub prior_dither_applied: bool,
    pub true_peak_dbtp: Option<f64>,
    pub auto_apply_safety_headroom: bool,
    pub seed: u64,
}

impl BounceContext {
    pub fn new(
        source_depth: BitDepth,
        target_depth: BitDepth,
        sample_rate_hz: u32,
        channels: u16,
        stage: BounceStage,
    ) -> Self {
        Self {
            source_depth,
            target_depth,
            sample_rate_hz,
            channels,
            stage,
            is_chained_bounce: false,
            prior_dither_applied: false,
            true_peak_dbtp: None,
            auto_apply_safety_headroom: true,
            seed: 0x51a7_c0de_2027_0428,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DitherNoiseShapePolicy {
    pub preset_name: String,
    pub algorithm: DitherAlgorithm,
    pub shaping: NoiseShapingCurve,
    pub rounding: RoundingMode,
    pub overflow: OverflowPolicy,
    pub stage_placement: DitherGainStage,
    pub level_lsb: f64,
    pub auto_disable_on_identical_or_upconvert: bool,
    pub auto_bypass_on_prior_dither: bool,
    pub prevent_double_dither_error: bool,
    pub max_true_peak_dbtp: f64,
    pub channel_decorrelation: bool,
    pub per_channel_seed_stride: u64,
}

impl DitherNoiseShapePolicy {
    pub fn preset_cd_master_16bit() -> Self {
        Self {
            preset_name: String::from("cd-master-16bit"),
            algorithm: DitherAlgorithm::Tpdf,
            shaping: NoiseShapingCurve::PsychoacousticSimple,
            rounding: RoundingMode::RoundNearestEven,
            overflow: OverflowPolicy::AutoHeadroomAttenuate,
            stage_placement: DitherGainStage::PostLimiterFinal,
            level_lsb: 1.0,
            auto_disable_on_identical_or_upconvert: true,
            auto_bypass_on_prior_dither: false,
            prevent_double_dither_error: true,
            max_true_peak_dbtp: -0.3,
            channel_decorrelation: true,
            per_channel_seed_stride: 0x9e37_79b9_7f4a_7c15,
        }
    }

    pub fn preset_streaming_24bit() -> Self {
        Self {
            preset_name: String::from("streaming-24bit"),
            algorithm: DitherAlgorithm::Tpdf,
            shaping: NoiseShapingCurve::FirstOrder,
            rounding: RoundingMode::RoundNearestEven,
            overflow: OverflowPolicy::AutoHeadroomAttenuate,
            stage_placement: DitherGainStage::PostLimiterFinal,
            level_lsb: 1.0,
            auto_disable_on_identical_or_upconvert: true,
            auto_bypass_on_prior_dither: true,
            prevent_double_dither_error: false,
            max_true_peak_dbtp: -1.0,
            channel_decorrelation: true,
            per_channel_seed_stride: 0x9e37_79b9_7f4a_7c15,
        }
    }

    pub fn preset_stem_export_32f() -> Self {
        Self {
            preset_name: String::from("stem-export-32f"),
            algorithm: DitherAlgorithm::None,
            shaping: NoiseShapingCurve::None,
            rounding: RoundingMode::RoundNearestEven,
            overflow: OverflowPolicy::SaturateClamp,
            stage_placement: DitherGainStage::BypassWhenBitTransparent,
            level_lsb: 0.0,
            auto_disable_on_identical_or_upconvert: true,
            auto_bypass_on_prior_dither: true,
            prevent_double_dither_error: false,
            max_true_peak_dbtp: -0.1,
            channel_decorrelation: true,
            per_channel_seed_stride: 0x9e37_79b9_7f4a_7c15,
        }
    }

    pub fn preset_archive_transparent() -> Self {
        Self {
            preset_name: String::from("archive-transparent"),
            algorithm: DitherAlgorithm::Tpdf,
            shaping: NoiseShapingCurve::None,
            rounding: RoundingMode::RoundNearestEven,
            overflow: OverflowPolicy::WrapForbiddenError,
            stage_placement: DitherGainStage::BypassWhenBitTransparent,
            level_lsb: 1.0,
            auto_disable_on_identical_or_upconvert: true,
            auto_bypass_on_prior_dither: false,
            prevent_double_dither_error: true,
            max_true_peak_dbtp: -0.1,
            channel_decorrelation: true,
            per_channel_seed_stride: 0x9e37_79b9_7f4a_7c15,
        }
    }

    pub fn preset_conservative_tpdf() -> Self {
        Self {
            preset_name: String::from("conservative-tpdf"),
            algorithm: DitherAlgorithm::Tpdf,
            shaping: NoiseShapingCurve::None,
            rounding: RoundingMode::RoundNearestEven,
            overflow: OverflowPolicy::SaturateClamp,
            stage_placement: DitherGainStage::PostLimiterFinal,
            level_lsb: 1.0,
            auto_disable_on_identical_or_upconvert: true,
            auto_bypass_on_prior_dither: true,
            prevent_double_dither_error: false,
            max_true_peak_dbtp: -0.5,
            channel_decorrelation: true,
            per_channel_seed_stride: 0x9e37_79b9_7f4a_7c15,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

impl AuditSeverity {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub code: String,
    pub severity: AuditSeverity,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedDitherPlan {
    pub preset_name: String,
    pub effective_algorithm: DitherAlgorithm,
    pub effective_shaping: NoiseShapingCurve,
    pub effective_rounding: RoundingMode,
    pub effective_overflow: OverflowPolicy,
    pub target_depth: BitDepth,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub effective_level_lsb: f64,
    pub safety_headroom_db: f64,
    pub safety_headroom_linear: f64,
    pub dither_enabled: bool,
    pub bypassed_due_to_transparency: bool,
    pub bypassed_due_to_prior_dither: bool,
    pub channel_decorrelation: bool,
    pub base_seed: u64,
    pub per_channel_seed_stride: u64,
    pub expected_noise_floor_db: f64,
    pub policy_fingerprint: String,
    pub findings: Vec<AuditFinding>,
}

impl ResolvedDitherPlan {
    pub fn warning_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == AuditSeverity::Warning)
            .count()
    }

    pub fn critical_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == AuditSeverity::Critical)
            .count()
    }

    pub fn channel_seed(&self, channel_index: u16) -> u64 {
        calculate_channel_seed(
            self.base_seed,
            channel_index,
            self.per_channel_seed_stride,
            self.channel_decorrelation,
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolicyAuditReport {
    pub passed: bool,
    pub critical_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub findings: Vec<AuditFinding>,
    pub plan: ResolvedDitherPlan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DitherPolicyError {
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    InvalidDitherLevel(String),
    InvalidMaxTruePeak(String),
    InvalidTruePeakReading(String),
    InvalidStagePlacement,
    DoubleDitherForbidden,
    EmptyPresetName,
    DuplicatePresetName(String),
    PresetNotFound(String),
    BlockLengthMismatch {
        input_len: usize,
        output_len: usize,
    },
    InvalidChannelIndex {
        channel_index: u16,
        channels: u16,
    },
    OverflowDetected {
        channel_index: u16,
        sample_index: usize,
    },
}

impl fmt::Display for DitherPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率 {rate} Hz 超出支持范围（{MIN_SUPPORTED_SAMPLE_RATE_HZ}..={MAX_SUPPORTED_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidChannelCount(ch) => {
                write!(
                    f,
                    "声道数 {ch} 超出支持范围（1..={MAX_SUPPORTED_CHANNELS}）"
                )
            }
            Self::InvalidDitherLevel(val) => {
                write!(
                    f,
                    "抖动幅度 {val} 无效，必须为有限数值且位于 0.0..={MAX_DITHER_LEVEL_LSB} LSB 之间"
                )
            }
            Self::InvalidMaxTruePeak(val) => {
                write!(
                    f,
                    "最大真实峰值门限 {val} 无效，必须为有限数值且不高于 0.0 dBTP"
                )
            }
            Self::InvalidTruePeakReading(val) => {
                write!(f, "当前真实峰值读数 {val} 无效，必须为有限数值")
            }
            Self::InvalidStagePlacement => {
                write!(
                    f,
                    "禁止在限幅器前施加抖动与噪声整形，请改为限幅器后最终级或位透明自动旁路"
                )
            }
            Self::DoubleDitherForbidden => {
                write!(
                    f,
                    "检测到二次并轨或前置链路已施加抖动，当前策略禁止重复抖动"
                )
            }
            Self::EmptyPresetName => {
                write!(f, "策略预设名称不能为空")
            }
            Self::DuplicatePresetName(name) => {
                write!(f, "策略预设名称已存在：{name}")
            }
            Self::PresetNotFound(name) => {
                write!(f, "未找到指定的策略预设：{name}")
            }
            Self::BlockLengthMismatch {
                input_len,
                output_len,
            } => {
                write!(
                    f,
                    "量化块输入长度（{input_len}）与输出缓冲区长度（{output_len}）不一致"
                )
            }
            Self::InvalidChannelIndex {
                channel_index,
                channels,
            } => {
                write!(
                    f,
                    "声道索引 {channel_index} 超出规划声道数上限（共 {channels} 声道）"
                )
            }
            Self::OverflowDetected {
                channel_index,
                sample_index,
            } => {
                write!(
                    f,
                    "声道 {channel_index} 第 {sample_index} 个样本发生量化溢出，当前策略禁止回绕或钳位"
                )
            }
        }
    }
}

impl Error for DitherPolicyError {}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_bytes(hash, &normalized.to_bits().to_le_bytes());
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    20.0 * linear.max(1e-12).log10()
}

pub fn calculate_channel_seed(
    base_seed: u64,
    channel_index: u16,
    stride: u64,
    decorrelate: bool,
) -> u64 {
    if !decorrelate || channel_index == 0 {
        return base_seed;
    }
    let offset = stride.wrapping_mul(u64::from(channel_index));
    let mut mixed = base_seed ^ offset.rotate_left(17);
    mixed = mixed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    mixed ^ (mixed >> 31)
}

fn compute_plan_fingerprint(
    preset_name: &str,
    algo: DitherAlgorithm,
    shaping: NoiseShapingCurve,
    rounding: RoundingMode,
    overflow: OverflowPolicy,
    target_depth: BitDepth,
    sample_rate_hz: u32,
    channels: u16,
    level_lsb: f64,
    headroom_db: f64,
    dither_enabled: bool,
    decorrelate: bool,
    base_seed: u64,
) -> String {
    let mut h = FNV1A_OFFSET_BASIS;
    fnv1a_update_bytes(&mut h, preset_name.as_bytes());
    fnv1a_update_u64(&mut h, algo as u64);
    fnv1a_update_u64(&mut h, shaping as u64);
    fnv1a_update_u64(&mut h, rounding as u64);
    fnv1a_update_u64(&mut h, overflow as u64);
    fnv1a_update_u64(&mut h, target_depth as u64);
    fnv1a_update_u64(&mut h, u64::from(sample_rate_hz));
    fnv1a_update_u64(&mut h, u64::from(channels));
    fnv1a_update_f64(&mut h, level_lsb);
    fnv1a_update_f64(&mut h, headroom_db);
    fnv1a_update_u64(&mut h, u64::from(dither_enabled));
    fnv1a_update_u64(&mut h, u64::from(decorrelate));
    fnv1a_update_u64(&mut h, base_seed);
    format!("bds-v1:{h:016x}")
}

pub fn validate_inputs(
    ctx: &BounceContext,
    policy: &DitherNoiseShapePolicy,
) -> Result<(), DitherPolicyError> {
    if ctx.sample_rate_hz < MIN_SUPPORTED_SAMPLE_RATE_HZ
        || ctx.sample_rate_hz > MAX_SUPPORTED_SAMPLE_RATE_HZ
    {
        return Err(DitherPolicyError::InvalidSampleRate(ctx.sample_rate_hz));
    }
    if ctx.channels == 0 || ctx.channels > MAX_SUPPORTED_CHANNELS {
        return Err(DitherPolicyError::InvalidChannelCount(ctx.channels));
    }
    if !policy.level_lsb.is_finite()
        || policy.level_lsb < 0.0
        || policy.level_lsb > MAX_DITHER_LEVEL_LSB
    {
        return Err(DitherPolicyError::InvalidDitherLevel(format!(
            "{}",
            policy.level_lsb
        )));
    }
    if !policy.max_true_peak_dbtp.is_finite() || policy.max_true_peak_dbtp > 0.0 {
        return Err(DitherPolicyError::InvalidMaxTruePeak(format!(
            "{}",
            policy.max_true_peak_dbtp
        )));
    }
    if let Some(tp) = ctx.true_peak_dbtp
        && !tp.is_finite()
    {
        return Err(DitherPolicyError::InvalidTruePeakReading(format!("{tp}")));
    }
    if policy.stage_placement == DitherGainStage::PreLimiter {
        return Err(DitherPolicyError::InvalidStagePlacement);
    }
    if policy.preset_name.trim().is_empty() {
        return Err(DitherPolicyError::EmptyPresetName);
    }
    Ok(())
}

pub fn resolve_bounce_policy(
    ctx: &BounceContext,
    policy: &DitherNoiseShapePolicy,
) -> Result<ResolvedDitherPlan, DitherPolicyError> {
    validate_inputs(ctx, policy)?;

    let mut findings = Vec::new();
    let needs_dither = ctx.target_depth.requires_dither_from(ctx.source_depth);
    let mut effective_algorithm = policy.algorithm;
    let mut effective_shaping = policy.shaping;
    let mut effective_level = policy.level_lsb;
    let mut bypassed_due_to_transparency = false;
    let mut bypassed_due_to_prior_dither = false;

    if !needs_dither && policy.auto_disable_on_identical_or_upconvert {
        effective_algorithm = DitherAlgorithm::None;
        effective_shaping = NoiseShapingCurve::None;
        effective_level = 0.0;
        bypassed_due_to_transparency = true;
        findings.push(AuditFinding {
            code: String::from("BIT_TRANSPARENT_BYPASS"),
            severity: AuditSeverity::Info,
            message_zh: String::from(
                "目标位深为浮点或高于等于源整数位深，已自动旁路抖动与噪声整形",
            ),
        });
    } else if !needs_dither && policy.algorithm != DitherAlgorithm::None {
        findings.push(AuditFinding {
            code: String::from("UNNECESSARY_DITHER"),
            severity: AuditSeverity::Warning,
            message_zh: String::from("当前转换无需抖动，但策略未开启自动禁用，将引入额外底噪"),
        });
    }

    if needs_dither && (ctx.is_chained_bounce || ctx.prior_dither_applied) {
        if policy.prevent_double_dither_error {
            return Err(DitherPolicyError::DoubleDitherForbidden);
        }
        if policy.auto_bypass_on_prior_dither {
            effective_algorithm = DitherAlgorithm::None;
            effective_shaping = NoiseShapingCurve::None;
            effective_level = 0.0;
            bypassed_due_to_prior_dither = true;
            findings.push(AuditFinding {
                code: String::from("PRIOR_DITHER_BYPASS"),
                severity: AuditSeverity::Warning,
                message_zh: String::from("检测到二次并轨或前置已抖动，已自动旁路以避免噪声叠加"),
            });
        } else {
            findings.push(AuditFinding {
                code: String::from("DOUBLE_DITHER_RISK"),
                severity: AuditSeverity::Warning,
                message_zh: String::from("检测到二次并轨或前置已抖动，继续施加抖动会导致底噪抬升"),
            });
        }
    }

    let dither_enabled = effective_algorithm != DitherAlgorithm::None && effective_level > 0.0;

    if !dither_enabled && effective_shaping != NoiseShapingCurve::None {
        effective_shaping = NoiseShapingCurve::None;
        findings.push(AuditFinding {
            code: String::from("SHAPING_DISABLED_WITHOUT_DITHER"),
            severity: AuditSeverity::Info,
            message_zh: String::from("抖动已关闭，已同步关闭噪声整形以避免未去相关量化误差放大"),
        });
    }

    if dither_enabled && effective_shaping.is_psychoacoustic() {
        if ctx.sample_rate_hz >= 88_200 && !effective_shaping.supports_high_sample_rate_cleanly() {
            findings.push(AuditFinding {
                code: String::from("HIGH_SR_AGGRESSIVE_SHAPING"),
                severity: AuditSeverity::Warning,
                message_zh: String::from(
                    "高采样率下使用强母带整形可能导致超声频段能量陡增，建议降为一阶或二阶",
                ),
            });
        }
        if ctx.stage.forbids_aggressive_shaping()
            && effective_shaping == NoiseShapingCurve::AggressiveMastering
        {
            findings.push(AuditFinding {
                code: String::from("STAGE_SHAPING_MISMATCH"),
                severity: AuditSeverity::Warning,
                message_zh: String::from("分轨导出或中间冻结阶段不建议使用强母带噪声整形"),
            });
        }
    }

    if dither_enabled && !effective_algorithm.eliminates_error_modulation() {
        findings.push(AuditFinding {
            code: String::from("CORRELATED_QUANT_NOISE"),
            severity: AuditSeverity::Warning,
            message_zh: String::from(
                "当前抖动算法无法完全消除量化误差相关性，建议改用 TPDF 或 HP-TPDF",
            ),
        });
    }

    if dither_enabled && ctx.channels > 1 && !policy.channel_decorrelation {
        findings.push(AuditFinding {
            code: String::from("CHANNEL_CORRELATED_DITHER"),
            severity: AuditSeverity::Warning,
            message_zh: String::from("多声道导出未开启抖动去相关，可能导致中央声像噪声聚集"),
        });
    }

    if dither_enabled
        && ctx.stage.recommends_noise_shaping()
        && effective_shaping == NoiseShapingCurve::None
    {
        findings.push(AuditFinding {
            code: String::from("MASTER_NO_SHAPING_INFO"),
            severity: AuditSeverity::Info,
            message_zh: String::from(
                "母带最终交付未启用噪声整形，低位深输出可考虑一阶或心理声学整形",
            ),
        });
    }

    let mut safety_headroom_db = 0.0;
    if dither_enabled
        && let Some(tp_db) = ctx.true_peak_dbtp
        && tp_db > policy.max_true_peak_dbtp
    {
        let excess_db = tp_db - policy.max_true_peak_dbtp;
        let dither_margin_db = if let Some(lsb_step) = ctx.target_depth.lsb_step() {
            let peak_amp = effective_algorithm.peak_amplitude_lsb() * effective_level * lsb_step;
            linear_to_db(1.0 + peak_amp).max(0.0)
        } else {
            0.0
        };
        if ctx.auto_apply_safety_headroom
            && policy.overflow == OverflowPolicy::AutoHeadroomAttenuate
        {
            safety_headroom_db = -(excess_db + dither_margin_db);
            findings.push(AuditFinding {
                code: String::from("AUTO_HEADROOM_APPLIED"),
                severity: AuditSeverity::Info,
                message_zh: format!(
                    "真实峰值高于门限，已自动施加 {:.3} dB 安全余量衰减防止抖动叠加削波",
                    safety_headroom_db
                ),
            });
        } else {
            findings.push(AuditFinding {
                code: String::from("TRUE_PEAK_CLIP_RISK"),
                severity: AuditSeverity::Critical,
                message_zh: format!(
                    "真实峰值 {tp_db:.2} dBTP 超过策略门限 {:.2} dBTP，叠加抖动存在削波风险",
                    policy.max_true_peak_dbtp
                ),
            });
        }
    }

    let safety_headroom_linear = db_to_linear(safety_headroom_db);
    let expected_noise_floor_db = if dither_enabled {
        -ctx.target_depth.dynamic_range_db() + effective_algorithm.noise_floor_offset_db()
    } else {
        -ctx.target_depth.dynamic_range_db()
    };

    let policy_fingerprint = compute_plan_fingerprint(
        &policy.preset_name,
        effective_algorithm,
        effective_shaping,
        policy.rounding,
        policy.overflow,
        ctx.target_depth,
        ctx.sample_rate_hz,
        ctx.channels,
        effective_level,
        safety_headroom_db,
        dither_enabled,
        policy.channel_decorrelation,
        ctx.seed,
    );

    Ok(ResolvedDitherPlan {
        preset_name: policy.preset_name.clone(),
        effective_algorithm,
        effective_shaping,
        effective_rounding: policy.rounding,
        effective_overflow: policy.overflow,
        target_depth: ctx.target_depth,
        sample_rate_hz: ctx.sample_rate_hz,
        channels: ctx.channels,
        effective_level_lsb: effective_level,
        safety_headroom_db,
        safety_headroom_linear,
        dither_enabled,
        bypassed_due_to_transparency,
        bypassed_due_to_prior_dither,
        channel_decorrelation: policy.channel_decorrelation,
        base_seed: ctx.seed,
        per_channel_seed_stride: policy.per_channel_seed_stride,
        expected_noise_floor_db,
        policy_fingerprint,
        findings,
    })
}

pub fn audit_bounce_policy(
    ctx: &BounceContext,
    policy: &DitherNoiseShapePolicy,
) -> Result<PolicyAuditReport, DitherPolicyError> {
    let plan = resolve_bounce_policy(ctx, policy)?;
    let mut critical_count = 0usize;
    let mut warning_count = 0usize;
    let mut info_count = 0usize;
    for item in &plan.findings {
        match item.severity {
            AuditSeverity::Critical => critical_count += 1,
            AuditSeverity::Warning => warning_count += 1,
            AuditSeverity::Info => info_count += 1,
        }
    }
    Ok(PolicyAuditReport {
        passed: critical_count == 0,
        critical_count,
        warning_count,
        info_count,
        findings: plan.findings.clone(),
        plan,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchBounceSummary {
    pub plans: BTreeMap<String, ResolvedDitherPlan>,
    pub failed_jobs: BTreeMap<String, String>,
    pub bypassed_jobs: BTreeSet<String>,
    pub warning_jobs: BTreeSet<String>,
    pub total_warnings: usize,
    pub total_criticals: usize,
}

pub fn plan_batch_bounces(
    jobs: &BTreeMap<String, BounceContext>,
    policy: &DitherNoiseShapePolicy,
) -> BatchBounceSummary {
    let mut plans = BTreeMap::new();
    let mut failed_jobs = BTreeMap::new();
    let mut bypassed_jobs = BTreeSet::new();
    let mut warning_jobs = BTreeSet::new();
    let mut total_warnings = 0usize;
    let mut total_criticals = 0usize;

    for (job_id, ctx) in jobs {
        match resolve_bounce_policy(ctx, policy) {
            Ok(plan) => {
                if plan.bypassed_due_to_transparency || plan.bypassed_due_to_prior_dither {
                    bypassed_jobs.insert(job_id.clone());
                }
                let wc = plan.warning_count();
                let cc = plan.critical_count();
                if wc > 0 || cc > 0 {
                    warning_jobs.insert(job_id.clone());
                }
                total_warnings += wc;
                total_criticals += cc;
                plans.insert(job_id.clone(), plan);
            }
            Err(err) => {
                failed_jobs.insert(job_id.clone(), err.to_string());
            }
        }
    }

    BatchBounceSummary {
        plans,
        failed_jobs,
        bypassed_jobs,
        warning_jobs,
        total_warnings,
        total_criticals,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitMix64Rng {
    state: u64,
}

impl SplitMix64Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn next_unit_bipolar(&mut self) -> f64 {
        let top = (self.next_u64() >> 11) as f64;
        let norm = top / ((1_u64 << 53) as f64);
        norm - 0.5
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct QuantizeBlockStats {
    pub sample_count: usize,
    pub clipped_count: usize,
    pub max_abs_error_lsb: f64,
    pub rms_error_lsb: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelDitherState {
    channel_index: u16,
    rng: SplitMix64Rng,
    prev_uniform: f64,
    error_history: [f64; MAX_ERROR_FEEDBACK_TAPS],
    initial_seed: u64,
}

impl ChannelDitherState {
    pub fn for_plan(
        plan: &ResolvedDitherPlan,
        channel_index: u16,
    ) -> Result<Self, DitherPolicyError> {
        if channel_index >= plan.channels {
            return Err(DitherPolicyError::InvalidChannelIndex {
                channel_index,
                channels: plan.channels,
            });
        }
        let seed = plan.channel_seed(channel_index);
        Ok(Self {
            channel_index,
            rng: SplitMix64Rng::new(seed),
            prev_uniform: 0.0,
            error_history: [0.0; MAX_ERROR_FEEDBACK_TAPS],
            initial_seed: seed,
        })
    }

    pub fn channel_index(&self) -> u16 {
        self.channel_index
    }

    pub fn reset(&mut self) {
        self.rng = SplitMix64Rng::new(self.initial_seed);
        self.prev_uniform = 0.0;
        self.error_history = [0.0; MAX_ERROR_FEEDBACK_TAPS];
    }

    fn next_dither_lsb(&mut self, algorithm: DitherAlgorithm, level_lsb: f64) -> f64 {
        if level_lsb == 0.0 {
            return 0.0;
        }
        let raw = match algorithm {
            DitherAlgorithm::None => 0.0,
            DitherAlgorithm::Rpdf => self.rng.next_unit_bipolar(),
            DitherAlgorithm::Tpdf => self.rng.next_unit_bipolar() + self.rng.next_unit_bipolar(),
            DitherAlgorithm::HighPassTpdf => {
                let current = self.rng.next_unit_bipolar();
                let diff = current - self.prev_uniform;
                self.prev_uniform = current;
                diff
            }
            DitherAlgorithm::Gaussian => {
                let sum = self.rng.next_unit_bipolar()
                    + self.rng.next_unit_bipolar()
                    + self.rng.next_unit_bipolar()
                    + self.rng.next_unit_bipolar();
                (sum * 0.75).clamp(-1.5, 1.5)
            }
        };
        raw * level_lsb
    }

    fn shaping_feedback_lsb(&self, curve: NoiseShapingCurve) -> f64 {
        let coeffs = curve.feedback_coeffs();
        let mut acc = 0.0;
        let mut i = 0usize;
        while i < MAX_ERROR_FEEDBACK_TAPS {
            acc += coeffs[i] * self.error_history[i];
            i += 1;
        }
        acc
    }

    fn push_error_lsb(&mut self, err: f64) {
        let mut i = MAX_ERROR_FEEDBACK_TAPS - 1;
        while i > 0 {
            self.error_history[i] = self.error_history[i - 1];
            i -= 1;
        }
        self.error_history[0] = err;
    }

    pub fn quantize_sample(
        &mut self,
        sample: f64,
        plan: &ResolvedDitherPlan,
        sample_index: usize,
    ) -> Result<(f64, bool, f64), DitherPolicyError> {
        let scaled_input = sample * plan.safety_headroom_linear;
        let (Some(levels), Some(min_bound), Some(max_bound)) = (
            plan.target_depth.quantization_levels(),
            plan.target_depth.min_integer_bound(),
            plan.target_depth.max_integer_bound(),
        ) else {
            return Ok((scaled_input, false, 0.0));
        };

        let sample_lsb = scaled_input * levels;
        let feedback_lsb = if plan.dither_enabled {
            self.shaping_feedback_lsb(plan.effective_shaping)
        } else {
            0.0
        };
        let dither_lsb = if plan.dither_enabled {
            self.next_dither_lsb(plan.effective_algorithm, plan.effective_level_lsb)
        } else {
            0.0
        };

        let pre_round_lsb = sample_lsb + feedback_lsb + dither_lsb;
        let mut quantized_lsb = plan.effective_rounding.apply(pre_round_lsb);
        let mut clipped = false;

        if quantized_lsb < min_bound || quantized_lsb > max_bound {
            if plan.effective_overflow == OverflowPolicy::WrapForbiddenError {
                return Err(DitherPolicyError::OverflowDetected {
                    channel_index: self.channel_index,
                    sample_index,
                });
            }
            quantized_lsb = quantized_lsb.clamp(min_bound, max_bound);
            clipped = true;
        }

        let err_lsb = quantized_lsb - (sample_lsb + feedback_lsb);
        if plan.dither_enabled && plan.effective_shaping != NoiseShapingCurve::None {
            self.push_error_lsb(err_lsb.clamp(-4.0, 4.0));
        }

        let total_err_lsb = quantized_lsb - sample_lsb;
        Ok((quantized_lsb / levels, clipped, total_err_lsb))
    }

    pub fn quantize_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
        plan: &ResolvedDitherPlan,
    ) -> Result<QuantizeBlockStats, DitherPolicyError> {
        if input.len() != output.len() {
            return Err(DitherPolicyError::BlockLengthMismatch {
                input_len: input.len(),
                output_len: output.len(),
            });
        }
        if input.is_empty() {
            return Ok(QuantizeBlockStats::default());
        }

        let mut clipped_count = 0usize;
        let mut max_abs_err = 0.0_f64;
        let mut sum_sq_err = 0.0_f64;

        for (idx, (&s, dst)) in input.iter().zip(output.iter_mut()).enumerate() {
            let (q, clipped, err_lsb) = self.quantize_sample(s, plan, idx)?;
            *dst = q;
            if clipped {
                clipped_count += 1;
            }
            let abs_err = err_lsb.abs();
            if abs_err > max_abs_err {
                max_abs_err = abs_err;
            }
            sum_sq_err += err_lsb * err_lsb;
        }

        let rms_error_lsb = (sum_sq_err / (input.len() as f64)).sqrt();
        Ok(QuantizeBlockStats {
            sample_count: input.len(),
            clipped_count,
            max_abs_error_lsb: max_abs_err,
            rms_error_lsb,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct PolicyRegistry {
    presets: BTreeMap<String, DitherNoiseShapePolicy>,
}

impl PolicyRegistry {
    pub fn with_builtin_presets() -> Self {
        let mut registry = Self::default();
        let builtins = [
            DitherNoiseShapePolicy::preset_cd_master_16bit(),
            DitherNoiseShapePolicy::preset_streaming_24bit(),
            DitherNoiseShapePolicy::preset_stem_export_32f(),
            DitherNoiseShapePolicy::preset_archive_transparent(),
            DitherNoiseShapePolicy::preset_conservative_tpdf(),
        ];
        for p in builtins {
            registry.presets.insert(p.preset_name.clone(), p);
        }
        registry
    }

    pub fn register(&mut self, policy: DitherNoiseShapePolicy) -> Result<(), DitherPolicyError> {
        let name = policy.preset_name.trim();
        if name.is_empty() {
            return Err(DitherPolicyError::EmptyPresetName);
        }
        if self.presets.contains_key(name) {
            return Err(DitherPolicyError::DuplicatePresetName(String::from(name)));
        }
        self.presets.insert(String::from(name), policy);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&DitherNoiseShapePolicy, DitherPolicyError> {
        self.presets
            .get(name)
            .ok_or_else(|| DitherPolicyError::PresetNotFound(String::from(name)))
    }

    pub fn names(&self) -> Vec<String> {
        self.presets.keys().cloned().collect()
    }
}

pub fn format_plan_summary_zh(plan: &ResolvedDitherPlan) -> String {
    let enabled_text = if plan.dither_enabled {
        "已启用"
    } else {
        "已旁路"
    };
    format!(
        "预设：{} | 状态：{} | 目标：{} | 算法：{} | 整形：{} | 余量衰减：{:.3} dB | 指纹：{}",
        plan.preset_name,
        enabled_text,
        plan.target_depth.label_zh(),
        plan.effective_algorithm.label_zh(),
        plan.effective_shaping.label_zh(),
        plan.safety_headroom_db,
        plan.policy_fingerprint
    )
}

#[cfg(test)]
mod tests;
