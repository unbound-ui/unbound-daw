#[cfg(test)]
mod tests;

use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_IDENTIFIER_CHARS: usize = 64;
const MAX_PROFILE_TIERS: usize = 16;
const MAX_PROFILE_RULES: usize = 64;
const MAX_ACTIVE_SESSIONS: usize = 256;
const MAX_TRANSITION_HISTORY: usize = 128;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_CHANNELS: u16 = 128;
const MAX_PER_MILLE: u16 = 1_000;
const FNV_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_64: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProfileId(String);

impl ProfileId {
    pub fn new(raw: &str) -> Result<Self, ResamplerPolicyError> {
        validate_identifier("配置文件标识", raw)?;
        Ok(Self(raw.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProfileId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RuleId(String);

impl RuleId {
    pub fn new(raw: &str) -> Result<Self, ResamplerPolicyError> {
        validate_identifier("策略规则标识", raw)?;
        Ok(Self(raw.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RuleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionId(u64);

impl SessionId {
    pub fn new(raw: u64) -> Result<Self, ResamplerPolicyError> {
        if raw == 0 {
            return Err(ResamplerPolicyError::EmptyIdentifier {
                field: "会话标识"
            });
        }
        Ok(Self(raw))
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

fn validate_identifier(field: &'static str, raw: &str) -> Result<(), ResamplerPolicyError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ResamplerPolicyError::EmptyIdentifier { field });
    }
    let char_len = raw.chars().count();
    if char_len > MAX_IDENTIFIER_CHARS {
        return Err(ResamplerPolicyError::IdentifierTooLong {
            field,
            len: char_len,
            max_len: MAX_IDENTIFIER_CHARS,
        });
    }
    if raw.chars().any(char::is_control) {
        return Err(ResamplerPolicyError::InvalidThreshold {
            field,
            detail: String::from("标识不得包含控制字符"),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub enum ResamplerPolicyError {
    EmptyIdentifier {
        field: &'static str,
    },
    IdentifierTooLong {
        field: &'static str,
        len: usize,
        max_len: usize,
    },
    InvalidSampleRate {
        hz: u32,
    },
    UnsupportedConversionRatio {
        source_hz: u32,
        target_hz: u32,
        reason: String,
    },
    InvalidThreshold {
        field: &'static str,
        detail: String,
    },
    InvalidChannelCount {
        channels: u16,
    },
    InvalidCpuBudget {
        limit_per_mille: u16,
    },
    InvalidLatencyBudget {
        budget_samples: u64,
        required_samples: u64,
    },
    ProfileNotFound {
        id: ProfileId,
    },
    DuplicateRuleId {
        id: RuleId,
    },
    RuleNotFound {
        id: RuleId,
    },
    RuleLocked {
        id: RuleId,
    },
    SessionNotFound {
        id: SessionId,
    },
    DuplicateSessionId {
        id: SessionId,
    },
    IncompatiblePhaseMode {
        context: ExecutionContext,
        phase: PhaseResponseMode,
    },
    ForbiddenAlgorithmForContext {
        context: ExecutionContext,
        algorithm: ResamplerAlgorithm,
    },
    FallbackChainExhausted {
        context: ExecutionContext,
        source_hz: u32,
        target_hz: u32,
    },
    CapacityExceeded {
        kind: &'static str,
        max: usize,
    },
    PolicyConflict {
        detail: String,
    },
}

impl fmt::Display for ResamplerPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "{field}不能为空"),
            Self::IdentifierTooLong {
                field,
                len,
                max_len,
            } => write!(
                f,
                "{field}长度超出限制：当前 {len} 字符，上限 {max_len} 字符"
            ),
            Self::InvalidSampleRate { hz } => {
                write!(
                    f,
                    "无效采样率 {hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::UnsupportedConversionRatio {
                source_hz,
                target_hz,
                reason,
            } => write!(
                f,
                "不支持的采样率转换比例 {source_hz} Hz -> {target_hz} Hz：{reason}"
            ),
            Self::InvalidThreshold { field, detail } => write!(f, "参数 {field} 非法：{detail}"),
            Self::InvalidChannelCount { channels } => {
                write!(f, "声道数 {channels} 非法，允许范围为 1..={MAX_CHANNELS}")
            }
            Self::InvalidCpuBudget { limit_per_mille } => {
                write!(
                    f,
                    "CPU 预算千分比 {limit_per_mille} 非法，允许范围为 1..={MAX_PER_MILLE}"
                )
            }
            Self::InvalidLatencyBudget {
                budget_samples,
                required_samples,
            } => write!(
                f,
                "延迟预算不足：允许上限 {budget_samples} 采样，实际需要 {required_samples} 采样"
            ),
            Self::ProfileNotFound { id } => write!(f, "未找到采样率转换配置文件：{id}"),
            Self::DuplicateRuleId { id } => write!(f, "策略规则标识已存在：{id}"),
            Self::RuleNotFound { id } => write!(f, "未找到策略规则：{id}"),
            Self::RuleLocked { id } => write!(f, "策略规则已锁定，禁止修改或移除：{id}"),
            Self::SessionNotFound { id } => write!(f, "未找到重采样会话：{id}"),
            Self::DuplicateSessionId { id } => write!(f, "重采样会话标识已存在：{id}"),
            Self::IncompatiblePhaseMode { context, phase } => write!(
                f,
                "执行场景「{}」不兼容相位模式「{}」",
                context.label_zh(),
                phase.label_zh()
            ),
            Self::ForbiddenAlgorithmForContext { context, algorithm } => write!(
                f,
                "执行场景「{}」禁止使用算法「{}」",
                context.label_zh(),
                algorithm.label_zh()
            ),
            Self::FallbackChainExhausted {
                context,
                source_hz,
                target_hz,
            } => write!(
                f,
                "执行场景「{}」在 {source_hz} Hz -> {target_hz} Hz 下所有候选质量档位均未满足约束",
                context.label_zh()
            ),
            Self::CapacityExceeded { kind, max } => {
                write!(f, "{kind}数量超出容量上限：{max}")
            }
            Self::PolicyConflict { detail } => write!(f, "策略配置存在冲突：{detail}"),
        }
    }
}

impl std::error::Error for ResamplerPolicyError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StandardSampleRate {
    Hz22050,
    Hz32000,
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
    Hz352800,
    Hz384000,
    Custom(u32),
}

impl StandardSampleRate {
    pub fn from_hz(hz: u32) -> Result<Self, ResamplerPolicyError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&hz) {
            return Err(ResamplerPolicyError::InvalidSampleRate { hz });
        }
        let variant = match hz {
            22_050 => Self::Hz22050,
            32_000 => Self::Hz32000,
            44_100 => Self::Hz44100,
            48_000 => Self::Hz48000,
            88_200 => Self::Hz88200,
            96_000 => Self::Hz96000,
            176_400 => Self::Hz176400,
            192_000 => Self::Hz192000,
            352_800 => Self::Hz352800,
            384_000 => Self::Hz384000,
            other => Self::Custom(other),
        };
        Ok(variant)
    }

    pub fn hz(self) -> u32 {
        match self {
            Self::Hz22050 => 22_050,
            Self::Hz32000 => 32_000,
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
            Self::Hz352800 => 352_800,
            Self::Hz384000 => 384_000,
            Self::Custom(hz) => hz,
        }
    }

    pub fn is_base_44k1_family(self) -> bool {
        self.hz().is_multiple_of(44_100) || (self.hz() == 22_050)
    }

    pub fn is_base_48k_family(self) -> bool {
        self.hz().is_multiple_of(48_000) || (self.hz() == 32_000)
    }

    pub fn is_high_rate(self) -> bool {
        self.hz() >= 88_200
    }

    pub fn label_zh(self) -> String {
        format!("{} Hz", self.hz())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExecutionContext {
    RealtimeMonitoring,
    RealtimePlayback,
    RealtimeLivePerformance,
    BackgroundPreview,
    VarispeedScrub,
    ClipImportPreconvert,
    OfflineBounce,
    OfflineStemExport,
    OfflineMastering,
}

impl ExecutionContext {
    pub fn all() -> [Self; 9] {
        [
            Self::RealtimeMonitoring,
            Self::RealtimePlayback,
            Self::RealtimeLivePerformance,
            Self::BackgroundPreview,
            Self::VarispeedScrub,
            Self::ClipImportPreconvert,
            Self::OfflineBounce,
            Self::OfflineStemExport,
            Self::OfflineMastering,
        ]
    }

    pub fn is_realtime(self) -> bool {
        matches!(
            self,
            Self::RealtimeMonitoring
                | Self::RealtimePlayback
                | Self::RealtimeLivePerformance
                | Self::BackgroundPreview
                | Self::VarispeedScrub
        )
    }

    pub fn is_offline(self) -> bool {
        !self.is_realtime()
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RealtimeMonitoring => "实时监听",
            Self::RealtimePlayback => "实时回放",
            Self::RealtimeLivePerformance => "现场演出",
            Self::BackgroundPreview => "后台试听预览",
            Self::VarispeedScrub => "变速搓碟定位",
            Self::ClipImportPreconvert => "素材导入预转换",
            Self::OfflineBounce => "离线并轨导出",
            Self::OfflineStemExport => "离线分轨导出",
            Self::OfflineMastering => "离线母带渲染",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SrcQualityTier {
    Draft,
    Economy,
    Standard,
    High,
    Ultra,
    Mastering,
}

impl SrcQualityTier {
    pub fn all() -> [Self; 6] {
        [
            Self::Draft,
            Self::Economy,
            Self::Standard,
            Self::High,
            Self::Ultra,
            Self::Mastering,
        ]
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Draft => 0,
            Self::Economy => 1,
            Self::Standard => 2,
            Self::High => 3,
            Self::Ultra => 4,
            Self::Mastering => 5,
        }
    }

    pub fn step_down(self) -> Option<Self> {
        match self {
            Self::Draft => None,
            Self::Economy => Some(Self::Draft),
            Self::Standard => Some(Self::Economy),
            Self::High => Some(Self::Standard),
            Self::Ultra => Some(Self::High),
            Self::Mastering => Some(Self::Ultra),
        }
    }

    pub fn step_up(self) -> Option<Self> {
        match self {
            Self::Draft => Some(Self::Economy),
            Self::Economy => Some(Self::Standard),
            Self::Standard => Some(Self::High),
            Self::High => Some(Self::Ultra),
            Self::Ultra => Some(Self::Mastering),
            Self::Mastering => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Draft => "草稿级",
            Self::Economy => "节能级",
            Self::Standard => "标准级",
            Self::High => "高质量级",
            Self::Ultra => "超高精度级",
            Self::Mastering => "母带级",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhaseResponseMode {
    ZeroLatency,
    MinimumPhase,
    IntermediatePhase,
    LinearPhase,
    HybridSplitPhase,
}

impl PhaseResponseMode {
    pub fn is_causal(self) -> bool {
        matches!(self, Self::ZeroLatency | Self::MinimumPhase)
    }

    pub fn has_pre_ringing(self) -> bool {
        matches!(
            self,
            Self::IntermediatePhase | Self::LinearPhase | Self::HybridSplitPhase
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ZeroLatency => "零延迟因果相位",
            Self::MinimumPhase => "最小相位",
            Self::IntermediatePhase => "折中混合相位",
            Self::LinearPhase => "线性相位",
            Self::HybridSplitPhase => "高低频分频混合相位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResamplerAlgorithm {
    ZeroOrderHold,
    LinearInterpolation,
    CubicHermite,
    Lagrange4,
    Bspline4,
    PolyphaseSinc,
    WindowedSincKaiser,
    WindowedSincBlackmanHarris,
    FftOverlapSave,
    AdaptiveSinc,
}

impl ResamplerAlgorithm {
    pub fn is_polynomial_only(self) -> bool {
        matches!(
            self,
            Self::ZeroOrderHold
                | Self::LinearInterpolation
                | Self::CubicHermite
                | Self::Lagrange4
                | Self::Bspline4
        )
    }

    pub fn is_block_fft(self) -> bool {
        matches!(self, Self::FftOverlapSave)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ZeroOrderHold => "零阶保持",
            Self::LinearInterpolation => "线性插值",
            Self::CubicHermite => "三次埃尔米特插值",
            Self::Lagrange4 => "四点拉格朗日插值",
            Self::Bspline4 => "四阶 B 样条插值",
            Self::PolyphaseSinc => "多相 Sinc 滤波",
            Self::WindowedSincKaiser => "凯泽窗 Sinc",
            Self::WindowedSincBlackmanHarris => "布莱克曼-哈里斯窗 Sinc",
            Self::FftOverlapSave => "FFT 重叠保留卷积",
            Self::AdaptiveSinc => "自适应变比 Sinc",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WindowFunction {
    Rectangular,
    Hann,
    Hamming,
    Blackman,
    BlackmanHarris4,
    Kaiser,
}

impl WindowFunction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Rectangular => "矩形窗",
            Self::Hann => "汉宁窗",
            Self::Hamming => "汉明窗",
            Self::Blackman => "布莱克曼窗",
            Self::BlackmanHarris4 => "四项布莱克曼-哈里斯窗",
            Self::Kaiser => "凯泽窗",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AntiAliasingMode {
    Disabled,
    Relaxed,
    Balanced,
    Strict,
    Brickwall,
}

impl AntiAliasingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disabled => "关闭抗混叠",
            Self::Relaxed => "宽松抗混叠",
            Self::Balanced => "均衡抗混叠",
            Self::Strict => "严格抗混叠",
            Self::Brickwall => "砖墙抗混叠",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FilterCutoffMode {
    FixedNyquistRatio,
    PassbandPreserving,
    DynamicAdaptive,
}

impl FilterCutoffMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FixedNyquistRatio => "固定奈奎斯特比例",
            Self::PassbandPreserving => "通带保真优先",
            Self::DynamicAdaptive => "动态自适应截止",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DitherRoundingHint {
    None,
    Truncate,
    RoundNearest,
    TriangularDither,
}

impl DitherRoundingHint {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "保持浮点无舍入",
            Self::Truncate => "截断",
            Self::RoundNearest => "最近邻舍入",
            Self::TriangularDither => "三角分布抖动",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FallbackReason {
    CpuBudgetExceeded,
    LatencyBudgetExceeded,
    MemoryBudgetExceeded,
    StopbandInsufficient,
    RippleExceeded,
    PreRingingExceeded,
    PhaseNotAllowedInContext,
    AlgorithmNotAllowedInContext,
    VarispeedUnsupported,
    ThermalThrottleActive,
}

impl FallbackReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CpuBudgetExceeded => "CPU 预算超限",
            Self::LatencyBudgetExceeded => "延迟预算超限",
            Self::MemoryBudgetExceeded => "内存预算超限",
            Self::StopbandInsufficient => "阻带衰减不足",
            Self::RippleExceeded => "通带纹波超标",
            Self::PreRingingExceeded => "预振铃时长超限",
            Self::PhaseNotAllowedInContext => "当前场景禁止该相位模式",
            Self::AlgorithmNotAllowedInContext => "当前场景禁止该重采样算法",
            Self::VarispeedUnsupported => "档位不支持实时变速",
            Self::ThermalThrottleActive => "触发高负载降档保护",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransitionReason {
    InitialActivation,
    ContextSwitch,
    UserOverride,
    ThermalThrottle,
    FallbackRecovery,
    OfflineExportStart,
    OfflineExportComplete,
}

impl TransitionReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InitialActivation => "初始激活",
            Self::ContextSwitch => "执行场景切换",
            Self::UserOverride => "用户显式覆盖",
            Self::ThermalThrottle => "热负载降级",
            Self::FallbackRecovery => "负载恢复回升",
            Self::OfflineExportStart => "开始离线导出",
            Self::OfflineExportComplete => "离线导出结束恢复",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConversionRatio {
    pub source_hz: u32,
    pub target_hz: u32,
    pub numerator: u64,
    pub denominator: u64,
}

impl ConversionRatio {
    pub fn from_sample_rates(source_hz: u32, target_hz: u32) -> Result<Self, ResamplerPolicyError> {
        let _ = StandardSampleRate::from_hz(source_hz)?;
        let _ = StandardSampleRate::from_hz(target_hz)?;
        let divisor = gcd_u64(u64::from(source_hz), u64::from(target_hz));
        Ok(Self {
            source_hz,
            target_hz,
            numerator: u64::from(target_hz) / divisor,
            denominator: u64::from(source_hz) / divisor,
        })
    }

    pub fn as_f64(self) -> f64 {
        (self.target_hz as f64) / (self.source_hz as f64)
    }

    pub fn is_identity(self) -> bool {
        self.source_hz == self.target_hz
    }

    pub fn is_upsampling(self) -> bool {
        self.target_hz > self.source_hz
    }

    pub fn is_downsampling(self) -> bool {
        self.target_hz < self.source_hz
    }

    pub fn is_integer_factor(self) -> bool {
        self.numerator == 1 || self.denominator == 1
    }

    pub fn is_family_cross_rate(self) -> bool {
        if self.is_identity() {
            return false;
        }
        let src = StandardSampleRate::from_hz(self.source_hz);
        let dst = StandardSampleRate::from_hz(self.target_hz);
        match (src, dst) {
            (Ok(s), Ok(d)) => {
                (s.is_base_44k1_family() && d.is_base_48k_family())
                    || (s.is_base_48k_family() && d.is_base_44k1_family())
            }
            _ => !self.is_integer_factor(),
        }
    }

    pub fn output_frames_floor(self, input_frames: u64) -> u64 {
        let scaled = u128::from(input_frames) * u128::from(self.numerator);
        (scaled / u128::from(self.denominator)) as u64
    }

    pub fn output_frames_ceil(self, input_frames: u64) -> u64 {
        let scaled = u128::from(input_frames) * u128::from(self.numerator);
        let denom = u128::from(self.denominator);
        scaled.div_ceil(denom) as u64
    }

    pub fn input_frames_for_output(self, output_frames: u64) -> u64 {
        let scaled = u128::from(output_frames) * u128::from(self.denominator);
        let numer = u128::from(self.numerator);
        scaled.div_ceil(numer) as u64
    }

    pub fn is_within_bounds(self, min_ratio: f64, max_ratio: f64) -> bool {
        let r = self.as_f64();
        r >= min_ratio && r <= max_ratio
    }
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 { 1 } else { a }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseCharacteristics {
    pub mode: PhaseResponseMode,
    pub group_delay_samples: u64,
    pub pre_ringing_samples: u64,
    pub post_ringing_samples: u64,
    pub phase_deviation_deg: f64,
    pub is_causal: bool,
    pub transient_score_per_mille: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilterSpec {
    pub taps_per_phase: u32,
    pub polyphase_phases: u32,
    pub passband_ratio: f64,
    pub transition_band_ratio: f64,
    pub stopband_attenuation_db: f64,
    pub passband_ripple_db: f64,
    pub cutoff_mode: FilterCutoffMode,
    pub window: WindowFunction,
    pub kaiser_beta: f64,
    pub anti_aliasing: AntiAliasingMode,
}

impl FilterSpec {
    pub fn validate(&self) -> Result<(), ResamplerPolicyError> {
        if self.taps_per_phase == 0 {
            return Err(ResamplerPolicyError::InvalidThreshold {
                field: "每相抽头数",
                detail: String::from("必须大于 0"),
            });
        }
        if self.polyphase_phases == 0 {
            return Err(ResamplerPolicyError::InvalidThreshold {
                field: "多相相位槽数",
                detail: String::from("必须大于 0"),
            });
        }
        if !(0.1..=0.999).contains(&self.passband_ratio) {
            return Err(ResamplerPolicyError::InvalidThreshold {
                field: "通带比例",
                detail: String::from("必须位于 0.1..=0.999 区间"),
            });
        }
        if !(0.001..=0.5).contains(&self.transition_band_ratio) {
            return Err(ResamplerPolicyError::InvalidThreshold {
                field: "过渡带比例",
                detail: String::from("必须位于 0.001..=0.5 区间"),
            });
        }
        if self.passband_ratio + self.transition_band_ratio > 1.05 {
            return Err(ResamplerPolicyError::InvalidThreshold {
                field: "通带与过渡带之和",
                detail: String::from("超出奈奎斯特安全边界 1.05"),
            });
        }
        if !(0.0..=200.0).contains(&self.stopband_attenuation_db) {
            return Err(ResamplerPolicyError::InvalidThreshold {
                field: "阻带衰减 dB",
                detail: String::from("必须位于 0.0..=200.0 区间"),
            });
        }
        if !(0.0..=12.0).contains(&self.passband_ripple_db) {
            return Err(ResamplerPolicyError::InvalidThreshold {
                field: "通带纹波 dB",
                detail: String::from("必须位于 0.0..=12.0 区间"),
            });
        }
        if !(0.0..=20.0).contains(&self.kaiser_beta) {
            return Err(ResamplerPolicyError::InvalidThreshold {
                field: "凯泽窗 Beta 参数",
                detail: String::from("必须位于 0.0..=20.0 区间"),
            });
        }
        Ok(())
    }

    pub fn nyquist_hz(&self, ratio: ConversionRatio) -> f64 {
        let lower = ratio.source_hz.min(ratio.target_hz);
        (lower as f64) * 0.5
    }

    pub fn effective_cutoff_hz(&self, ratio: ConversionRatio) -> f64 {
        let nyquist = self.nyquist_hz(ratio);
        match self.cutoff_mode {
            FilterCutoffMode::FixedNyquistRatio => nyquist * self.passband_ratio,
            FilterCutoffMode::PassbandPreserving => {
                nyquist * (self.passband_ratio + self.transition_band_ratio * 0.25).min(0.995)
            }
            FilterCutoffMode::DynamicAdaptive => {
                let penalty = if ratio.is_downsampling() { 0.96 } else { 0.99 };
                nyquist * (self.passband_ratio * penalty).max(0.5)
            }
        }
    }

    pub fn estimated_group_delay_samples(
        &self,
        phase_mode: PhaseResponseMode,
        ratio: ConversionRatio,
    ) -> u64 {
        if ratio.is_identity() || self.taps_per_phase <= 1 {
            return 0;
        }
        let scale = if ratio.is_downsampling() {
            (ratio.source_hz as f64) / (ratio.target_hz as f64)
        } else {
            1.0
        };
        let half_taps = ((self.taps_per_phase - 1) as f64) * 0.5 * scale;
        let factor = match phase_mode {
            PhaseResponseMode::ZeroLatency => 0.05,
            PhaseResponseMode::MinimumPhase => 0.18,
            PhaseResponseMode::IntermediatePhase => 0.55,
            PhaseResponseMode::HybridSplitPhase => 0.72,
            PhaseResponseMode::LinearPhase => 1.0,
        };
        let raw = (half_taps * factor).ceil();
        if raw <= 0.0 { 0 } else { raw as u64 }
    }

    pub fn estimated_pre_ringing_samples(
        &self,
        phase_mode: PhaseResponseMode,
        ratio: ConversionRatio,
    ) -> u64 {
        if ratio.is_identity() || self.taps_per_phase <= 2 {
            return 0;
        }
        let delay = self.estimated_group_delay_samples(phase_mode, ratio);
        match phase_mode {
            PhaseResponseMode::ZeroLatency | PhaseResponseMode::MinimumPhase => 0,
            PhaseResponseMode::IntermediatePhase => delay / 3,
            PhaseResponseMode::HybridSplitPhase => delay / 2,
            PhaseResponseMode::LinearPhase => delay,
        }
    }

    pub fn estimated_post_ringing_samples(
        &self,
        phase_mode: PhaseResponseMode,
        ratio: ConversionRatio,
    ) -> u64 {
        if ratio.is_identity() || self.taps_per_phase <= 2 {
            return 0;
        }
        let base = u64::from(self.taps_per_phase) / 2;
        match phase_mode {
            PhaseResponseMode::ZeroLatency => base / 4,
            PhaseResponseMode::MinimumPhase => base + base / 2,
            PhaseResponseMode::IntermediatePhase => base + base / 4,
            PhaseResponseMode::HybridSplitPhase => base + base / 6,
            PhaseResponseMode::LinearPhase => base,
        }
    }

    pub fn is_transparent_for_mastering(&self) -> bool {
        self.stopband_attenuation_db >= 130.0
            && self.passband_ripple_db <= 0.005
            && self.passband_ratio >= 0.90
            && self.anti_aliasing == AntiAliasingMode::Brickwall
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QualityTierSpec {
    pub tier: SrcQualityTier,
    pub algorithm: ResamplerAlgorithm,
    pub default_phase: PhaseResponseMode,
    pub filter: FilterSpec,
    pub cpu_cost_per_mille_stereo_48k: u16,
    pub memory_kib_per_channel: u32,
    pub supports_varispeed: bool,
    pub supports_arbitrary_ratio: bool,
    pub dither_hint: DitherRoundingHint,
}

impl QualityTierSpec {
    pub fn validate(&self) -> Result<(), ResamplerPolicyError> {
        self.filter.validate()?;
        if self.cpu_cost_per_mille_stereo_48k == 0
            || self.cpu_cost_per_mille_stereo_48k > MAX_PER_MILLE
        {
            return Err(ResamplerPolicyError::InvalidCpuBudget {
                limit_per_mille: self.cpu_cost_per_mille_stereo_48k,
            });
        }
        if self.memory_kib_per_channel == 0 {
            return Err(ResamplerPolicyError::InvalidThreshold {
                field: "每声道内存占用 KiB",
                detail: String::from("必须大于 0"),
            });
        }
        Ok(())
    }

    pub fn estimate_cpu_per_mille(&self, ratio: ConversionRatio, channels: u16) -> u16 {
        let ch_scale = (f64::from(channels) / 2.0).max(0.5);
        let max_rate = ratio.source_hz.max(ratio.target_hz) as f64;
        let rate_scale = (max_rate / 48_000.0).max(0.5);
        let ratio_penalty = if ratio.is_family_cross_rate() {
            1.15
        } else {
            1.0
        };
        let raw =
            (f64::from(self.cpu_cost_per_mille_stereo_48k) * ch_scale * rate_scale * ratio_penalty)
                .ceil();
        raw.clamp(1.0, f64::from(MAX_PER_MILLE)) as u16
    }

    pub fn estimate_memory_kib(&self, channels: u16, ratio: ConversionRatio) -> u32 {
        let ratio_factor = if ratio.is_downsampling() { 2 } else { 1 };
        let phases_extra = if self.filter.polyphase_phases > 512 {
            16
        } else {
            0
        };
        self.memory_kib_per_channel
            .saturating_mul(u32::from(channels))
            .saturating_mul(ratio_factor)
            .saturating_add(phases_extra)
    }

    pub fn evaluate_phase_characteristics(
        &self,
        phase_mode: PhaseResponseMode,
        ratio: ConversionRatio,
    ) -> PhaseCharacteristics {
        let group_delay = self.filter.estimated_group_delay_samples(phase_mode, ratio);
        let pre_ring = self.filter.estimated_pre_ringing_samples(phase_mode, ratio);
        let post_ring = self
            .filter
            .estimated_post_ringing_samples(phase_mode, ratio);
        let (phase_dev, transient_score) = match phase_mode {
            PhaseResponseMode::ZeroLatency => (45.0, 960),
            PhaseResponseMode::MinimumPhase => (28.0, 920),
            PhaseResponseMode::IntermediatePhase => (10.0, 860),
            PhaseResponseMode::HybridSplitPhase => (4.5, 900),
            PhaseResponseMode::LinearPhase => (0.0, 820),
        };
        PhaseCharacteristics {
            mode: phase_mode,
            group_delay_samples: group_delay,
            pre_ringing_samples: pre_ring,
            post_ringing_samples: post_ring,
            phase_deviation_deg: phase_dev,
            is_causal: phase_mode.is_causal(),
            transient_score_per_mille: transient_score,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContextBudget {
    pub max_latency_samples: u64,
    pub max_cpu_per_mille: u16,
    pub max_memory_kib: u32,
    pub min_stopband_attenuation_db: f64,
    pub max_passband_ripple_db: f64,
    pub max_pre_ringing_ms: f64,
    pub allow_linear_phase: bool,
    pub allow_fft_overlap: bool,
    pub require_varispeed: bool,
    pub require_causal_phase: bool,
}

impl ContextBudget {
    pub fn validate(&self) -> Result<(), ResamplerPolicyError> {
        if self.max_cpu_per_mille == 0 || self.max_cpu_per_mille > MAX_PER_MILLE {
            return Err(ResamplerPolicyError::InvalidCpuBudget {
                limit_per_mille: self.max_cpu_per_mille,
            });
        }
        if self.max_memory_kib == 0 {
            return Err(ResamplerPolicyError::InvalidThreshold {
                field: "内存预算 KiB",
                detail: String::from("必须大于 0"),
            });
        }
        if !(0.0..=200.0).contains(&self.min_stopband_attenuation_db) {
            return Err(ResamplerPolicyError::InvalidThreshold {
                field: "最低阻带衰减 dB",
                detail: String::from("必须位于 0.0..=200.0 区间"),
            });
        }
        if !(0.0..=12.0).contains(&self.max_passband_ripple_db) {
            return Err(ResamplerPolicyError::InvalidThreshold {
                field: "最大通带纹波 dB",
                detail: String::from("必须位于 0.0..=12.0 区间"),
            });
        }
        if self.max_pre_ringing_ms < 0.0 || self.max_pre_ringing_ms > 500.0 {
            return Err(ResamplerPolicyError::InvalidThreshold {
                field: "最大预振铃 ms",
                detail: String::from("必须位于 0.0..=500.0 区间"),
            });
        }
        Ok(())
    }

    pub fn default_for_context(context: ExecutionContext) -> Self {
        match context {
            ExecutionContext::RealtimeMonitoring => Self {
                max_latency_samples: 32,
                max_cpu_per_mille: 120,
                max_memory_kib: 1_024,
                min_stopband_attenuation_db: 72.0,
                max_passband_ripple_db: 0.2,
                max_pre_ringing_ms: 0.0,
                allow_linear_phase: false,
                allow_fft_overlap: false,
                require_varispeed: false,
                require_causal_phase: true,
            },
            ExecutionContext::RealtimeLivePerformance => Self {
                max_latency_samples: 64,
                max_cpu_per_mille: 150,
                max_memory_kib: 2_048,
                min_stopband_attenuation_db: 80.0,
                max_passband_ripple_db: 0.1,
                max_pre_ringing_ms: 0.0,
                allow_linear_phase: false,
                allow_fft_overlap: false,
                require_varispeed: false,
                require_causal_phase: true,
            },
            ExecutionContext::RealtimePlayback => Self {
                max_latency_samples: 256,
                max_cpu_per_mille: 220,
                max_memory_kib: 4_096,
                min_stopband_attenuation_db: 90.0,
                max_passband_ripple_db: 0.05,
                max_pre_ringing_ms: 2.0,
                allow_linear_phase: false,
                allow_fft_overlap: false,
                require_varispeed: true,
                require_causal_phase: false,
            },
            ExecutionContext::BackgroundPreview => Self {
                max_latency_samples: 512,
                max_cpu_per_mille: 180,
                max_memory_kib: 2_048,
                min_stopband_attenuation_db: 80.0,
                max_passband_ripple_db: 0.1,
                max_pre_ringing_ms: 4.0,
                allow_linear_phase: false,
                allow_fft_overlap: false,
                require_varispeed: false,
                require_causal_phase: false,
            },
            ExecutionContext::VarispeedScrub => Self {
                max_latency_samples: 64,
                max_cpu_per_mille: 140,
                max_memory_kib: 1_024,
                min_stopband_attenuation_db: 50.0,
                max_passband_ripple_db: 0.5,
                max_pre_ringing_ms: 0.0,
                allow_linear_phase: false,
                allow_fft_overlap: false,
                require_varispeed: true,
                require_causal_phase: true,
            },
            ExecutionContext::ClipImportPreconvert => Self {
                max_latency_samples: 4_096,
                max_cpu_per_mille: 600,
                max_memory_kib: 32_768,
                min_stopband_attenuation_db: 110.0,
                max_passband_ripple_db: 0.02,
                max_pre_ringing_ms: 40.0,
                allow_linear_phase: true,
                allow_fft_overlap: true,
                require_varispeed: false,
                require_causal_phase: false,
            },
            ExecutionContext::OfflineBounce => Self {
                max_latency_samples: 8_192,
                max_cpu_per_mille: 850,
                max_memory_kib: 65_536,
                min_stopband_attenuation_db: 120.0,
                max_passband_ripple_db: 0.01,
                max_pre_ringing_ms: 80.0,
                allow_linear_phase: true,
                allow_fft_overlap: true,
                require_varispeed: false,
                require_causal_phase: false,
            },
            ExecutionContext::OfflineStemExport => Self {
                max_latency_samples: 8_192,
                max_cpu_per_mille: 900,
                max_memory_kib: 65_536,
                min_stopband_attenuation_db: 120.0,
                max_passband_ripple_db: 0.01,
                max_pre_ringing_ms: 80.0,
                allow_linear_phase: true,
                allow_fft_overlap: true,
                require_varispeed: false,
                require_causal_phase: false,
            },
            ExecutionContext::OfflineMastering => Self {
                max_latency_samples: 32_768,
                max_cpu_per_mille: 1_000,
                max_memory_kib: 131_072,
                min_stopband_attenuation_db: 130.0,
                max_passband_ripple_db: 0.005,
                max_pre_ringing_ms: 150.0,
                allow_linear_phase: true,
                allow_fft_overlap: true,
                require_varispeed: false,
                require_causal_phase: false,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContextPolicyRule {
    pub id: RuleId,
    pub context: ExecutionContext,
    pub preferred_tier: SrcQualityTier,
    pub preferred_phase: PhaseResponseMode,
    pub fallback_tiers: Vec<SrcQualityTier>,
    pub fallback_phases: Vec<PhaseResponseMode>,
    pub budget: ContextBudget,
    pub locked: bool,
    pub priority: i32,
}

impl ContextPolicyRule {
    pub fn validate(&self) -> Result<(), ResamplerPolicyError> {
        self.budget.validate()?;
        if self.budget.require_causal_phase && !self.preferred_phase.is_causal() {
            return Err(ResamplerPolicyError::IncompatiblePhaseMode {
                context: self.context,
                phase: self.preferred_phase,
            });
        }
        if !self.budget.allow_linear_phase && self.preferred_phase == PhaseResponseMode::LinearPhase
        {
            return Err(ResamplerPolicyError::IncompatiblePhaseMode {
                context: self.context,
                phase: self.preferred_phase,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolutionRequest {
    pub context: ExecutionContext,
    pub source_hz: u32,
    pub target_hz: u32,
    pub channels: u16,
    pub current_cpu_load_per_mille: u16,
    pub requested_tier: Option<SrcQualityTier>,
    pub requested_phase: Option<PhaseResponseMode>,
    pub require_varispeed: bool,
    pub latency_override_samples: Option<u64>,
}

impl ResolutionRequest {
    pub fn new(context: ExecutionContext, source_hz: u32, target_hz: u32, channels: u16) -> Self {
        Self {
            context,
            source_hz,
            target_hz,
            channels,
            current_cpu_load_per_mille: 0,
            requested_tier: None,
            requested_phase: None,
            require_varispeed: false,
            latency_override_samples: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecisionTraceStep {
    pub tier: SrcQualityTier,
    pub phase: PhaseResponseMode,
    pub accepted: bool,
    pub rejection_reason: Option<FallbackReason>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolutionDecision {
    pub context: ExecutionContext,
    pub ratio: ConversionRatio,
    pub channels: u16,
    pub bypassed: bool,
    pub selected_tier: SrcQualityTier,
    pub selected_algorithm: ResamplerAlgorithm,
    pub phase: PhaseCharacteristics,
    pub estimated_cpu_per_mille: u16,
    pub estimated_memory_kib: u32,
    pub effective_cutoff_hz: f64,
    pub latency_ms: f64,
    pub dither_hint: DitherRoundingHint,
    pub cross_family_boosted: bool,
    pub thermally_throttled: bool,
    pub downgraded: bool,
    pub fallback_reason: Option<FallbackReason>,
    pub rule_id: Option<RuleId>,
    pub trace: Vec<DecisionTraceStep>,
}

impl ResolutionDecision {
    pub fn summary_zh(&self) -> String {
        if self.bypassed {
            return format!(
                "场景「{}」{} Hz -> {} Hz（1:1 直通旁路，0 延迟）",
                self.context.label_zh(),
                self.ratio.source_hz,
                self.ratio.target_hz
            );
        }
        format!(
            "场景「{}」选用「{}」/「{}」/「{}」，延迟 {} 采样（{:.2} ms），预计 CPU {}‰，内存 {} KiB",
            self.context.label_zh(),
            self.selected_tier.label_zh(),
            self.selected_algorithm.label_zh(),
            self.phase.mode.label_zh(),
            self.phase.group_delay_samples,
            self.latency_ms,
            self.estimated_cpu_per_mille,
            self.estimated_memory_kib
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyAuditFinding {
    pub severity_zh: &'static str,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyAuditReport {
    pub profile_id: ProfileId,
    pub covered_contexts: BTreeSet<ExecutionContext>,
    pub missing_contexts: BTreeSet<ExecutionContext>,
    pub total_tiers: usize,
    pub total_rules: usize,
    pub findings: Vec<PolicyAuditFinding>,
}

impl PolicyAuditReport {
    pub fn is_healthy(&self) -> bool {
        self.missing_contexts.is_empty()
            && self.findings.iter().all(|item| item.severity_zh != "严重")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResamplerPolicyProfile {
    pub id: ProfileId,
    pub name: String,
    pub tiers: BTreeMap<SrcQualityTier, QualityTierSpec>,
    pub rules: BTreeMap<RuleId, ContextPolicyRule>,
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub max_channels: u16,
    pub allow_identity_bypass: bool,
    pub cross_family_quality_boost: bool,
    pub thermal_throttle_threshold_per_mille: u16,
}

impl ResamplerPolicyProfile {
    pub fn new(id: ProfileId, name: &str) -> Result<Self, ResamplerPolicyError> {
        validate_identifier("配置文件名称", name)?;
        Ok(Self {
            id,
            name: name.to_string(),
            tiers: BTreeMap::new(),
            rules: BTreeMap::new(),
            min_ratio: 0.0625,
            max_ratio: 16.0,
            max_channels: 64,
            allow_identity_bypass: true,
            cross_family_quality_boost: true,
            thermal_throttle_threshold_per_mille: 750,
        })
    }

    pub fn default_studio_profile() -> Result<Self, ResamplerPolicyError> {
        let mut profile = Self::new(ProfileId::new("studio-default")?, "工作室默认重采样策略")?;
        for spec in built_in_tier_specs() {
            profile.register_tier(spec)?;
        }
        for rule in built_in_context_rules()? {
            profile.register_rule(rule)?;
        }
        Ok(profile)
    }

    pub fn default_low_latency_profile() -> Result<Self, ResamplerPolicyError> {
        let mut profile = Self::default_studio_profile()?;
        profile.id = ProfileId::new("low-latency-live")?;
        profile.name = String::from("现场低延迟优先策略");
        profile.thermal_throttle_threshold_per_mille = 600;
        profile.cross_family_quality_boost = false;
        let pb_rule_id = RuleId::new("rule-realtime-playback")?;
        if let Some(rule) = profile.rules.get_mut(&pb_rule_id) {
            rule.preferred_tier = SrcQualityTier::Economy;
            rule.preferred_phase = PhaseResponseMode::ZeroLatency;
            rule.budget.max_latency_samples = 64;
            rule.budget.require_causal_phase = true;
            rule.budget.max_cpu_per_mille = 120;
            rule.budget.min_stopband_attenuation_db = 55.0;
            rule.budget.max_passband_ripple_db = 0.3;
        }
        Ok(profile)
    }

    pub fn default_archival_mastering_profile() -> Result<Self, ResamplerPolicyError> {
        let mut profile = Self::default_studio_profile()?;
        profile.id = ProfileId::new("archival-mastering")?;
        profile.name = String::from("母带归档极限精度策略");
        profile.thermal_throttle_threshold_per_mille = 950;
        profile.allow_identity_bypass = true;
        let bounce_id = RuleId::new("rule-offline-bounce")?;
        if let Some(rule) = profile.rules.get_mut(&bounce_id) {
            rule.preferred_tier = SrcQualityTier::Mastering;
            rule.preferred_phase = PhaseResponseMode::LinearPhase;
        }
        Ok(profile)
    }

    pub fn register_tier(&mut self, spec: QualityTierSpec) -> Result<(), ResamplerPolicyError> {
        spec.validate()?;
        if !self.tiers.contains_key(&spec.tier) && self.tiers.len() >= MAX_PROFILE_TIERS {
            return Err(ResamplerPolicyError::CapacityExceeded {
                kind: "质量档位",
                max: MAX_PROFILE_TIERS,
            });
        }
        self.tiers.insert(spec.tier, spec);
        Ok(())
    }

    pub fn register_rule(&mut self, rule: ContextPolicyRule) -> Result<(), ResamplerPolicyError> {
        rule.validate()?;
        if self.rules.contains_key(&rule.id) {
            return Err(ResamplerPolicyError::DuplicateRuleId {
                id: rule.id.clone(),
            });
        }
        if self.rules.len() >= MAX_PROFILE_RULES {
            return Err(ResamplerPolicyError::CapacityExceeded {
                kind: "策略规则",
                max: MAX_PROFILE_RULES,
            });
        }
        self.rules.insert(rule.id.clone(), rule);
        Ok(())
    }

    pub fn remove_rule(&mut self, id: &RuleId) -> Result<ContextPolicyRule, ResamplerPolicyError> {
        let existing = self
            .rules
            .get(id)
            .ok_or_else(|| ResamplerPolicyError::RuleNotFound { id: id.clone() })?;
        if existing.locked {
            return Err(ResamplerPolicyError::RuleLocked { id: id.clone() });
        }
        self.rules
            .remove(id)
            .ok_or_else(|| ResamplerPolicyError::RuleNotFound { id: id.clone() })
    }

    pub fn set_rule_locked(
        &mut self,
        id: &RuleId,
        locked: bool,
    ) -> Result<(), ResamplerPolicyError> {
        let rule = self
            .rules
            .get_mut(id)
            .ok_or_else(|| ResamplerPolicyError::RuleNotFound { id: id.clone() })?;
        rule.locked = locked;
        Ok(())
    }

    pub fn find_rule_for_context(&self, context: ExecutionContext) -> Option<&ContextPolicyRule> {
        self.rules
            .values()
            .filter(|rule| rule.context == context)
            .max_by(|a, b| a.priority.cmp(&b.priority).then_with(|| a.id.cmp(&b.id)))
    }

    pub fn resolve(
        &self,
        request: &ResolutionRequest,
    ) -> Result<ResolutionDecision, ResamplerPolicyError> {
        let ratio = ConversionRatio::from_sample_rates(request.source_hz, request.target_hz)?;
        if request.channels == 0 || request.channels > self.max_channels {
            return Err(ResamplerPolicyError::InvalidChannelCount {
                channels: request.channels,
            });
        }
        if !ratio.is_within_bounds(self.min_ratio, self.max_ratio) {
            return Err(ResamplerPolicyError::UnsupportedConversionRatio {
                source_hz: request.source_hz,
                target_hz: request.target_hz,
                reason: format!(
                    "转换比例 {:.4} 超出允许范围 {:.4}..={:.4}",
                    ratio.as_f64(),
                    self.min_ratio,
                    self.max_ratio
                ),
            });
        }
        if self.allow_identity_bypass && ratio.is_identity() && !request.require_varispeed {
            let bypass_tier = request.requested_tier.unwrap_or(SrcQualityTier::Standard);
            return Ok(ResolutionDecision {
                context: request.context,
                ratio,
                channels: request.channels,
                bypassed: true,
                selected_tier: bypass_tier,
                selected_algorithm: ResamplerAlgorithm::LinearInterpolation,
                phase: PhaseCharacteristics {
                    mode: PhaseResponseMode::ZeroLatency,
                    group_delay_samples: 0,
                    pre_ringing_samples: 0,
                    post_ringing_samples: 0,
                    phase_deviation_deg: 0.0,
                    is_causal: true,
                    transient_score_per_mille: 1_000,
                },
                estimated_cpu_per_mille: 0,
                estimated_memory_kib: 0,
                effective_cutoff_hz: (request.source_hz as f64) * 0.5,
                latency_ms: 0.0,
                dither_hint: DitherRoundingHint::None,
                cross_family_boosted: false,
                thermally_throttled: false,
                downgraded: false,
                fallback_reason: None,
                rule_id: self
                    .find_rule_for_context(request.context)
                    .map(|r| r.id.clone()),
                trace: vec![DecisionTraceStep {
                    tier: bypass_tier,
                    phase: PhaseResponseMode::ZeroLatency,
                    accepted: true,
                    rejection_reason: None,
                    detail_zh: String::from("采样率相同且未启用变速，执行 1:1 直通旁路"),
                }],
            });
        }

        let rule = self.find_rule_for_context(request.context);
        let fallback_budget = ContextBudget::default_for_context(request.context);
        let budget = rule.map_or(&fallback_budget, |r| &r.budget);
        let max_latency_samples = request
            .latency_override_samples
            .unwrap_or(budget.max_latency_samples);
        let need_varispeed = request.require_varispeed || budget.require_varispeed;

        let mut base_tier = request
            .requested_tier
            .or_else(|| rule.map(|r| r.preferred_tier))
            .unwrap_or(SrcQualityTier::Standard);
        let base_phase = request
            .requested_phase
            .or_else(|| rule.map(|r| r.preferred_phase))
            .unwrap_or(PhaseResponseMode::MinimumPhase);

        let mut cross_family_boosted = false;
        if self.cross_family_quality_boost
            && request.requested_tier.is_none()
            && ratio.is_family_cross_rate()
            && request.context.is_offline()
            && let Some(boosted) = base_tier.step_up()
            && self.tiers.contains_key(&boosted)
        {
            base_tier = boosted;
            cross_family_boosted = true;
        }

        let thermally_throttled = request.context.is_realtime()
            && request.current_cpu_load_per_mille >= self.thermal_throttle_threshold_per_mille;
        let effective_tier = if thermally_throttled {
            base_tier.step_down().unwrap_or(base_tier)
        } else {
            base_tier
        };

        let mut candidate_tiers = Vec::new();
        candidate_tiers.push(effective_tier);
        if let Some(r) = rule {
            for &t in &r.fallback_tiers {
                if !candidate_tiers.contains(&t) {
                    candidate_tiers.push(t);
                }
            }
        }
        let mut cursor = effective_tier;
        while let Some(lower) = cursor.step_down() {
            if !candidate_tiers.contains(&lower) {
                candidate_tiers.push(lower);
            }
            cursor = lower;
        }

        let mut candidate_phases = Vec::new();
        candidate_phases.push(base_phase);
        if let Some(r) = rule {
            for &p in &r.fallback_phases {
                if !candidate_phases.contains(&p) {
                    candidate_phases.push(p);
                }
            }
        }
        for p in [
            PhaseResponseMode::MinimumPhase,
            PhaseResponseMode::ZeroLatency,
            PhaseResponseMode::IntermediatePhase,
            PhaseResponseMode::LinearPhase,
        ] {
            if !candidate_phases.contains(&p) {
                candidate_phases.push(p);
            }
        }

        let mut trace = Vec::new();
        let mut first_rejection: Option<FallbackReason> = if thermally_throttled {
            Some(FallbackReason::ThermalThrottleActive)
        } else {
            None
        };

        for tier in candidate_tiers {
            let Some(spec) = self.tiers.get(&tier) else {
                continue;
            };
            for &phase_mode in &candidate_phases {
                let eval = evaluate_candidate(
                    spec,
                    phase_mode,
                    budget,
                    ratio,
                    request.channels,
                    max_latency_samples,
                    need_varispeed,
                );
                match eval {
                    Ok((phase_chars, cpu, mem_kib, latency_ms, cutoff_hz)) => {
                        trace.push(DecisionTraceStep {
                            tier,
                            phase: phase_mode,
                            accepted: true,
                            rejection_reason: None,
                            detail_zh: String::from("满足全部延迟、CPU、内存与声学指标约束"),
                        });
                        let downgraded = tier.rank() < base_tier.rank()
                            || (phase_mode != base_phase && request.requested_phase.is_some())
                            || thermally_throttled;
                        return Ok(ResolutionDecision {
                            context: request.context,
                            ratio,
                            channels: request.channels,
                            bypassed: false,
                            selected_tier: tier,
                            selected_algorithm: spec.algorithm,
                            phase: phase_chars,
                            estimated_cpu_per_mille: cpu,
                            estimated_memory_kib: mem_kib,
                            effective_cutoff_hz: cutoff_hz,
                            latency_ms,
                            dither_hint: spec.dither_hint,
                            cross_family_boosted,
                            thermally_throttled,
                            downgraded,
                            fallback_reason: if downgraded { first_rejection } else { None },
                            rule_id: rule.map(|r| r.id.clone()),
                            trace,
                        });
                    }
                    Err((reason, detail_zh)) => {
                        if first_rejection.is_none() {
                            first_rejection = Some(reason);
                        }
                        trace.push(DecisionTraceStep {
                            tier,
                            phase: phase_mode,
                            accepted: false,
                            rejection_reason: Some(reason),
                            detail_zh,
                        });
                    }
                }
            }
        }

        Err(ResamplerPolicyError::FallbackChainExhausted {
            context: request.context,
            source_hz: request.source_hz,
            target_hz: request.target_hz,
        })
    }

    pub fn audit_profile(&self) -> PolicyAuditReport {
        let mut covered = BTreeSet::new();
        let mut missing = BTreeSet::new();
        let mut findings = Vec::new();

        for rule in self.rules.values() {
            covered.insert(rule.context);
            if rule.context.is_realtime() && rule.budget.allow_linear_phase {
                findings.push(PolicyAuditFinding {
                    severity_zh: "警告",
                    message_zh: format!(
                        "实时场景「{}」规则「{}」允许线性相位，可能引入可察觉预振铃或延迟",
                        rule.context.label_zh(),
                        rule.id
                    ),
                });
            }
            if !self.tiers.contains_key(&rule.preferred_tier) {
                findings.push(PolicyAuditFinding {
                    severity_zh: "严重",
                    message_zh: format!(
                        "规则「{}」首选档位「{}」未在配置文件中定义",
                        rule.id,
                        rule.preferred_tier.label_zh()
                    ),
                });
            }
        }

        for context in ExecutionContext::all() {
            if !covered.contains(&context) {
                missing.insert(context);
                findings.push(PolicyAuditFinding {
                    severity_zh: "严重",
                    message_zh: format!("缺少执行场景「{}」的默认策略规则", context.label_zh()),
                });
            }
        }

        let ordered_tiers: Vec<&QualityTierSpec> = SrcQualityTier::all()
            .into_iter()
            .filter_map(|t| self.tiers.get(&t))
            .collect();
        for pair in ordered_tiers.windows(2) {
            let low = pair[0];
            let high = pair[1];
            if high.filter.stopband_attenuation_db < low.filter.stopband_attenuation_db {
                findings.push(PolicyAuditFinding {
                    severity_zh: "警告",
                    message_zh: format!(
                        "档位阻带衰减非单调递增：「{}」({:.1} dB) 低于「{}」({:.1} dB)",
                        high.tier.label_zh(),
                        high.filter.stopband_attenuation_db,
                        low.tier.label_zh(),
                        low.filter.stopband_attenuation_db
                    ),
                });
            }
        }

        PolicyAuditReport {
            profile_id: self.id.clone(),
            covered_contexts: covered,
            missing_contexts: missing,
            total_tiers: self.tiers.len(),
            total_rules: self.rules.len(),
            findings,
        }
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS_64;
        hash_bytes(&mut hash, self.id.as_str().as_bytes());
        hash_bytes(&mut hash, self.name.as_bytes());
        hash_bytes(&mut hash, &self.max_channels.to_le_bytes());
        hash_bytes(&mut hash, &[u8::from(self.allow_identity_bypass)]);
        hash_bytes(&mut hash, &[u8::from(self.cross_family_quality_boost)]);
        hash_bytes(
            &mut hash,
            &self.thermal_throttle_threshold_per_mille.to_le_bytes(),
        );
        for (tier, spec) in &self.tiers {
            hash_bytes(&mut hash, &[tier.rank()]);
            hash_bytes(&mut hash, &spec.filter.taps_per_phase.to_le_bytes());
            hash_bytes(&mut hash, &spec.filter.polyphase_phases.to_le_bytes());
            hash_bytes(
                &mut hash,
                &spec.filter.stopband_attenuation_db.to_bits().to_le_bytes(),
            );
            hash_bytes(&mut hash, &spec.cpu_cost_per_mille_stereo_48k.to_le_bytes());
        }
        for (rule_id, rule) in &self.rules {
            hash_bytes(&mut hash, rule_id.as_str().as_bytes());
            hash_bytes(&mut hash, &[rule.preferred_tier.rank()]);
            hash_bytes(&mut hash, &rule.priority.to_le_bytes());
            hash_bytes(&mut hash, &[u8::from(rule.locked)]);
        }
        hash
    }
}

fn evaluate_candidate(
    spec: &QualityTierSpec,
    phase_mode: PhaseResponseMode,
    budget: &ContextBudget,
    ratio: ConversionRatio,
    channels: u16,
    max_latency_samples: u64,
    need_varispeed: bool,
) -> Result<(PhaseCharacteristics, u16, u32, f64, f64), (FallbackReason, String)> {
    if budget.require_causal_phase && !phase_mode.is_causal() {
        return Err((
            FallbackReason::PhaseNotAllowedInContext,
            format!("当前场景要求因果相位，拒绝「{}」", phase_mode.label_zh()),
        ));
    }
    if !budget.allow_linear_phase && phase_mode == PhaseResponseMode::LinearPhase {
        return Err((
            FallbackReason::PhaseNotAllowedInContext,
            String::from("当前场景禁止线性相位模式"),
        ));
    }
    if !budget.allow_fft_overlap && spec.algorithm.is_block_fft() {
        return Err((
            FallbackReason::AlgorithmNotAllowedInContext,
            String::from("当前场景禁止 FFT 分块重叠保留算法"),
        ));
    }
    if need_varispeed && !spec.supports_varispeed {
        return Err((
            FallbackReason::VarispeedUnsupported,
            format!("档位「{}」不支持实时变速", spec.tier.label_zh()),
        ));
    }
    if spec.filter.stopband_attenuation_db < budget.min_stopband_attenuation_db {
        return Err((
            FallbackReason::StopbandInsufficient,
            format!(
                "阻带衰减 {:.1} dB 低于要求 {:.1} dB",
                spec.filter.stopband_attenuation_db, budget.min_stopband_attenuation_db
            ),
        ));
    }
    if spec.filter.passband_ripple_db > budget.max_passband_ripple_db {
        return Err((
            FallbackReason::RippleExceeded,
            format!(
                "通带纹波 {:.4} dB 高于上限 {:.4} dB",
                spec.filter.passband_ripple_db, budget.max_passband_ripple_db
            ),
        ));
    }
    let phase_chars = spec.evaluate_phase_characteristics(phase_mode, ratio);
    if phase_chars.group_delay_samples > max_latency_samples {
        return Err((
            FallbackReason::LatencyBudgetExceeded,
            format!(
                "群延迟 {} 采样超出预算 {} 采样",
                phase_chars.group_delay_samples, max_latency_samples
            ),
        ));
    }
    let pre_ring_ms = (phase_chars.pre_ringing_samples as f64) * 1_000.0 / (ratio.target_hz as f64);
    if pre_ring_ms > budget.max_pre_ringing_ms {
        return Err((
            FallbackReason::PreRingingExceeded,
            format!(
                "预振铃 {:.2} ms 超出上限 {:.2} ms",
                pre_ring_ms, budget.max_pre_ringing_ms
            ),
        ));
    }
    let cpu = spec.estimate_cpu_per_mille(ratio, channels);
    if cpu > budget.max_cpu_per_mille {
        return Err((
            FallbackReason::CpuBudgetExceeded,
            format!("预计 CPU {}‰ 超出预算 {}‰", cpu, budget.max_cpu_per_mille),
        ));
    }
    let mem_kib = spec.estimate_memory_kib(channels, ratio);
    if mem_kib > budget.max_memory_kib {
        return Err((
            FallbackReason::MemoryBudgetExceeded,
            format!(
                "预计内存 {mem_kib} KiB 超出预算 {} KiB",
                budget.max_memory_kib
            ),
        ));
    }
    let latency_ms = (phase_chars.group_delay_samples as f64) * 1_000.0 / (ratio.target_hz as f64);
    let cutoff_hz = spec.filter.effective_cutoff_hz(ratio);
    Ok((phase_chars, cpu, mem_kib, latency_ms, cutoff_hz))
}

fn hash_bytes(state: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV_PRIME_64);
    }
}

fn built_in_tier_specs() -> [QualityTierSpec; 6] {
    [
        QualityTierSpec {
            tier: SrcQualityTier::Draft,
            algorithm: ResamplerAlgorithm::LinearInterpolation,
            default_phase: PhaseResponseMode::ZeroLatency,
            filter: FilterSpec {
                taps_per_phase: 2,
                polyphase_phases: 1,
                passband_ratio: 0.70,
                transition_band_ratio: 0.30,
                stopband_attenuation_db: 36.0,
                passband_ripple_db: 0.8,
                cutoff_mode: FilterCutoffMode::FixedNyquistRatio,
                window: WindowFunction::Rectangular,
                kaiser_beta: 0.0,
                anti_aliasing: AntiAliasingMode::Disabled,
            },
            cpu_cost_per_mille_stereo_48k: 4,
            memory_kib_per_channel: 4,
            supports_varispeed: true,
            supports_arbitrary_ratio: true,
            dither_hint: DitherRoundingHint::None,
        },
        QualityTierSpec {
            tier: SrcQualityTier::Economy,
            algorithm: ResamplerAlgorithm::CubicHermite,
            default_phase: PhaseResponseMode::ZeroLatency,
            filter: FilterSpec {
                taps_per_phase: 4,
                polyphase_phases: 64,
                passband_ratio: 0.78,
                transition_band_ratio: 0.22,
                stopband_attenuation_db: 60.0,
                passband_ripple_db: 0.25,
                cutoff_mode: FilterCutoffMode::FixedNyquistRatio,
                window: WindowFunction::Hann,
                kaiser_beta: 4.5,
                anti_aliasing: AntiAliasingMode::Relaxed,
            },
            cpu_cost_per_mille_stereo_48k: 12,
            memory_kib_per_channel: 16,
            supports_varispeed: true,
            supports_arbitrary_ratio: true,
            dither_hint: DitherRoundingHint::None,
        },
        QualityTierSpec {
            tier: SrcQualityTier::Standard,
            algorithm: ResamplerAlgorithm::PolyphaseSinc,
            default_phase: PhaseResponseMode::MinimumPhase,
            filter: FilterSpec {
                taps_per_phase: 32,
                polyphase_phases: 256,
                passband_ratio: 0.86,
                transition_band_ratio: 0.14,
                stopband_attenuation_db: 92.0,
                passband_ripple_db: 0.05,
                cutoff_mode: FilterCutoffMode::DynamicAdaptive,
                window: WindowFunction::Kaiser,
                kaiser_beta: 9.2,
                anti_aliasing: AntiAliasingMode::Balanced,
            },
            cpu_cost_per_mille_stereo_48k: 42,
            memory_kib_per_channel: 64,
            supports_varispeed: true,
            supports_arbitrary_ratio: true,
            dither_hint: DitherRoundingHint::RoundNearest,
        },
        QualityTierSpec {
            tier: SrcQualityTier::High,
            algorithm: ResamplerAlgorithm::WindowedSincKaiser,
            default_phase: PhaseResponseMode::MinimumPhase,
            filter: FilterSpec {
                taps_per_phase: 64,
                polyphase_phases: 512,
                passband_ratio: 0.90,
                transition_band_ratio: 0.10,
                stopband_attenuation_db: 112.0,
                passband_ripple_db: 0.02,
                cutoff_mode: FilterCutoffMode::PassbandPreserving,
                window: WindowFunction::Kaiser,
                kaiser_beta: 11.4,
                anti_aliasing: AntiAliasingMode::Strict,
            },
            cpu_cost_per_mille_stereo_48k: 88,
            memory_kib_per_channel: 128,
            supports_varispeed: true,
            supports_arbitrary_ratio: true,
            dither_hint: DitherRoundingHint::RoundNearest,
        },
        QualityTierSpec {
            tier: SrcQualityTier::Ultra,
            algorithm: ResamplerAlgorithm::WindowedSincBlackmanHarris,
            default_phase: PhaseResponseMode::LinearPhase,
            filter: FilterSpec {
                taps_per_phase: 128,
                polyphase_phases: 1_024,
                passband_ratio: 0.93,
                transition_band_ratio: 0.07,
                stopband_attenuation_db: 128.0,
                passband_ripple_db: 0.008,
                cutoff_mode: FilterCutoffMode::PassbandPreserving,
                window: WindowFunction::BlackmanHarris4,
                kaiser_beta: 13.0,
                anti_aliasing: AntiAliasingMode::Strict,
            },
            cpu_cost_per_mille_stereo_48k: 165,
            memory_kib_per_channel: 256,
            supports_varispeed: false,
            supports_arbitrary_ratio: true,
            dither_hint: DitherRoundingHint::TriangularDither,
        },
        QualityTierSpec {
            tier: SrcQualityTier::Mastering,
            algorithm: ResamplerAlgorithm::FftOverlapSave,
            default_phase: PhaseResponseMode::LinearPhase,
            filter: FilterSpec {
                taps_per_phase: 256,
                polyphase_phases: 2_048,
                passband_ratio: 0.95,
                transition_band_ratio: 0.05,
                stopband_attenuation_db: 144.0,
                passband_ripple_db: 0.002,
                cutoff_mode: FilterCutoffMode::PassbandPreserving,
                window: WindowFunction::Kaiser,
                kaiser_beta: 14.8,
                anti_aliasing: AntiAliasingMode::Brickwall,
            },
            cpu_cost_per_mille_stereo_48k: 260,
            memory_kib_per_channel: 512,
            supports_varispeed: false,
            supports_arbitrary_ratio: true,
            dither_hint: DitherRoundingHint::TriangularDither,
        },
    ]
}

fn built_in_context_rules() -> Result<Vec<ContextPolicyRule>, ResamplerPolicyError> {
    Ok(vec![
        ContextPolicyRule {
            id: RuleId::new("rule-realtime-monitoring")?,
            context: ExecutionContext::RealtimeMonitoring,
            preferred_tier: SrcQualityTier::Standard,
            preferred_phase: PhaseResponseMode::MinimumPhase,
            fallback_tiers: vec![SrcQualityTier::Economy, SrcQualityTier::Draft],
            fallback_phases: vec![PhaseResponseMode::ZeroLatency],
            budget: ContextBudget::default_for_context(ExecutionContext::RealtimeMonitoring),
            locked: false,
            priority: 100,
        },
        ContextPolicyRule {
            id: RuleId::new("rule-realtime-live")?,
            context: ExecutionContext::RealtimeLivePerformance,
            preferred_tier: SrcQualityTier::Standard,
            preferred_phase: PhaseResponseMode::MinimumPhase,
            fallback_tiers: vec![SrcQualityTier::Economy, SrcQualityTier::Draft],
            fallback_phases: vec![PhaseResponseMode::ZeroLatency],
            budget: ContextBudget::default_for_context(ExecutionContext::RealtimeLivePerformance),
            locked: false,
            priority: 100,
        },
        ContextPolicyRule {
            id: RuleId::new("rule-realtime-playback")?,
            context: ExecutionContext::RealtimePlayback,
            preferred_tier: SrcQualityTier::High,
            preferred_phase: PhaseResponseMode::MinimumPhase,
            fallback_tiers: vec![SrcQualityTier::Standard, SrcQualityTier::Economy],
            fallback_phases: vec![PhaseResponseMode::ZeroLatency],
            budget: ContextBudget::default_for_context(ExecutionContext::RealtimePlayback),
            locked: false,
            priority: 90,
        },
        ContextPolicyRule {
            id: RuleId::new("rule-background-preview")?,
            context: ExecutionContext::BackgroundPreview,
            preferred_tier: SrcQualityTier::Standard,
            preferred_phase: PhaseResponseMode::MinimumPhase,
            fallback_tiers: vec![SrcQualityTier::Economy, SrcQualityTier::Draft],
            fallback_phases: vec![PhaseResponseMode::ZeroLatency],
            budget: ContextBudget::default_for_context(ExecutionContext::BackgroundPreview),
            locked: false,
            priority: 80,
        },
        ContextPolicyRule {
            id: RuleId::new("rule-varispeed-scrub")?,
            context: ExecutionContext::VarispeedScrub,
            preferred_tier: SrcQualityTier::Economy,
            preferred_phase: PhaseResponseMode::ZeroLatency,
            fallback_tiers: vec![SrcQualityTier::Draft],
            fallback_phases: vec![PhaseResponseMode::ZeroLatency],
            budget: ContextBudget::default_for_context(ExecutionContext::VarispeedScrub),
            locked: false,
            priority: 95,
        },
        ContextPolicyRule {
            id: RuleId::new("rule-clip-import")?,
            context: ExecutionContext::ClipImportPreconvert,
            preferred_tier: SrcQualityTier::High,
            preferred_phase: PhaseResponseMode::IntermediatePhase,
            fallback_tiers: vec![SrcQualityTier::Standard, SrcQualityTier::Ultra],
            fallback_phases: vec![
                PhaseResponseMode::MinimumPhase,
                PhaseResponseMode::LinearPhase,
            ],
            budget: ContextBudget::default_for_context(ExecutionContext::ClipImportPreconvert),
            locked: false,
            priority: 70,
        },
        ContextPolicyRule {
            id: RuleId::new("rule-offline-bounce")?,
            context: ExecutionContext::OfflineBounce,
            preferred_tier: SrcQualityTier::Ultra,
            preferred_phase: PhaseResponseMode::LinearPhase,
            fallback_tiers: vec![SrcQualityTier::High, SrcQualityTier::Standard],
            fallback_phases: vec![
                PhaseResponseMode::IntermediatePhase,
                PhaseResponseMode::MinimumPhase,
            ],
            budget: ContextBudget::default_for_context(ExecutionContext::OfflineBounce),
            locked: false,
            priority: 85,
        },
        ContextPolicyRule {
            id: RuleId::new("rule-offline-stem")?,
            context: ExecutionContext::OfflineStemExport,
            preferred_tier: SrcQualityTier::Ultra,
            preferred_phase: PhaseResponseMode::LinearPhase,
            fallback_tiers: vec![SrcQualityTier::High, SrcQualityTier::Standard],
            fallback_phases: vec![
                PhaseResponseMode::IntermediatePhase,
                PhaseResponseMode::MinimumPhase,
            ],
            budget: ContextBudget::default_for_context(ExecutionContext::OfflineStemExport),
            locked: false,
            priority: 85,
        },
        ContextPolicyRule {
            id: RuleId::new("rule-offline-mastering")?,
            context: ExecutionContext::OfflineMastering,
            preferred_tier: SrcQualityTier::Mastering,
            preferred_phase: PhaseResponseMode::LinearPhase,
            fallback_tiers: vec![SrcQualityTier::Ultra, SrcQualityTier::High],
            fallback_phases: vec![
                PhaseResponseMode::IntermediatePhase,
                PhaseResponseMode::MinimumPhase,
            ],
            budget: ContextBudget::default_for_context(ExecutionContext::OfflineMastering),
            locked: false,
            priority: 100,
        },
    ])
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionTransitionRecord {
    pub sequence: u64,
    pub session_id: SessionId,
    pub reason: TransitionReason,
    pub from_tier: SrcQualityTier,
    pub to_tier: SrcQualityTier,
    pub from_phase: PhaseResponseMode,
    pub to_phase: PhaseResponseMode,
    pub group_delay_delta_samples: i64,
    pub crossfade_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveResamplerSession {
    pub id: SessionId,
    pub current: ResolutionDecision,
    pub saved_realtime_decision: Option<ResolutionDecision>,
    pub transition_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResamplerSessionTracker {
    sessions: BTreeMap<SessionId, ActiveResamplerSession>,
    history: Vec<SessionTransitionRecord>,
    next_sequence: u64,
}

impl Default for ResamplerSessionTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl ResamplerSessionTracker {
    pub fn new() -> Self {
        Self {
            sessions: BTreeMap::new(),
            history: Vec::new(),
            next_sequence: 1,
        }
    }

    pub fn active_count(&self) -> usize {
        self.sessions.len()
    }

    pub fn history(&self) -> &[SessionTransitionRecord] {
        &self.history
    }

    pub fn get_session(&self, id: SessionId) -> Option<&ActiveResamplerSession> {
        self.sessions.get(&id)
    }

    pub fn open_session(
        &mut self,
        id: SessionId,
        decision: ResolutionDecision,
    ) -> Result<(), ResamplerPolicyError> {
        if self.sessions.contains_key(&id) {
            return Err(ResamplerPolicyError::DuplicateSessionId { id });
        }
        if self.sessions.len() >= MAX_ACTIVE_SESSIONS {
            return Err(ResamplerPolicyError::CapacityExceeded {
                kind: "活动重采样会话",
                max: MAX_ACTIVE_SESSIONS,
            });
        }
        let rec = SessionTransitionRecord {
            sequence: self.allocate_seq(),
            session_id: id,
            reason: TransitionReason::InitialActivation,
            from_tier: decision.selected_tier,
            to_tier: decision.selected_tier,
            from_phase: decision.phase.mode,
            to_phase: decision.phase.mode,
            group_delay_delta_samples: 0,
            crossfade_samples: 0,
        };
        self.push_history(rec);
        self.sessions.insert(
            id,
            ActiveResamplerSession {
                id,
                current: decision,
                saved_realtime_decision: None,
                transition_count: 1,
            },
        );
        Ok(())
    }

    pub fn apply_transition(
        &mut self,
        id: SessionId,
        next: ResolutionDecision,
        reason: TransitionReason,
    ) -> Result<SessionTransitionRecord, ResamplerPolicyError> {
        let session = self
            .sessions
            .get_mut(&id)
            .ok_or(ResamplerPolicyError::SessionNotFound { id })?;
        let prev = &session.current;
        let delay_delta = (next.phase.group_delay_samples as i64)
            .saturating_sub(prev.phase.group_delay_samples as i64);
        let crossfade = calculate_transition_crossfade_samples(prev, &next);
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        let rec = SessionTransitionRecord {
            sequence: seq,
            session_id: id,
            reason,
            from_tier: prev.selected_tier,
            to_tier: next.selected_tier,
            from_phase: prev.phase.mode,
            to_phase: next.phase.mode,
            group_delay_delta_samples: delay_delta,
            crossfade_samples: crossfade,
        };
        if reason == TransitionReason::OfflineExportStart
            && session.saved_realtime_decision.is_none()
        {
            session.saved_realtime_decision = Some(session.current.clone());
        }
        session.current = next;
        session.transition_count = session.transition_count.saturating_add(1);
        self.push_history(rec.clone());
        Ok(rec)
    }

    pub fn end_offline_export(
        &mut self,
        id: SessionId,
    ) -> Result<Option<SessionTransitionRecord>, ResamplerPolicyError> {
        let restored = self
            .sessions
            .get_mut(&id)
            .ok_or(ResamplerPolicyError::SessionNotFound { id })?
            .saved_realtime_decision
            .take();
        if let Some(decision) = restored {
            let rec =
                self.apply_transition(id, decision, TransitionReason::OfflineExportComplete)?;
            Ok(Some(rec))
        } else {
            Ok(None)
        }
    }

    pub fn close_session(
        &mut self,
        id: SessionId,
    ) -> Result<ActiveResamplerSession, ResamplerPolicyError> {
        self.sessions
            .remove(&id)
            .ok_or(ResamplerPolicyError::SessionNotFound { id })
    }

    pub fn total_estimated_cpu_per_mille(&self) -> u32 {
        self.sessions
            .values()
            .map(|s| u32::from(s.current.estimated_cpu_per_mille))
            .sum()
    }

    pub fn total_estimated_memory_kib(&self) -> u64 {
        self.sessions
            .values()
            .map(|s| u64::from(s.current.estimated_memory_kib))
            .sum()
    }

    fn allocate_seq(&mut self) -> u64 {
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        seq
    }

    fn push_history(&mut self, rec: SessionTransitionRecord) {
        if self.history.len() >= MAX_TRANSITION_HISTORY {
            self.history.remove(0);
        }
        self.history.push(rec);
    }
}

pub fn calculate_transition_crossfade_samples(
    from: &ResolutionDecision,
    to: &ResolutionDecision,
) -> u64 {
    if from.selected_tier == to.selected_tier
        && from.phase.mode == to.phase.mode
        && from.selected_algorithm == to.selected_algorithm
    {
        return 0;
    }
    let target_hz = to.ratio.target_hz as f64;
    let base_ms = if from.phase.mode != to.phase.mode {
        12.0
    } else if from.selected_algorithm != to.selected_algorithm {
        8.0
    } else {
        4.0
    };
    let samples = (target_hz * base_ms / 1_000.0).ceil() as u64;
    samples.clamp(32, 4_096)
}
