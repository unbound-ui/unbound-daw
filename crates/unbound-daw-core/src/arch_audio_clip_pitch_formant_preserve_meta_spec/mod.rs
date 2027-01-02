use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const SUPPORTED_SCHEMA_VERSION: u32 = 1;
const MIN_PITCH_CENTS_GLOBAL: i32 = -4800;
const MAX_PITCH_CENTS_GLOBAL: i32 = 4800;
const MIN_FORMANT_CENTS_GLOBAL: i32 = -2400;
const MAX_FORMANT_CENTS_GLOBAL: i32 = 2400;
const MAX_BPS: u16 = 10_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_FFT_SIZE: u32 = 64;
const MAX_FFT_SIZE: u32 = 32_768;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(String);

impl ClipId {
    pub fn new(raw: &str) -> Result<Self, PitchFormantError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(PitchFormantError::EmptyIdentifier {
                field: "片段标识".to_string(),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ClipId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(String);

impl TrackId {
    pub fn new(raw: &str) -> Result<Self, PitchFormantError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(PitchFormantError::EmptyIdentifier {
                field: "轨道标识".to_string(),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TrackId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PresetId(String);

impl PresetId {
    pub fn new(raw: &str) -> Result<Self, PitchFormantError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(PitchFormantError::EmptyIdentifier {
                field: "预设标识".to_string(),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PresetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchAlgorithm {
    PhaseVocoder,
    ElastiquePro,
    ElastiqueEfficient,
    Granular,
    PsolaVoice,
    TimeDomainResample,
    SpectralHybrid,
}

impl PitchAlgorithm {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PhaseVocoder => "相位声码器",
            Self::ElastiquePro => "弹性专业引擎",
            Self::ElastiqueEfficient => "弹性高效引擎",
            Self::Granular => "颗粒合成",
            Self::PsolaVoice => "基音同步叠加人声",
            Self::TimeDomainResample => "时域重采样",
            Self::SpectralHybrid => "频谱混合引擎",
        }
    }

    pub fn capability(self) -> AlgorithmCapability {
        match self {
            Self::PhaseVocoder => AlgorithmCapability {
                supports_formant_preserve: true,
                supports_locked_anchor: false,
                supports_stereo_link: true,
                min_pitch_cents: -2400,
                max_pitch_cents: 2400,
                min_formant_cents: -1200,
                max_formant_cents: 1200,
                base_latency_windows: 2,
                cpu_cost_bps: 3200,
                transient_score_bps: 6800,
            },
            Self::ElastiquePro => AlgorithmCapability {
                supports_formant_preserve: true,
                supports_locked_anchor: true,
                supports_stereo_link: true,
                min_pitch_cents: -3600,
                max_pitch_cents: 3600,
                min_formant_cents: -2400,
                max_formant_cents: 2400,
                base_latency_windows: 3,
                cpu_cost_bps: 4600,
                transient_score_bps: 9100,
            },
            Self::ElastiqueEfficient => AlgorithmCapability {
                supports_formant_preserve: true,
                supports_locked_anchor: false,
                supports_stereo_link: true,
                min_pitch_cents: -2400,
                max_pitch_cents: 2400,
                min_formant_cents: -1200,
                max_formant_cents: 1200,
                base_latency_windows: 2,
                cpu_cost_bps: 2100,
                transient_score_bps: 7900,
            },
            Self::Granular => AlgorithmCapability {
                supports_formant_preserve: false,
                supports_locked_anchor: false,
                supports_stereo_link: true,
                min_pitch_cents: -4800,
                max_pitch_cents: 4800,
                min_formant_cents: 0,
                max_formant_cents: 0,
                base_latency_windows: 1,
                cpu_cost_bps: 1800,
                transient_score_bps: 5200,
            },
            Self::PsolaVoice => AlgorithmCapability {
                supports_formant_preserve: true,
                supports_locked_anchor: true,
                supports_stereo_link: false,
                min_pitch_cents: -2400,
                max_pitch_cents: 2400,
                min_formant_cents: -1800,
                max_formant_cents: 1800,
                base_latency_windows: 2,
                cpu_cost_bps: 2700,
                transient_score_bps: 7400,
            },
            Self::TimeDomainResample => AlgorithmCapability {
                supports_formant_preserve: false,
                supports_locked_anchor: false,
                supports_stereo_link: true,
                min_pitch_cents: -4800,
                max_pitch_cents: 4800,
                min_formant_cents: 0,
                max_formant_cents: 0,
                base_latency_windows: 1,
                cpu_cost_bps: 400,
                transient_score_bps: 9800,
            },
            Self::SpectralHybrid => AlgorithmCapability {
                supports_formant_preserve: true,
                supports_locked_anchor: true,
                supports_stereo_link: true,
                min_pitch_cents: -3600,
                max_pitch_cents: 3600,
                min_formant_cents: -2400,
                max_formant_cents: 2400,
                base_latency_windows: 4,
                cpu_cost_bps: 5800,
                transient_score_bps: 9400,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FormantPreserveMode {
    Disabled,
    FullPreserve,
    AdaptiveBlend,
    ShiftRelative,
    LockedHzAnchor,
}

impl FormantPreserveMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disabled => "关闭保持",
            Self::FullPreserve => "完全保持",
            Self::AdaptiveBlend => "自适应混合",
            Self::ShiftRelative => "相对偏移",
            Self::LockedHzAnchor => "锚定频率",
        }
    }

    pub fn requires_formant_support(self) -> bool {
        !matches!(self, Self::Disabled)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContentProfile {
    VocalSolo,
    VocalChoir,
    MonophonicInstrument,
    PolyphonicMix,
    PercussiveTransient,
    BassSub,
    SpeechDialogue,
}

impl ContentProfile {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::VocalSolo => "独唱人声",
            Self::VocalChoir => "合唱人声",
            Self::MonophonicInstrument => "单音乐器",
            Self::PolyphonicMix => "复音混音",
            Self::PercussiveTransient => "打击瞬态",
            Self::BassSub => "低音贝斯",
            Self::SpeechDialogue => "对白语音",
        }
    }

    pub fn recommended_algorithm(self) -> PitchAlgorithm {
        match self {
            Self::VocalSolo | Self::SpeechDialogue => PitchAlgorithm::PsolaVoice,
            Self::VocalChoir | Self::PolyphonicMix => PitchAlgorithm::ElastiquePro,
            Self::MonophonicInstrument => PitchAlgorithm::SpectralHybrid,
            Self::PercussiveTransient => PitchAlgorithm::ElastiqueEfficient,
            Self::BassSub => PitchAlgorithm::PhaseVocoder,
        }
    }

    pub fn recommended_formant_mode(self) -> FormantPreserveMode {
        match self {
            Self::VocalSolo | Self::SpeechDialogue | Self::VocalChoir => {
                FormantPreserveMode::FullPreserve
            }
            Self::MonophonicInstrument | Self::PolyphonicMix => FormantPreserveMode::AdaptiveBlend,
            Self::PercussiveTransient | Self::BassSub => FormantPreserveMode::Disabled,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QualityTier {
    DraftRealtime,
    BalancedStudio,
    HighFidelityOffline,
    MasteringReference,
}

impl QualityTier {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DraftRealtime => "实时草稿",
            Self::BalancedStudio => "均衡录音室",
            Self::HighFidelityOffline => "高保真离线",
            Self::MasteringReference => "母带参考",
        }
    }

    pub fn cpu_multiplier_bps(self) -> u32 {
        match self {
            Self::DraftRealtime => 7_500,
            Self::BalancedStudio => 10_000,
            Self::HighFidelityOffline => 14_500,
            Self::MasteringReference => 19_000,
        }
    }

    pub fn default_fft_size(self) -> u32 {
        match self {
            Self::DraftRealtime => 1024,
            Self::BalancedStudio => 2048,
            Self::HighFidelityOffline => 4096,
            Self::MasteringReference => 8192,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransientHandling {
    Bypass,
    PreserveSoft,
    PreserveHard,
    DualBandSplit,
}

impl TransientHandling {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bypass => "直通忽略",
            Self::PreserveSoft => "柔和保持",
            Self::PreserveHard => "强力保持",
            Self::DualBandSplit => "双频段分离",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhaseCoherenceMode {
    FreePhase,
    PeakLocked,
    VerticalStereoLinked,
    MidSideIndependent,
}

impl PhaseCoherenceMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FreePhase => "自由相位",
            Self::PeakLocked => "峰值锁定",
            Self::VerticalStereoLinked => "立体声纵向联动",
            Self::MidSideIndependent => "中侧独立",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictResolutionPolicy {
    RejectOnConflict,
    ClampToSafeBounds,
    PreferFormantStability,
    PreferPitchAccuracy,
}

impl ConflictResolutionPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RejectOnConflict => "冲突即拒绝",
            Self::ClampToSafeBounds => "钳制至安全范围",
            Self::PreferFormantStability => "优先共振峰稳定",
            Self::PreferPitchAccuracy => "优先音高精确",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MetadataAuditSeverity {
    Info,
    Warning,
    Critical,
}

impl MetadataAuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PitchFormantError {
    EmptyIdentifier {
        field: String,
    },
    InvalidPitchShift {
        cents: i32,
        min_cents: i32,
        max_cents: i32,
    },
    InvalidFormantShift {
        cents: i32,
        min_cents: i32,
        max_cents: i32,
    },
    InvalidPreserveStrength {
        strength_bps: u16,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidWindowSize {
        fft_size: u32,
    },
    InvalidHopSize {
        hop_size: u32,
        fft_size: u32,
    },
    InvalidFrequencyBand {
        low_hz: u32,
        high_hz: u32,
        nyquist_hz: u32,
    },
    InvalidAnchorFrequency {
        anchor_hz: u32,
        nyquist_hz: u32,
    },
    InvalidClipRange {
        start_frame: u64,
        end_frame: u64,
    },
    UnsupportedFormantAlgorithm {
        algorithm: PitchAlgorithm,
        mode: FormantPreserveMode,
    },
    RealtimeLatencyBudgetExceeded {
        estimated_samples: u64,
        budget_samples: u64,
    },
    EnvelopePointLimitExceeded {
        clip_id: String,
        limit: usize,
    },
    DuplicateEnvelopeFrame {
        clip_id: String,
        frame_offset: u64,
    },
    EnvelopeFrameOutOfRange {
        clip_id: String,
        frame_offset: u64,
        clip_length: u64,
    },
    DuplicateClipId {
        clip_id: String,
    },
    ClipNotFound {
        clip_id: String,
    },
    DuplicatePresetId {
        preset_id: String,
    },
    PresetNotFound {
        preset_id: String,
    },
    ClipLocked {
        clip_id: String,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    SchemaVersionUnsupported {
        found: u32,
        supported: u32,
    },
    ValidationRejected {
        reason: String,
    },
}

impl fmt::Display for PitchFormantError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "{field}不能为空"),
            Self::InvalidPitchShift {
                cents,
                min_cents,
                max_cents,
            } => write!(
                f,
                "变调音分 {cents} 超出允许范围 [{min_cents}, {max_cents}]"
            ),
            Self::InvalidFormantShift {
                cents,
                min_cents,
                max_cents,
            } => write!(
                f,
                "共振峰偏移音分 {cents} 超出允许范围 [{min_cents}, {max_cents}]"
            ),
            Self::InvalidPreserveStrength { strength_bps } => {
                write!(f, "共振峰保持强度 {strength_bps} 基点超出范围 [0, 10000]")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率 {sample_rate_hz} Hz 超出支持范围 [8000, 384000]")
            }
            Self::InvalidWindowSize { fft_size } => {
                write!(
                    f,
                    "窗口长度 {fft_size} 必须为 2 的幂且位于 [64, 32768] 范围内"
                )
            }
            Self::InvalidHopSize { hop_size, fft_size } => {
                write!(
                    f,
                    "帧移 {hop_size} 无效，必须大于 0 且不大于窗口长度 {fft_size}"
                )
            }
            Self::InvalidFrequencyBand {
                low_hz,
                high_hz,
                nyquist_hz,
            } => write!(
                f,
                "频率区间 [{low_hz}, {high_hz}] Hz 无效，奈奎斯特上限为 {nyquist_hz} Hz"
            ),
            Self::InvalidAnchorFrequency {
                anchor_hz,
                nyquist_hz,
            } => write!(
                f,
                "共振峰锚定频率 {anchor_hz} Hz 无效，必须位于 [20, {nyquist_hz}] Hz 范围内"
            ),
            Self::InvalidClipRange {
                start_frame,
                end_frame,
            } => write!(
                f,
                "片段帧区间 [{start_frame}, {end_frame}) 无效，结束帧必须大于起始帧"
            ),
            Self::UnsupportedFormantAlgorithm { algorithm, mode } => write!(
                f,
                "算法“{}”不支持共振峰模式“{}”",
                algorithm.label_zh(),
                mode.label_zh()
            ),
            Self::RealtimeLatencyBudgetExceeded {
                estimated_samples,
                budget_samples,
            } => write!(
                f,
                "预估算法延迟 {estimated_samples} 采样超出实时预算 {budget_samples} 采样"
            ),
            Self::EnvelopePointLimitExceeded { clip_id, limit } => {
                write!(f, "片段“{clip_id}”包络控制点数量超出上限 {limit}")
            }
            Self::DuplicateEnvelopeFrame {
                clip_id,
                frame_offset,
            } => write!(f, "片段“{clip_id}”在帧偏移 {frame_offset} 处已存在包络点"),
            Self::EnvelopeFrameOutOfRange {
                clip_id,
                frame_offset,
                clip_length,
            } => write!(
                f,
                "片段“{clip_id}”包络帧偏移 {frame_offset} 超出片段长度 {clip_length}"
            ),
            Self::DuplicateClipId { clip_id } => write!(f, "片段标识“{clip_id}”已存在"),
            Self::ClipNotFound { clip_id } => write!(f, "未找到片段“{clip_id}”"),
            Self::DuplicatePresetId { preset_id } => write!(f, "预设标识“{preset_id}”已存在"),
            Self::PresetNotFound { preset_id } => write!(f, "未找到预设“{preset_id}”"),
            Self::ClipLocked { clip_id } => write!(f, "片段“{clip_id}”已锁定，禁止修改元数据"),
            Self::ChecksumMismatch { expected, actual } => write!(
                f,
                "快照校验和不匹配：预期 {expected:#018x}，实际 {actual:#018x}"
            ),
            Self::SchemaVersionUnsupported { found, supported } => write!(
                f,
                "不支持的元数据架构版本 {found}，当前仅支持版本 {supported}"
            ),
            Self::ValidationRejected { reason } => write!(f, "策略校验拒绝：{reason}"),
        }
    }
}

impl Error for PitchFormantError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlgorithmCapability {
    pub supports_formant_preserve: bool,
    pub supports_locked_anchor: bool,
    pub supports_stereo_link: bool,
    pub min_pitch_cents: i32,
    pub max_pitch_cents: i32,
    pub min_formant_cents: i32,
    pub max_formant_cents: i32,
    pub base_latency_windows: u32,
    pub cpu_cost_bps: u32,
    pub transient_score_bps: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SpectralRangeHz {
    low_hz: u32,
    high_hz: u32,
}

impl SpectralRangeHz {
    pub fn new(low_hz: u32, high_hz: u32, sample_rate_hz: u32) -> Result<Self, PitchFormantError> {
        validate_sample_rate(sample_rate_hz)?;
        let nyquist_hz = sample_rate_hz / 2;
        if low_hz == 0 || low_hz >= high_hz || high_hz > nyquist_hz {
            return Err(PitchFormantError::InvalidFrequencyBand {
                low_hz,
                high_hz,
                nyquist_hz,
            });
        }
        Ok(Self { low_hz, high_hz })
    }

    pub fn low_hz(self) -> u32 {
        self.low_hz
    }

    pub fn high_hz(self) -> u32 {
        self.high_hz
    }

    pub fn bandwidth_hz(self) -> u32 {
        self.high_hz - self.low_hz
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowSpec {
    fft_size: u32,
    hop_size: u32,
}

impl WindowSpec {
    pub fn new(fft_size: u32, hop_size: u32) -> Result<Self, PitchFormantError> {
        if !(MIN_FFT_SIZE..=MAX_FFT_SIZE).contains(&fft_size) || !fft_size.is_power_of_two() {
            return Err(PitchFormantError::InvalidWindowSize { fft_size });
        }
        if hop_size == 0 || hop_size > fft_size {
            return Err(PitchFormantError::InvalidHopSize { hop_size, fft_size });
        }
        Ok(Self { fft_size, hop_size })
    }

    pub fn from_tier(tier: QualityTier) -> Self {
        let fft_size = tier.default_fft_size();
        let hop_size = fft_size / 4;
        Self { fft_size, hop_size }
    }

    pub fn fft_size(self) -> u32 {
        self.fft_size
    }

    pub fn hop_size(self) -> u32 {
        self.hop_size
    }

    pub fn overlap_factor(self) -> f64 {
        f64::from(self.fft_size) / f64::from(self.hop_size)
    }

    pub fn estimated_latency_samples(self, algorithm: PitchAlgorithm) -> u64 {
        let cap = algorithm.capability();
        u64::from(self.fft_size) * u64::from(cap.base_latency_windows)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormantEnvelopePoint {
    pub frame_offset: u64,
    pub formant_shift_cents: i32,
    pub preserve_strength_bps: u16,
    pub curve_tension_bps: i16,
}

impl FormantEnvelopePoint {
    pub fn validate(self) -> Result<(), PitchFormantError> {
        if !(MIN_FORMANT_CENTS_GLOBAL..=MAX_FORMANT_CENTS_GLOBAL)
            .contains(&self.formant_shift_cents)
        {
            return Err(PitchFormantError::InvalidFormantShift {
                cents: self.formant_shift_cents,
                min_cents: MIN_FORMANT_CENTS_GLOBAL,
                max_cents: MAX_FORMANT_CENTS_GLOBAL,
            });
        }
        if self.preserve_strength_bps > MAX_BPS {
            return Err(PitchFormantError::InvalidPreserveStrength {
                strength_bps: self.preserve_strength_bps,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormantPreset {
    pub preset_id: PresetId,
    pub name: String,
    pub content_profile: ContentProfile,
    pub algorithm: PitchAlgorithm,
    pub quality_tier: QualityTier,
    pub formant_mode: FormantPreserveMode,
    pub formant_shift_cents: i32,
    pub preserve_strength_bps: u16,
    pub transient_handling: TransientHandling,
    pub phase_coherence: PhaseCoherenceMode,
    pub stereo_link_bps: u16,
}

impl FormantPreset {
    pub fn validate(&self) -> Result<(), PitchFormantError> {
        if self.name.trim().is_empty() {
            return Err(PitchFormantError::EmptyIdentifier {
                field: "预设名称".to_string(),
            });
        }
        let cap = self.algorithm.capability();
        if self.formant_mode.requires_formant_support() && !cap.supports_formant_preserve {
            return Err(PitchFormantError::UnsupportedFormantAlgorithm {
                algorithm: self.algorithm,
                mode: self.formant_mode,
            });
        }
        if matches!(self.formant_mode, FormantPreserveMode::LockedHzAnchor)
            && !cap.supports_locked_anchor
        {
            return Err(PitchFormantError::UnsupportedFormantAlgorithm {
                algorithm: self.algorithm,
                mode: self.formant_mode,
            });
        }
        if !(MIN_FORMANT_CENTS_GLOBAL..=MAX_FORMANT_CENTS_GLOBAL)
            .contains(&self.formant_shift_cents)
        {
            return Err(PitchFormantError::InvalidFormantShift {
                cents: self.formant_shift_cents,
                min_cents: MIN_FORMANT_CENTS_GLOBAL,
                max_cents: MAX_FORMANT_CENTS_GLOBAL,
            });
        }
        if self.preserve_strength_bps > MAX_BPS {
            return Err(PitchFormantError::InvalidPreserveStrength {
                strength_bps: self.preserve_strength_bps,
            });
        }
        if self.stereo_link_bps > MAX_BPS {
            return Err(PitchFormantError::InvalidPreserveStrength {
                strength_bps: self.stereo_link_bps,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchFormantMeta {
    pub schema_version: u32,
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub start_frame: u64,
    pub end_frame: u64,
    pub sample_rate_hz: u32,
    pub content_profile: ContentProfile,
    pub algorithm: PitchAlgorithm,
    pub quality_tier: QualityTier,
    pub pitch_shift_cents: i32,
    pub formant_mode: FormantPreserveMode,
    pub formant_shift_cents: i32,
    pub preserve_strength_bps: u16,
    pub anchor_freq_hz: Option<u32>,
    pub adaptive_crossover_hz: Option<u32>,
    pub transient_handling: TransientHandling,
    pub phase_coherence: PhaseCoherenceMode,
    pub stereo_link_bps: u16,
    pub vocal_range_hz: Option<SpectralRangeHz>,
    pub window_spec: WindowSpec,
    pub locked: bool,
    pub revision: u64,
    pub envelope: BTreeMap<u64, FormantEnvelopePoint>,
    pub tags: BTreeSet<String>,
}

impl PitchFormantMeta {
    pub fn new_default(
        clip_id: ClipId,
        track_id: TrackId,
        start_frame: u64,
        end_frame: u64,
        sample_rate_hz: u32,
        content_profile: ContentProfile,
    ) -> Result<Self, PitchFormantError> {
        validate_sample_rate(sample_rate_hz)?;
        if end_frame <= start_frame {
            return Err(PitchFormantError::InvalidClipRange {
                start_frame,
                end_frame,
            });
        }
        let algorithm = content_profile.recommended_algorithm();
        let quality_tier = QualityTier::BalancedStudio;
        let formant_mode = content_profile.recommended_formant_mode();
        let preserve_strength_bps = match formant_mode {
            FormantPreserveMode::Disabled => 0,
            FormantPreserveMode::AdaptiveBlend => 7_500,
            _ => 10_000,
        };
        Ok(Self {
            schema_version: SUPPORTED_SCHEMA_VERSION,
            clip_id,
            track_id,
            start_frame,
            end_frame,
            sample_rate_hz,
            content_profile,
            algorithm,
            quality_tier,
            pitch_shift_cents: 0,
            formant_mode,
            formant_shift_cents: 0,
            preserve_strength_bps,
            anchor_freq_hz: None,
            adaptive_crossover_hz: None,
            transient_handling: TransientHandling::PreserveSoft,
            phase_coherence: PhaseCoherenceMode::PeakLocked,
            stereo_link_bps: 10_000,
            vocal_range_hz: None,
            window_spec: WindowSpec::from_tier(quality_tier),
            locked: false,
            revision: 1,
            envelope: BTreeMap::new(),
            tags: BTreeSet::new(),
        })
    }

    pub fn length_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn pitch_ratio(&self) -> f64 {
        cents_to_ratio(self.pitch_shift_cents)
    }

    pub fn formant_ratio(&self) -> f64 {
        cents_to_ratio(self.formant_shift_cents)
    }

    pub fn validate(&self) -> Result<(), PitchFormantError> {
        if self.schema_version != SUPPORTED_SCHEMA_VERSION {
            return Err(PitchFormantError::SchemaVersionUnsupported {
                found: self.schema_version,
                supported: SUPPORTED_SCHEMA_VERSION,
            });
        }
        validate_sample_rate(self.sample_rate_hz)?;
        if self.end_frame <= self.start_frame {
            return Err(PitchFormantError::InvalidClipRange {
                start_frame: self.start_frame,
                end_frame: self.end_frame,
            });
        }
        if !(MIN_PITCH_CENTS_GLOBAL..=MAX_PITCH_CENTS_GLOBAL).contains(&self.pitch_shift_cents) {
            return Err(PitchFormantError::InvalidPitchShift {
                cents: self.pitch_shift_cents,
                min_cents: MIN_PITCH_CENTS_GLOBAL,
                max_cents: MAX_PITCH_CENTS_GLOBAL,
            });
        }
        if !(MIN_FORMANT_CENTS_GLOBAL..=MAX_FORMANT_CENTS_GLOBAL)
            .contains(&self.formant_shift_cents)
        {
            return Err(PitchFormantError::InvalidFormantShift {
                cents: self.formant_shift_cents,
                min_cents: MIN_FORMANT_CENTS_GLOBAL,
                max_cents: MAX_FORMANT_CENTS_GLOBAL,
            });
        }
        if self.preserve_strength_bps > MAX_BPS {
            return Err(PitchFormantError::InvalidPreserveStrength {
                strength_bps: self.preserve_strength_bps,
            });
        }
        if self.stereo_link_bps > MAX_BPS {
            return Err(PitchFormantError::InvalidPreserveStrength {
                strength_bps: self.stereo_link_bps,
            });
        }
        let nyquist_hz = self.sample_rate_hz / 2;
        if let Some(anchor_hz) = self.anchor_freq_hz {
            if anchor_hz < 20 || anchor_hz > nyquist_hz {
                return Err(PitchFormantError::InvalidAnchorFrequency {
                    anchor_hz,
                    nyquist_hz,
                });
            }
        }
        if let Some(crossover_hz) = self.adaptive_crossover_hz {
            if crossover_hz < 20 || crossover_hz > nyquist_hz {
                return Err(PitchFormantError::InvalidAnchorFrequency {
                    anchor_hz: crossover_hz,
                    nyquist_hz,
                });
            }
        }
        if let Some(range) = self.vocal_range_hz {
            let _ = SpectralRangeHz::new(range.low_hz(), range.high_hz(), self.sample_rate_hz)?;
        }
        let _ = WindowSpec::new(self.window_spec.fft_size(), self.window_spec.hop_size())?;
        let clip_len = self.length_frames();
        for (&offset, point) in &self.envelope {
            point.validate()?;
            if offset != point.frame_offset {
                return Err(PitchFormantError::ValidationRejected {
                    reason: format!(
                        "片段“{}”包络键 {offset} 与点位偏移 {} 不一致",
                        self.clip_id, point.frame_offset
                    ),
                });
            }
            if offset > clip_len {
                return Err(PitchFormantError::EnvelopeFrameOutOfRange {
                    clip_id: self.clip_id.to_string(),
                    frame_offset: offset,
                    clip_length: clip_len,
                });
            }
        }
        Ok(())
    }

    pub fn evaluate_envelope_at(&self, frame_offset: u64) -> (i32, u16) {
        if self.envelope.is_empty() {
            return (self.formant_shift_cents, self.preserve_strength_bps);
        }
        let prev = self.envelope.range(..=frame_offset).next_back();
        let next = self.envelope.range(frame_offset..).next();
        match (prev, next) {
            (Some((_, p)), Some((_, n))) if p.frame_offset == n.frame_offset => {
                (p.formant_shift_cents, p.preserve_strength_bps)
            }
            (Some((_, p)), Some((_, n))) => {
                let span = n.frame_offset.saturating_sub(p.frame_offset);
                if span == 0 {
                    return (p.formant_shift_cents, p.preserve_strength_bps);
                }
                let t = (frame_offset.saturating_sub(p.frame_offset) as f64) / (span as f64);
                let shaped = apply_tension(t, p.curve_tension_bps);
                let shift = (f64::from(p.formant_shift_cents)
                    + (f64::from(n.formant_shift_cents - p.formant_shift_cents)) * shaped)
                    .round() as i32;
                let strength = (f64::from(p.preserve_strength_bps)
                    + (f64::from(n.preserve_strength_bps) - f64::from(p.preserve_strength_bps))
                        * shaped)
                    .round()
                    .clamp(0.0, f64::from(MAX_BPS)) as u16;
                (shift, strength)
            }
            (Some((_, p)), None) => (p.formant_shift_cents, p.preserve_strength_bps),
            (None, Some((_, n))) => (n.formant_shift_cents, n.preserve_strength_bps),
            (None, None) => (self.formant_shift_cents, self.preserve_strength_bps),
        }
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = hash_u32(h, self.schema_version);
        h = hash_str(h, self.clip_id.as_str());
        h = hash_str(h, self.track_id.as_str());
        h = hash_u64(h, self.start_frame);
        h = hash_u64(h, self.end_frame);
        h = hash_u32(h, self.sample_rate_hz);
        h = hash_u8(h, self.content_profile as u8);
        h = hash_u8(h, self.algorithm as u8);
        h = hash_u8(h, self.quality_tier as u8);
        h = hash_i32(h, self.pitch_shift_cents);
        h = hash_u8(h, self.formant_mode as u8);
        h = hash_i32(h, self.formant_shift_cents);
        h = hash_u16(h, self.preserve_strength_bps);
        h = hash_opt_u32(h, self.anchor_freq_hz);
        h = hash_opt_u32(h, self.adaptive_crossover_hz);
        h = hash_u8(h, self.transient_handling as u8);
        h = hash_u8(h, self.phase_coherence as u8);
        h = hash_u16(h, self.stereo_link_bps);
        h = hash_u32(h, self.window_spec.fft_size());
        h = hash_u32(h, self.window_spec.hop_size());
        h = hash_u8(h, u8::from(self.locked));
        h = hash_u64(h, self.revision);
        for (&frame, pt) in &self.envelope {
            h = hash_u64(h, frame);
            h = hash_i32(h, pt.formant_shift_cents);
            h = hash_u16(h, pt.preserve_strength_bps);
            h = hash_i16(h, pt.curve_tension_bps);
        }
        for tag in &self.tags {
            h = hash_str(h, tag);
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvaluationPolicy {
    pub max_abs_pitch_cents: i32,
    pub max_abs_formant_cents: i32,
    pub realtime_latency_budget_samples: u64,
    pub max_envelope_points: usize,
    pub conflict_policy: ConflictResolutionPolicy,
    pub enforce_vocal_formant_preserve: bool,
    pub warn_pitch_threshold_cents: i32,
}

impl EvaluationPolicy {
    pub fn studio_default() -> Self {
        Self {
            max_abs_pitch_cents: 2400,
            max_abs_formant_cents: 1200,
            realtime_latency_budget_samples: 16_384,
            max_envelope_points: 128,
            conflict_policy: ConflictResolutionPolicy::ClampToSafeBounds,
            enforce_vocal_formant_preserve: true,
            warn_pitch_threshold_cents: 700,
        }
    }

    pub fn strict_broadcast() -> Self {
        Self {
            max_abs_pitch_cents: 1200,
            max_abs_formant_cents: 600,
            realtime_latency_budget_samples: 8_192,
            max_envelope_points: 64,
            conflict_policy: ConflictResolutionPolicy::RejectOnConflict,
            enforce_vocal_formant_preserve: true,
            warn_pitch_threshold_cents: 400,
        }
    }

    pub fn offline_mastering() -> Self {
        Self {
            max_abs_pitch_cents: 3600,
            max_abs_formant_cents: 2400,
            realtime_latency_budget_samples: 131_072,
            max_envelope_points: 512,
            conflict_policy: ConflictResolutionPolicy::PreferFormantStability,
            enforce_vocal_formant_preserve: true,
            warn_pitch_threshold_cents: 1200,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedFormantPlan {
    pub clip_id: ClipId,
    pub effective_algorithm: PitchAlgorithm,
    pub effective_formant_mode: FormantPreserveMode,
    pub effective_pitch_cents: i32,
    pub effective_formant_cents: i32,
    pub effective_preserve_strength_bps: u16,
    pub effective_stereo_link_bps: u16,
    pub estimated_latency_samples: u64,
    pub estimated_latency_us: u64,
    pub estimated_cpu_bps: u32,
    pub residual_formant_drift_cents: i32,
    pub adjustments_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataAuditFinding {
    pub severity: MetadataAuditSeverity,
    pub clip_id: Option<ClipId>,
    pub code: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataAuditReport {
    pub total_clips: usize,
    pub locked_clips: usize,
    pub formant_enabled_clips: usize,
    pub info_count: usize,
    pub warning_count: usize,
    pub critical_count: usize,
    pub compliance_bps: u16,
    pub state_checksum: u64,
    pub findings: Vec<MetadataAuditFinding>,
}

impl MetadataAuditReport {
    pub fn render_summary_zh(&self) -> String {
        format!(
            "音频变调共振峰审计：片段={}，锁定={}，启用共振峰保持={}，合规率={} 基点，严重={}，警告={}，提示={}，校验和={:#018x}",
            self.total_clips,
            self.locked_clips,
            self.formant_enabled_clips,
            self.compliance_bps,
            self.critical_count,
            self.warning_count,
            self.info_count,
            self.state_checksum
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipMetaSnapshot {
    pub schema_version: u32,
    pub label: String,
    pub clips: BTreeMap<ClipId, PitchFormantMeta>,
    pub checksum: u64,
}

impl ClipMetaSnapshot {
    pub fn verify(&self) -> Result<(), PitchFormantError> {
        if self.schema_version != SUPPORTED_SCHEMA_VERSION {
            return Err(PitchFormantError::SchemaVersionUnsupported {
                found: self.schema_version,
                supported: SUPPORTED_SCHEMA_VERSION,
            });
        }
        let actual = compute_clips_checksum(&self.clips);
        if actual != self.checksum {
            return Err(PitchFormantError::ChecksumMismatch {
                expected: self.checksum,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiff {
    pub added_clips: BTreeSet<ClipId>,
    pub removed_clips: BTreeSet<ClipId>,
    pub modified_clips: BTreeSet<ClipId>,
    pub unchanged_count: usize,
}

#[derive(Debug, Clone)]
pub struct PitchFormantRegistry {
    clips: BTreeMap<ClipId, PitchFormantMeta>,
    presets: BTreeMap<PresetId, FormantPreset>,
    policy: EvaluationPolicy,
}

impl PitchFormantRegistry {
    pub fn new(policy: EvaluationPolicy) -> Self {
        Self {
            clips: BTreeMap::new(),
            presets: BTreeMap::new(),
            policy,
        }
    }

    pub fn policy(&self) -> &EvaluationPolicy {
        &self.policy
    }

    pub fn set_policy(&mut self, policy: EvaluationPolicy) {
        self.policy = policy;
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn preset_count(&self) -> usize {
        self.presets.len()
    }

    pub fn register_preset(&mut self, preset: FormantPreset) -> Result<(), PitchFormantError> {
        preset.validate()?;
        if self.presets.contains_key(&preset.preset_id) {
            return Err(PitchFormantError::DuplicatePresetId {
                preset_id: preset.preset_id.to_string(),
            });
        }
        self.presets.insert(preset.preset_id.clone(), preset);
        Ok(())
    }

    pub fn register_clip(&mut self, meta: PitchFormantMeta) -> Result<(), PitchFormantError> {
        meta.validate()?;
        if meta.envelope.len() > self.policy.max_envelope_points {
            return Err(PitchFormantError::EnvelopePointLimitExceeded {
                clip_id: meta.clip_id.to_string(),
                limit: self.policy.max_envelope_points,
            });
        }
        if self.clips.contains_key(&meta.clip_id) {
            return Err(PitchFormantError::DuplicateClipId {
                clip_id: meta.clip_id.to_string(),
            });
        }
        self.clips.insert(meta.clip_id.clone(), meta);
        Ok(())
    }

    pub fn get_clip(&self, clip_id: &ClipId) -> Option<&PitchFormantMeta> {
        self.clips.get(clip_id)
    }

    pub fn set_clip_locked(
        &mut self,
        clip_id: &ClipId,
        locked: bool,
    ) -> Result<(), PitchFormantError> {
        let clip = self
            .clips
            .get_mut(clip_id)
            .ok_or_else(|| PitchFormantError::ClipNotFound {
                clip_id: clip_id.to_string(),
            })?;
        clip.locked = locked;
        clip.revision = clip.revision.saturating_add(1);
        Ok(())
    }

    pub fn apply_preset_to_clip(
        &mut self,
        clip_id: &ClipId,
        preset_id: &PresetId,
    ) -> Result<(), PitchFormantError> {
        let preset = self.presets.get(preset_id).cloned().ok_or_else(|| {
            PitchFormantError::PresetNotFound {
                preset_id: preset_id.to_string(),
            }
        })?;
        let clip = self
            .clips
            .get_mut(clip_id)
            .ok_or_else(|| PitchFormantError::ClipNotFound {
                clip_id: clip_id.to_string(),
            })?;
        if clip.locked {
            return Err(PitchFormantError::ClipLocked {
                clip_id: clip_id.to_string(),
            });
        }
        clip.content_profile = preset.content_profile;
        clip.algorithm = preset.algorithm;
        clip.quality_tier = preset.quality_tier;
        clip.formant_mode = preset.formant_mode;
        clip.formant_shift_cents = preset.formant_shift_cents;
        clip.preserve_strength_bps = preset.preserve_strength_bps;
        clip.transient_handling = preset.transient_handling;
        clip.phase_coherence = preset.phase_coherence;
        clip.stereo_link_bps = preset.stereo_link_bps;
        clip.window_spec = WindowSpec::from_tier(preset.quality_tier);
        clip.revision = clip.revision.saturating_add(1);
        Ok(())
    }

    pub fn update_pitch_and_formant(
        &mut self,
        clip_id: &ClipId,
        pitch_shift_cents: i32,
        formant_mode: FormantPreserveMode,
        formant_shift_cents: i32,
        preserve_strength_bps: u16,
    ) -> Result<(), PitchFormantError> {
        if !(MIN_PITCH_CENTS_GLOBAL..=MAX_PITCH_CENTS_GLOBAL).contains(&pitch_shift_cents) {
            return Err(PitchFormantError::InvalidPitchShift {
                cents: pitch_shift_cents,
                min_cents: MIN_PITCH_CENTS_GLOBAL,
                max_cents: MAX_PITCH_CENTS_GLOBAL,
            });
        }
        if !(MIN_FORMANT_CENTS_GLOBAL..=MAX_FORMANT_CENTS_GLOBAL).contains(&formant_shift_cents) {
            return Err(PitchFormantError::InvalidFormantShift {
                cents: formant_shift_cents,
                min_cents: MIN_FORMANT_CENTS_GLOBAL,
                max_cents: MAX_FORMANT_CENTS_GLOBAL,
            });
        }
        if preserve_strength_bps > MAX_BPS {
            return Err(PitchFormantError::InvalidPreserveStrength {
                strength_bps: preserve_strength_bps,
            });
        }
        let clip = self
            .clips
            .get_mut(clip_id)
            .ok_or_else(|| PitchFormantError::ClipNotFound {
                clip_id: clip_id.to_string(),
            })?;
        if clip.locked {
            return Err(PitchFormantError::ClipLocked {
                clip_id: clip_id.to_string(),
            });
        }
        clip.pitch_shift_cents = pitch_shift_cents;
        clip.formant_mode = formant_mode;
        clip.formant_shift_cents = formant_shift_cents;
        clip.preserve_strength_bps = preserve_strength_bps;
        clip.revision = clip.revision.saturating_add(1);
        Ok(())
    }

    pub fn add_envelope_point(
        &mut self,
        clip_id: &ClipId,
        point: FormantEnvelopePoint,
    ) -> Result<(), PitchFormantError> {
        point.validate()?;
        let limit = self.policy.max_envelope_points;
        let clip = self
            .clips
            .get_mut(clip_id)
            .ok_or_else(|| PitchFormantError::ClipNotFound {
                clip_id: clip_id.to_string(),
            })?;
        if clip.locked {
            return Err(PitchFormantError::ClipLocked {
                clip_id: clip_id.to_string(),
            });
        }
        if point.frame_offset > clip.length_frames() {
            return Err(PitchFormantError::EnvelopeFrameOutOfRange {
                clip_id: clip_id.to_string(),
                frame_offset: point.frame_offset,
                clip_length: clip.length_frames(),
            });
        }
        if clip.envelope.contains_key(&point.frame_offset) {
            return Err(PitchFormantError::DuplicateEnvelopeFrame {
                clip_id: clip_id.to_string(),
                frame_offset: point.frame_offset,
            });
        }
        if clip.envelope.len() >= limit {
            return Err(PitchFormantError::EnvelopePointLimitExceeded {
                clip_id: clip_id.to_string(),
                limit,
            });
        }
        clip.envelope.insert(point.frame_offset, point);
        clip.revision = clip.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_clip(&mut self, clip_id: &ClipId) -> Result<PitchFormantMeta, PitchFormantError> {
        let locked = self
            .clips
            .get(clip_id)
            .ok_or_else(|| PitchFormantError::ClipNotFound {
                clip_id: clip_id.to_string(),
            })?
            .locked;
        if locked {
            return Err(PitchFormantError::ClipLocked {
                clip_id: clip_id.to_string(),
            });
        }
        self.clips
            .remove(clip_id)
            .ok_or_else(|| PitchFormantError::ClipNotFound {
                clip_id: clip_id.to_string(),
            })
    }

    pub fn resolve_clip_plan(
        &self,
        clip_id: &ClipId,
    ) -> Result<ResolvedFormantPlan, PitchFormantError> {
        let clip = self
            .clips
            .get(clip_id)
            .ok_or_else(|| PitchFormantError::ClipNotFound {
                clip_id: clip_id.to_string(),
            })?;
        resolve_meta_with_policy(clip, &self.policy)
    }

    pub fn resolve_all_plans(
        &self,
    ) -> Result<BTreeMap<ClipId, ResolvedFormantPlan>, PitchFormantError> {
        let mut plans = BTreeMap::new();
        for (id, meta) in &self.clips {
            plans.insert(id.clone(), resolve_meta_with_policy(meta, &self.policy)?);
        }
        Ok(plans)
    }

    pub fn audit(&self) -> MetadataAuditReport {
        let mut findings = Vec::new();
        let mut locked_clips = 0usize;
        let mut formant_enabled_clips = 0usize;
        let mut critical_count = 0usize;
        let mut warning_count = 0usize;
        let mut info_count = 0usize;

        for (id, clip) in &self.clips {
            if clip.locked {
                locked_clips += 1;
            }
            if clip.formant_mode.requires_formant_support() {
                formant_enabled_clips += 1;
            }
            if let Err(err) = clip.validate() {
                critical_count += 1;
                findings.push(MetadataAuditFinding {
                    severity: MetadataAuditSeverity::Critical,
                    clip_id: Some(id.clone()),
                    code: "META_INVALID".to_string(),
                    message_zh: err.to_string(),
                });
                continue;
            }
            let cap = clip.algorithm.capability();
            if clip.formant_mode.requires_formant_support() && !cap.supports_formant_preserve {
                critical_count += 1;
                findings.push(MetadataAuditFinding {
                    severity: MetadataAuditSeverity::Critical,
                    clip_id: Some(id.clone()),
                    code: "ALGO_NO_FORMANT".to_string(),
                    message_zh: format!(
                        "片段“{id}”算法“{}”不支持共振峰保持",
                        clip.algorithm.label_zh()
                    ),
                });
            }
            if self.policy.enforce_vocal_formant_preserve
                && matches!(
                    clip.content_profile,
                    ContentProfile::VocalSolo
                        | ContentProfile::VocalChoir
                        | ContentProfile::SpeechDialogue
                )
                && clip.pitch_shift_cents.abs() >= self.policy.warn_pitch_threshold_cents
                && !clip.formant_mode.requires_formant_support()
            {
                warning_count += 1;
                findings.push(MetadataAuditFinding {
                    severity: MetadataAuditSeverity::Warning,
                    clip_id: Some(id.clone()),
                    code: "VOCAL_NO_FORMANT_GUARD".to_string(),
                    message_zh: format!(
                        "人声或对白片段“{id}”变调幅度达到 {} 音分，但未启用共振峰保持",
                        clip.pitch_shift_cents.abs()
                    ),
                });
            }
            let est_latency = clip.window_spec.estimated_latency_samples(clip.algorithm);
            if est_latency > self.policy.realtime_latency_budget_samples {
                warning_count += 1;
                findings.push(MetadataAuditFinding {
                    severity: MetadataAuditSeverity::Warning,
                    clip_id: Some(id.clone()),
                    code: "LATENCY_BUDGET_HIGH".to_string(),
                    message_zh: format!(
                        "片段“{id}”预估延迟 {est_latency} 采样超出实时预算 {} 采样",
                        self.policy.realtime_latency_budget_samples
                    ),
                });
            }
            if clip.formant_mode == FormantPreserveMode::LockedHzAnchor
                && clip.anchor_freq_hz.is_none()
            {
                warning_count += 1;
                findings.push(MetadataAuditFinding {
                    severity: MetadataAuditSeverity::Warning,
                    clip_id: Some(id.clone()),
                    code: "ANCHOR_HZ_MISSING".to_string(),
                    message_zh: format!("片段“{id}”使用锚定频率模式但未设置 anchor_freq_hz"),
                });
            }
            if !clip.envelope.is_empty() {
                info_count += 1;
                findings.push(MetadataAuditFinding {
                    severity: MetadataAuditSeverity::Info,
                    clip_id: Some(id.clone()),
                    code: "ENVELOPE_ACTIVE".to_string(),
                    message_zh: format!(
                        "片段“{id}”包含 {} 个共振峰自动化包络控制点",
                        clip.envelope.len()
                    ),
                });
            }
        }

        let penalty = (critical_count.saturating_mul(2500))
            .saturating_add(warning_count.saturating_mul(500))
            .min(usize::from(MAX_BPS));
        let compliance_bps = MAX_BPS.saturating_sub(penalty as u16);

        MetadataAuditReport {
            total_clips: self.clips.len(),
            locked_clips,
            formant_enabled_clips,
            info_count,
            warning_count,
            critical_count,
            compliance_bps,
            state_checksum: self.state_checksum(),
            findings,
        }
    }

    pub fn state_checksum(&self) -> u64 {
        compute_clips_checksum(&self.clips)
    }

    pub fn create_snapshot(&self, label: &str) -> Result<ClipMetaSnapshot, PitchFormantError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(PitchFormantError::EmptyIdentifier {
                field: "快照标签".to_string(),
            });
        }
        let checksum = compute_clips_checksum(&self.clips);
        Ok(ClipMetaSnapshot {
            schema_version: SUPPORTED_SCHEMA_VERSION,
            label: trimmed.to_string(),
            clips: self.clips.clone(),
            checksum,
        })
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &ClipMetaSnapshot,
    ) -> Result<(), PitchFormantError> {
        snapshot.verify()?;
        self.clips = snapshot.clips.clone();
        Ok(())
    }
}

pub fn diff_snapshots(before: &ClipMetaSnapshot, after: &ClipMetaSnapshot) -> SnapshotDiff {
    let mut added_clips = BTreeSet::new();
    let mut removed_clips = BTreeSet::new();
    let mut modified_clips = BTreeSet::new();
    let mut unchanged_count = 0usize;

    for id in before.clips.keys() {
        if !after.clips.contains_key(id) {
            removed_clips.insert(id.clone());
        }
    }
    for (id, after_meta) in &after.clips {
        match before.clips.get(id) {
            None => {
                added_clips.insert(id.clone());
            }
            Some(before_meta) => {
                if before_meta.fingerprint() != after_meta.fingerprint() {
                    modified_clips.insert(id.clone());
                } else {
                    unchanged_count += 1;
                }
            }
        }
    }
    SnapshotDiff {
        added_clips,
        removed_clips,
        modified_clips,
        unchanged_count,
    }
}

pub fn resolve_meta_with_policy(
    clip: &PitchFormantMeta,
    policy: &EvaluationPolicy,
) -> Result<ResolvedFormantPlan, PitchFormantError> {
    clip.validate()?;
    let mut adjustments_zh = Vec::new();
    let mut effective_algorithm = clip.algorithm;
    let mut effective_formant_mode = clip.formant_mode;
    let mut effective_pitch_cents = clip.pitch_shift_cents;
    let mut effective_formant_cents = clip.formant_shift_cents;
    let mut effective_preserve_strength_bps = clip.preserve_strength_bps;
    let mut effective_stereo_link_bps = clip.stereo_link_bps;

    let cap = effective_algorithm.capability();
    if effective_formant_mode.requires_formant_support() && !cap.supports_formant_preserve {
        match policy.conflict_policy {
            ConflictResolutionPolicy::RejectOnConflict => {
                return Err(PitchFormantError::UnsupportedFormantAlgorithm {
                    algorithm: effective_algorithm,
                    mode: effective_formant_mode,
                });
            }
            ConflictResolutionPolicy::PreferFormantStability
            | ConflictResolutionPolicy::ClampToSafeBounds => {
                let fallback = clip.content_profile.recommended_algorithm();
                effective_algorithm = if fallback.capability().supports_formant_preserve {
                    fallback
                } else {
                    PitchAlgorithm::ElastiquePro
                };
                adjustments_zh.push(format!(
                    "原算法不支持共振峰保持，已切换为“{}”",
                    effective_algorithm.label_zh()
                ));
            }
            ConflictResolutionPolicy::PreferPitchAccuracy => {
                effective_formant_mode = FormantPreserveMode::Disabled;
                effective_preserve_strength_bps = 0;
                adjustments_zh.push("优先音高精确，已关闭共振峰保持".to_string());
            }
        }
    }

    let eff_cap = effective_algorithm.capability();
    if matches!(effective_formant_mode, FormantPreserveMode::LockedHzAnchor)
        && !eff_cap.supports_locked_anchor
    {
        match policy.conflict_policy {
            ConflictResolutionPolicy::RejectOnConflict => {
                return Err(PitchFormantError::UnsupportedFormantAlgorithm {
                    algorithm: effective_algorithm,
                    mode: effective_formant_mode,
                });
            }
            _ => {
                effective_formant_mode = FormantPreserveMode::FullPreserve;
                adjustments_zh.push("当前算法不支持锚定频率模式，已降级为完全保持".to_string());
            }
        }
    }

    if !eff_cap.supports_stereo_link && effective_stereo_link_bps > 0 {
        effective_stereo_link_bps = 0;
        adjustments_zh.push("当前算法不支持立体声联动，已置为 0 基点".to_string());
    }

    let pitch_min = eff_cap.min_pitch_cents.max(-policy.max_abs_pitch_cents);
    let pitch_max = eff_cap.max_pitch_cents.min(policy.max_abs_pitch_cents);
    if effective_pitch_cents < pitch_min || effective_pitch_cents > pitch_max {
        if policy.conflict_policy == ConflictResolutionPolicy::RejectOnConflict {
            return Err(PitchFormantError::InvalidPitchShift {
                cents: effective_pitch_cents,
                min_cents: pitch_min,
                max_cents: pitch_max,
            });
        }
        let clamped = effective_pitch_cents.clamp(pitch_min, pitch_max);
        adjustments_zh.push(format!(
            "变调音分由 {effective_pitch_cents} 钳制为 {clamped}"
        ));
        effective_pitch_cents = clamped;
    }

    let formant_min = eff_cap.min_formant_cents.max(-policy.max_abs_formant_cents);
    let formant_max = eff_cap.max_formant_cents.min(policy.max_abs_formant_cents);
    if effective_formant_cents < formant_min || effective_formant_cents > formant_max {
        if policy.conflict_policy == ConflictResolutionPolicy::RejectOnConflict {
            return Err(PitchFormantError::InvalidFormantShift {
                cents: effective_formant_cents,
                min_cents: formant_min,
                max_cents: formant_max,
            });
        }
        let clamped = effective_formant_cents.clamp(formant_min, formant_max);
        adjustments_zh.push(format!(
            "共振峰偏移由 {effective_formant_cents} 钳制为 {clamped}"
        ));
        effective_formant_cents = clamped;
    }

    let estimated_latency_samples = clip
        .window_spec
        .estimated_latency_samples(effective_algorithm);
    if estimated_latency_samples > policy.realtime_latency_budget_samples
        && policy.conflict_policy == ConflictResolutionPolicy::RejectOnConflict
    {
        return Err(PitchFormantError::RealtimeLatencyBudgetExceeded {
            estimated_samples: estimated_latency_samples,
            budget_samples: policy.realtime_latency_budget_samples,
        });
    }

    let estimated_latency_us = estimated_latency_samples
        .saturating_mul(1_000_000)
        .checked_div(u64::from(clip.sample_rate_hz))
        .unwrap_or(0);
    let estimated_cpu_bps = eff_cap
        .cpu_cost_bps
        .saturating_mul(clip.quality_tier.cpu_multiplier_bps())
        / u32::from(MAX_BPS);

    let residual_formant_drift_cents = match effective_formant_mode {
        FormantPreserveMode::Disabled => effective_pitch_cents,
        FormantPreserveMode::FullPreserve | FormantPreserveMode::LockedHzAnchor => {
            let unpreserved = i32::from(MAX_BPS.saturating_sub(effective_preserve_strength_bps));
            ((i64::from(effective_pitch_cents) * i64::from(unpreserved)) / i64::from(MAX_BPS))
                as i32
                + effective_formant_cents
        }
        FormantPreserveMode::AdaptiveBlend => {
            let unpreserved = i32::from(MAX_BPS.saturating_sub(effective_preserve_strength_bps));
            let base = ((i64::from(effective_pitch_cents) * i64::from(unpreserved))
                / i64::from(MAX_BPS)) as i32;
            base + effective_formant_cents / 2
        }
        FormantPreserveMode::ShiftRelative => effective_formant_cents,
    };

    Ok(ResolvedFormantPlan {
        clip_id: clip.clip_id.clone(),
        effective_algorithm,
        effective_formant_mode,
        effective_pitch_cents,
        effective_formant_cents,
        effective_preserve_strength_bps,
        effective_stereo_link_bps,
        estimated_latency_samples,
        estimated_latency_us,
        estimated_cpu_bps,
        residual_formant_drift_cents,
        adjustments_zh,
    })
}

pub fn cents_to_ratio(cents: i32) -> f64 {
    2.0_f64.powf(f64::from(cents) / 1200.0)
}

fn apply_tension(t: f64, tension_bps: i16) -> f64 {
    let clamped_t = t.clamp(0.0, 1.0);
    let norm = (f64::from(tension_bps) / f64::from(MAX_BPS)).clamp(-1.0, 1.0);
    if norm.abs() < 1e-6 {
        return clamped_t;
    }
    let exp = if norm > 0.0 {
        1.0 + norm * 2.0
    } else {
        1.0 / (1.0 - norm * 2.0)
    };
    clamped_t.powf(exp)
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), PitchFormantError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(PitchFormantError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn compute_clips_checksum(clips: &BTreeMap<ClipId, PitchFormantMeta>) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    for (id, meta) in clips {
        h = hash_str(h, id.as_str());
        h = hash_u64(h, meta.fingerprint());
    }
    h
}

fn hash_bytes(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(FNV1A_PRIME);
    }
    h
}

fn hash_str(h: u64, s: &str) -> u64 {
    let h = hash_u64(h, s.len() as u64);
    hash_bytes(h, s.as_bytes())
}

fn hash_u8(h: u64, v: u8) -> u64 {
    hash_bytes(h, &[v])
}

fn hash_u16(h: u64, v: u16) -> u64 {
    hash_bytes(h, &v.to_le_bytes())
}

fn hash_i16(h: u64, v: i16) -> u64 {
    hash_bytes(h, &v.to_le_bytes())
}

fn hash_u32(h: u64, v: u32) -> u64 {
    hash_bytes(h, &v.to_le_bytes())
}

fn hash_i32(h: u64, v: i32) -> u64 {
    hash_bytes(h, &v.to_le_bytes())
}

fn hash_u64(h: u64, v: u64) -> u64 {
    hash_bytes(h, &v.to_le_bytes())
}

fn hash_opt_u32(mut h: u64, v: Option<u32>) -> u64 {
    match v {
        Some(val) => {
            h = hash_u8(h, 1);
            hash_u32(h, val)
        }
        None => hash_u8(h, 0),
    }
}

#[cfg(test)]
mod tests;
