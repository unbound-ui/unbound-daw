use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const SCHEMA_VERSION: &str = "master_bus_compliance_spec_v1";
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;
pub const MAX_STEM_SLOTS: usize = 64;
pub const MAX_DITHER_STAGES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeliveryTargetKind {
    StreamingSpotifyStandard,
    StreamingSpotifyLoud,
    StreamingAppleMusic,
    StreamingYouTube,
    StreamingTidalHiFi,
    StreamingAmazonMusic,
    BroadcastEbuR128,
    BroadcastAtscA85,
    PhysicalRedBookCd,
    PodcastStereo,
    PodcastMono,
}

impl DeliveryTargetKind {
    pub const ALL: [DeliveryTargetKind; 11] = [
        Self::StreamingSpotifyStandard,
        Self::StreamingSpotifyLoud,
        Self::StreamingAppleMusic,
        Self::StreamingYouTube,
        Self::StreamingTidalHiFi,
        Self::StreamingAmazonMusic,
        Self::BroadcastEbuR128,
        Self::BroadcastAtscA85,
        Self::PhysicalRedBookCd,
        Self::PodcastStereo,
        Self::PodcastMono,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::StreamingSpotifyStandard => "streaming_spotify_standard",
            Self::StreamingSpotifyLoud => "streaming_spotify_loud",
            Self::StreamingAppleMusic => "streaming_apple_music",
            Self::StreamingYouTube => "streaming_youtube",
            Self::StreamingTidalHiFi => "streaming_tidal_hifi",
            Self::StreamingAmazonMusic => "streaming_amazon_music",
            Self::BroadcastEbuR128 => "broadcast_ebu_r128",
            Self::BroadcastAtscA85 => "broadcast_atsc_a85",
            Self::PhysicalRedBookCd => "physical_red_book_cd",
            Self::PodcastStereo => "podcast_stereo",
            Self::PodcastMono => "podcast_mono",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StreamingSpotifyStandard => "流媒体 Spotify 标准档",
            Self::StreamingSpotifyLoud => "流媒体 Spotify 高响度档",
            Self::StreamingAppleMusic => "流媒体 Apple Music",
            Self::StreamingYouTube => "流媒体 YouTube",
            Self::StreamingTidalHiFi => "流媒体 Tidal HiFi",
            Self::StreamingAmazonMusic => "流媒体 Amazon Music",
            Self::BroadcastEbuR128 => "广播电视 EBU R128",
            Self::BroadcastAtscA85 => "广播电视 ATSC A/85",
            Self::PhysicalRedBookCd => "物理发行 Red Book CD",
            Self::PodcastStereo => "播客 立体声",
            Self::PodcastMono => "播客 单声道",
        }
    }

    pub fn profile(self) -> LoudnessProfile {
        match self {
            Self::StreamingSpotifyStandard => LoudnessProfile {
                target: self,
                integrated_lufs_target: -14.0,
                integrated_lufs_tolerance: 1.0,
                short_term_max_lufs_limit: -11.0,
                true_peak_dbtp_limit: -1.0,
                lra_min_lu: 4.0,
                lra_max_lu: 18.0,
                dc_offset_max_abs: 0.001,
                leading_silence_min_ms: 50.0,
                leading_silence_max_ms: 1500.0,
                trailing_silence_min_ms: 100.0,
                trailing_silence_max_ms: 3000.0,
                silence_threshold_dbfs: -60.0,
            },
            Self::StreamingSpotifyLoud => LoudnessProfile {
                target: self,
                integrated_lufs_target: -11.0,
                integrated_lufs_tolerance: 1.0,
                short_term_max_lufs_limit: -8.0,
                true_peak_dbtp_limit: -2.0,
                lra_min_lu: 3.0,
                lra_max_lu: 16.0,
                dc_offset_max_abs: 0.001,
                leading_silence_min_ms: 50.0,
                leading_silence_max_ms: 1500.0,
                trailing_silence_min_ms: 100.0,
                trailing_silence_max_ms: 3000.0,
                silence_threshold_dbfs: -60.0,
            },
            Self::StreamingAppleMusic => LoudnessProfile {
                target: self,
                integrated_lufs_target: -16.0,
                integrated_lufs_tolerance: 1.0,
                short_term_max_lufs_limit: -12.0,
                true_peak_dbtp_limit: -1.0,
                lra_min_lu: 4.0,
                lra_max_lu: 20.0,
                dc_offset_max_abs: 0.001,
                leading_silence_min_ms: 50.0,
                leading_silence_max_ms: 1500.0,
                trailing_silence_min_ms: 100.0,
                trailing_silence_max_ms: 3000.0,
                silence_threshold_dbfs: -60.0,
            },
            Self::StreamingYouTube => LoudnessProfile {
                target: self,
                integrated_lufs_target: -14.0,
                integrated_lufs_tolerance: 1.0,
                short_term_max_lufs_limit: -10.5,
                true_peak_dbtp_limit: -1.0,
                lra_min_lu: 4.0,
                lra_max_lu: 18.0,
                dc_offset_max_abs: 0.001,
                leading_silence_min_ms: 50.0,
                leading_silence_max_ms: 1500.0,
                trailing_silence_min_ms: 100.0,
                trailing_silence_max_ms: 3000.0,
                silence_threshold_dbfs: -60.0,
            },
            Self::StreamingTidalHiFi => LoudnessProfile {
                target: self,
                integrated_lufs_target: -14.0,
                integrated_lufs_tolerance: 1.0,
                short_term_max_lufs_limit: -10.5,
                true_peak_dbtp_limit: -1.0,
                lra_min_lu: 4.0,
                lra_max_lu: 20.0,
                dc_offset_max_abs: 0.001,
                leading_silence_min_ms: 50.0,
                leading_silence_max_ms: 1500.0,
                trailing_silence_min_ms: 100.0,
                trailing_silence_max_ms: 3000.0,
                silence_threshold_dbfs: -60.0,
            },
            Self::StreamingAmazonMusic => LoudnessProfile {
                target: self,
                integrated_lufs_target: -14.0,
                integrated_lufs_tolerance: 1.0,
                short_term_max_lufs_limit: -10.5,
                true_peak_dbtp_limit: -2.0,
                lra_min_lu: 4.0,
                lra_max_lu: 18.0,
                dc_offset_max_abs: 0.001,
                leading_silence_min_ms: 50.0,
                leading_silence_max_ms: 1500.0,
                trailing_silence_min_ms: 100.0,
                trailing_silence_max_ms: 3000.0,
                silence_threshold_dbfs: -60.0,
            },
            Self::BroadcastEbuR128 => LoudnessProfile {
                target: self,
                integrated_lufs_target: -23.0,
                integrated_lufs_tolerance: 0.5,
                short_term_max_lufs_limit: -18.0,
                true_peak_dbtp_limit: -1.0,
                lra_min_lu: 4.0,
                lra_max_lu: 15.0,
                dc_offset_max_abs: 0.0005,
                leading_silence_min_ms: 100.0,
                leading_silence_max_ms: 2000.0,
                trailing_silence_min_ms: 200.0,
                trailing_silence_max_ms: 3000.0,
                silence_threshold_dbfs: -60.0,
            },
            Self::BroadcastAtscA85 => LoudnessProfile {
                target: self,
                integrated_lufs_target: -24.0,
                integrated_lufs_tolerance: 0.5,
                short_term_max_lufs_limit: -19.0,
                true_peak_dbtp_limit: -2.0,
                lra_min_lu: 4.0,
                lra_max_lu: 15.0,
                dc_offset_max_abs: 0.0005,
                leading_silence_min_ms: 100.0,
                leading_silence_max_ms: 2000.0,
                trailing_silence_min_ms: 200.0,
                trailing_silence_max_ms: 3000.0,
                silence_threshold_dbfs: -60.0,
            },
            Self::PhysicalRedBookCd => LoudnessProfile {
                target: self,
                integrated_lufs_target: -9.0,
                integrated_lufs_tolerance: 1.5,
                short_term_max_lufs_limit: -6.0,
                true_peak_dbtp_limit: -0.3,
                lra_min_lu: 2.0,
                lra_max_lu: 12.0,
                dc_offset_max_abs: 0.001,
                leading_silence_min_ms: 100.0,
                leading_silence_max_ms: 2000.0,
                trailing_silence_min_ms: 200.0,
                trailing_silence_max_ms: 4000.0,
                silence_threshold_dbfs: -70.0,
            },
            Self::PodcastStereo => LoudnessProfile {
                target: self,
                integrated_lufs_target: -16.0,
                integrated_lufs_tolerance: 1.0,
                short_term_max_lufs_limit: -12.0,
                true_peak_dbtp_limit: -1.0,
                lra_min_lu: 3.0,
                lra_max_lu: 14.0,
                dc_offset_max_abs: 0.001,
                leading_silence_min_ms: 100.0,
                leading_silence_max_ms: 2500.0,
                trailing_silence_min_ms: 250.0,
                trailing_silence_max_ms: 4000.0,
                silence_threshold_dbfs: -55.0,
            },
            Self::PodcastMono => LoudnessProfile {
                target: self,
                integrated_lufs_target: -19.0,
                integrated_lufs_tolerance: 1.0,
                short_term_max_lufs_limit: -15.0,
                true_peak_dbtp_limit: -1.0,
                lra_min_lu: 3.0,
                lra_max_lu: 14.0,
                dc_offset_max_abs: 0.001,
                leading_silence_min_ms: 100.0,
                leading_silence_max_ms: 2500.0,
                trailing_silence_min_ms: 250.0,
                trailing_silence_max_ms: 4000.0,
                silence_threshold_dbfs: -55.0,
            },
        }
    }

    pub fn requires_cd_16bit_target(self) -> bool {
        self == Self::PhysicalRedBookCd
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessProfile {
    pub target: DeliveryTargetKind,
    pub integrated_lufs_target: f64,
    pub integrated_lufs_tolerance: f64,
    pub short_term_max_lufs_limit: f64,
    pub true_peak_dbtp_limit: f64,
    pub lra_min_lu: f64,
    pub lra_max_lu: f64,
    pub dc_offset_max_abs: f64,
    pub leading_silence_min_ms: f64,
    pub leading_silence_max_ms: f64,
    pub trailing_silence_min_ms: f64,
    pub trailing_silence_max_ms: f64,
    pub silence_threshold_dbfs: f64,
}

impl LoudnessProfile {
    pub fn validate(&self) -> Result<(), ComplianceError> {
        ensure_finite(self.integrated_lufs_target, "目标积分响度")?;
        ensure_finite(self.integrated_lufs_tolerance, "积分响度容差")?;
        ensure_finite(self.short_term_max_lufs_limit, "短时最大响度上限")?;
        ensure_finite(self.true_peak_dbtp_limit, "真峰值上限")?;
        ensure_finite(self.lra_min_lu, "响度范围下限")?;
        ensure_finite(self.lra_max_lu, "响度范围上限")?;
        ensure_finite(self.dc_offset_max_abs, "直流偏移上限")?;
        ensure_finite(self.leading_silence_min_ms, "头静音下限")?;
        ensure_finite(self.leading_silence_max_ms, "头静音上限")?;
        ensure_finite(self.trailing_silence_min_ms, "尾静音下限")?;
        ensure_finite(self.trailing_silence_max_ms, "尾静音上限")?;
        ensure_finite(self.silence_threshold_dbfs, "静音检测阈值")?;

        if self.integrated_lufs_tolerance < 0.0 {
            return Err(ComplianceError::InvalidProfile {
                reason: String::from("积分响度容差不得为负数"),
            });
        }
        if self.lra_min_lu < 0.0 || self.lra_min_lu > self.lra_max_lu {
            return Err(ComplianceError::InvalidProfile {
                reason: String::from("响度范围下限不得为负且不得大于上限"),
            });
        }
        if self.dc_offset_max_abs <= 0.0 || self.dc_offset_max_abs > 1.0 {
            return Err(ComplianceError::InvalidProfile {
                reason: String::from("直流偏移上限必须位于 (0.0, 1.0] 区间内"),
            });
        }
        if self.leading_silence_min_ms < 0.0
            || self.leading_silence_min_ms > self.leading_silence_max_ms
        {
            return Err(ComplianceError::InvalidProfile {
                reason: String::from("头静音时长区间非法"),
            });
        }
        if self.trailing_silence_min_ms < 0.0
            || self.trailing_silence_min_ms > self.trailing_silence_max_ms
        {
            return Err(ComplianceError::InvalidProfile {
                reason: String::from("尾静音时长区间非法"),
            });
        }
        if self.silence_threshold_dbfs >= 0.0 {
            return Err(ComplianceError::InvalidProfile {
                reason: String::from("静音检测阈值必须小于 0 dBFS"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ComplianceVerdict {
    Pass,
    Warn,
    Fail,
}

impl ComplianceVerdict {
    pub fn id(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Warn => "warn",
            Self::Fail => "fail",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pass => "通过",
            Self::Warn => "警告",
            Self::Fail => "不通过",
        }
    }

    pub fn to_severity(self) -> DiagnosticSeverity {
        match self {
            Self::Pass => DiagnosticSeverity::Info,
            Self::Warn => DiagnosticSeverity::Warning,
            Self::Fail => DiagnosticSeverity::Blocker,
        }
    }

    pub fn from_severity(severity: DiagnosticSeverity) -> Self {
        match severity {
            DiagnosticSeverity::Info => Self::Pass,
            DiagnosticSeverity::Warning => Self::Warn,
            DiagnosticSeverity::Blocker => Self::Fail,
        }
    }

    pub fn blocks_release(self) -> bool {
        self == Self::Fail
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Blocker,
}

impl DiagnosticSeverity {
    pub fn id(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Blocker => "blocker",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Blocker => "阻断",
        }
    }

    pub fn rank_desc(self) -> u8 {
        match self {
            Self::Blocker => 0,
            Self::Warning => 1,
            Self::Info => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticCode {
    IntegratedLufsOutOfRange,
    ShortTermMaxExceeded,
    TruePeakExceeded,
    LoudnessRangeTooNarrow,
    LoudnessRangeTooWide,
    DcOffsetExceeded,
    LeadingSilenceTooShort,
    LeadingSilenceTooLong,
    TrailingSilenceTooShort,
    TrailingSilenceTooLong,
    StemSpreadExceeded,
    StemMasterDeltaExceeded,
    StemDurationDriftExceeded,
    StemTruePeakExceeded,
    StemDcOffsetExceeded,
    DoubleDitherDetected,
    MissingTpdfDitherFor16Bit,
    MissingTpdfDitherFor24Bit,
    DitherChainDiscontinuous,
    UnnecessaryDitherOnUpsample,
    IncompatibleTargetBitDepth,
}

impl DiagnosticCode {
    pub fn id(self) -> &'static str {
        match self {
            Self::IntegratedLufsOutOfRange => "integrated_lufs_out_of_range",
            Self::ShortTermMaxExceeded => "short_term_max_exceeded",
            Self::TruePeakExceeded => "true_peak_exceeded",
            Self::LoudnessRangeTooNarrow => "loudness_range_too_narrow",
            Self::LoudnessRangeTooWide => "loudness_range_too_wide",
            Self::DcOffsetExceeded => "dc_offset_exceeded",
            Self::LeadingSilenceTooShort => "leading_silence_too_short",
            Self::LeadingSilenceTooLong => "leading_silence_too_long",
            Self::TrailingSilenceTooShort => "trailing_silence_too_short",
            Self::TrailingSilenceTooLong => "trailing_silence_too_long",
            Self::StemSpreadExceeded => "stem_spread_exceeded",
            Self::StemMasterDeltaExceeded => "stem_master_delta_exceeded",
            Self::StemDurationDriftExceeded => "stem_duration_drift_exceeded",
            Self::StemTruePeakExceeded => "stem_true_peak_exceeded",
            Self::StemDcOffsetExceeded => "stem_dc_offset_exceeded",
            Self::DoubleDitherDetected => "double_dither_detected",
            Self::MissingTpdfDitherFor16Bit => "missing_tpdf_dither_for_16bit",
            Self::MissingTpdfDitherFor24Bit => "missing_tpdf_dither_for_24bit",
            Self::DitherChainDiscontinuous => "dither_chain_discontinuous",
            Self::UnnecessaryDitherOnUpsample => "unnecessary_dither_on_upsample",
            Self::IncompatibleTargetBitDepth => "incompatible_target_bit_depth",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceDiagnostic {
    pub code: DiagnosticCode,
    pub severity: DiagnosticSeverity,
    pub subject_id: String,
    pub metric_name: String,
    pub measured_value: f64,
    pub limit_value: f64,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleBitDepth {
    Int16,
    Int24,
    Float32,
    Float64,
}

impl SampleBitDepth {
    pub fn bits(self) -> u8 {
        match self {
            Self::Int16 => 16,
            Self::Int24 => 24,
            Self::Float32 => 32,
            Self::Float64 => 64,
        }
    }

    pub fn is_integer_pcm(self) -> bool {
        matches!(self, Self::Int16 | Self::Int24)
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Int16 => "int16",
            Self::Int24 => "int24",
            Self::Float32 => "float32",
            Self::Float64 => "float64",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DitherAlgorithm {
    None,
    Rpdf,
    Tpdf,
    NoiseShapedTpdf,
}

impl DitherAlgorithm {
    pub fn is_applied(self) -> bool {
        self != Self::None
    }

    pub fn is_tpdf_family(self) -> bool {
        matches!(self, Self::Tpdf | Self::NoiseShapedTpdf)
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Rpdf => "rpdf",
            Self::Tpdf => "tpdf",
            Self::NoiseShapedTpdf => "noise_shaped_tpdf",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DitherStage {
    pub from_depth: SampleBitDepth,
    pub to_depth: SampleBitDepth,
    pub algorithm: DitherAlgorithm,
    pub noise_shaping_enabled: bool,
    pub stage_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitDepthConversionPlan {
    pub source_depth: SampleBitDepth,
    pub target_depth: SampleBitDepth,
    pub prior_dither_count: u8,
    pub stages: Vec<DitherStage>,
}

impl BitDepthConversionPlan {
    pub fn total_dither_applications(&self) -> u32 {
        let stage_count = self
            .stages
            .iter()
            .filter(|stage| stage.algorithm.is_applied())
            .count() as u32;
        u32::from(self.prior_dither_count).saturating_add(stage_count)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MasterBusMeasurement {
    pub track_id: String,
    pub integrated_lufs: f64,
    pub short_term_max_lufs: f64,
    pub true_peak_dbtp: f64,
    pub loudness_range_lu: f64,
    pub dc_offset_abs: f64,
    pub leading_silence_ms: f64,
    pub trailing_silence_ms: f64,
    pub duration_ms: f64,
    pub sample_rate_hz: u32,
    pub bit_depth_plan: BitDepthConversionPlan,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemMeasurement {
    pub stem_id: String,
    pub stem_role: String,
    pub integrated_lufs: f64,
    pub short_term_max_lufs: f64,
    pub true_peak_dbtp: f64,
    pub loudness_range_lu: f64,
    pub dc_offset_abs: f64,
    pub duration_ms: f64,
    pub leading_silence_ms: f64,
    pub trailing_silence_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemConsistencyPolicy {
    pub max_integrated_spread_lu: f64,
    pub max_master_delta_lu: f64,
    pub max_duration_drift_ms: f64,
    pub require_non_empty_stems: bool,
}

impl Default for StemConsistencyPolicy {
    fn default() -> Self {
        Self {
            max_integrated_spread_lu: 6.0,
            max_master_delta_lu: 12.0,
            max_duration_drift_ms: 5.0,
            require_non_empty_stems: false,
        }
    }
}

impl StemConsistencyPolicy {
    pub fn validate(&self) -> Result<(), ComplianceError> {
        ensure_finite(self.max_integrated_spread_lu, "分轨响度离散上限")?;
        ensure_finite(self.max_master_delta_lu, "分轨相对母带偏差上限")?;
        ensure_finite(self.max_duration_drift_ms, "分轨时长漂移上限")?;
        if self.max_integrated_spread_lu < 0.0
            || self.max_master_delta_lu < 0.0
            || self.max_duration_drift_ms < 0.0
        {
            return Err(ComplianceError::InvalidPolicy {
                reason: String::from("分轨一致性策略阈值不得为负数"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComplianceError {
    EmptyTrackId,
    EmptyStemId,
    DuplicateStemId { stem_id: String },
    TooManyStems { count: usize, max: usize },
    EmptyStemsRequired,
    TooManyDitherStages { count: usize, max: usize },
    InvalidSampleRate { sample_rate_hz: u32 },
    NonFiniteMetric { field: String },
    NegativeDuration { field: String },
    InvalidProfile { reason: String },
    InvalidPolicy { reason: String },
}

impl fmt::Display for ComplianceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackId => write!(f, "母带音轨标识不能为空"),
            Self::EmptyStemId => write!(f, "分轨标识不能为空"),
            Self::DuplicateStemId { stem_id } => {
                write!(f, "存在重复的分轨标识：{stem_id}")
            }
            Self::TooManyStems { count, max } => {
                write!(f, "分轨数量 {count} 超过上限 {max}")
            }
            Self::EmptyStemsRequired => write!(f, "当前策略要求至少提供一条分轨测量数据"),
            Self::TooManyDitherStages { count, max } => {
                write!(f, "位深转换抖动阶段数 {count} 超过上限 {max}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "非法采样率：{sample_rate_hz} Hz")
            }
            Self::NonFiniteMetric { field } => {
                write!(f, "指标 {field} 包含非有限数值（NaN 或 Inf）")
            }
            Self::NegativeDuration { field } => {
                write!(f, "时长指标 {field} 不得为负数")
            }
            Self::InvalidProfile { reason } => {
                write!(f, "目标响度档案配置无效：{reason}")
            }
            Self::InvalidPolicy { reason } => {
                write!(f, "分轨一致性策略配置无效：{reason}")
            }
        }
    }
}

impl Error for ComplianceError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceAuditReport {
    pub schema_version: &'static str,
    pub track_id: String,
    pub target_profile: DeliveryTargetKind,
    pub verdict: ComplianceVerdict,
    pub release_blocked: bool,
    pub blocker_count: usize,
    pub warning_count: usize,
    pub summary_metrics: BTreeMap<String, String>,
    pub stem_metrics: BTreeMap<String, String>,
    pub diagnostics: Vec<ComplianceDiagnostic>,
    pub fnv1a64_digest: u64,
    pub fnv1a64_hex: String,
}

impl ComplianceAuditReport {
    pub fn canonical_payload(&self) -> String {
        let mut out = String::new();
        out.push('{');
        push_json_kv_str(&mut out, "schema_version", self.schema_version, true);
        push_json_kv_str(&mut out, "track_id", &self.track_id, false);
        push_json_kv_str(&mut out, "target_profile", self.target_profile.id(), false);
        push_json_kv_str(&mut out, "verdict", self.verdict.id(), false);
        push_json_kv_bool(&mut out, "release_blocked", self.release_blocked);
        push_json_kv_usize(&mut out, "blocker_count", self.blocker_count);
        push_json_kv_usize(&mut out, "warning_count", self.warning_count);
        out.push_str(",\"summary_metrics\":");
        push_json_btree_map(&mut out, &self.summary_metrics);
        out.push_str(",\"stem_metrics\":");
        push_json_btree_map(&mut out, &self.stem_metrics);
        out.push_str(",\"diagnostics\":[");
        for (idx, item) in self.diagnostics.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('{');
            push_json_kv_str(&mut out, "code", item.code.id(), true);
            push_json_kv_str(&mut out, "severity", item.severity.id(), false);
            push_json_kv_str(&mut out, "subject_id", &item.subject_id, false);
            push_json_kv_str(&mut out, "metric_name", &item.metric_name, false);
            push_json_kv_str(
                &mut out,
                "measured_value",
                &format_fixed_3(item.measured_value),
                false,
            );
            push_json_kv_str(
                &mut out,
                "limit_value",
                &format_fixed_3(item.limit_value),
                false,
            );
            push_json_kv_str(&mut out, "message", &item.message, false);
            out.push('}');
        }
        out.push_str("]}");
        out
    }

    pub fn to_canonical_json(&self) -> String {
        let payload = self.canonical_payload();
        let trimmed = payload.strip_suffix('}').unwrap_or(&payload);
        let mut out = String::from(trimmed);
        push_json_kv_str(&mut out, "fnv1a64_hex", &self.fnv1a64_hex, false);
        out.push('}');
        out
    }

    pub fn verify_digest(&self) -> bool {
        let computed = fnv1a_64(self.canonical_payload().as_bytes());
        computed == self.fnv1a64_digest && format!("{computed:016x}") == self.fnv1a64_hex
    }
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn evaluate_master_bus_compliance(
    profile: &LoudnessProfile,
    master: &MasterBusMeasurement,
    stems: &[StemMeasurement],
    stem_policy: &StemConsistencyPolicy,
) -> Result<ComplianceAuditReport, ComplianceError> {
    profile.validate()?;
    stem_policy.validate()?;
    validate_master_measurement(master)?;
    validate_stems(stems, stem_policy)?;

    let mut diagnostics = Vec::new();
    evaluate_master_loudness(profile, master, &mut diagnostics);
    evaluate_dither_policy(
        profile.target,
        &master.bit_depth_plan,
        &master.track_id,
        &mut diagnostics,
    );
    let stem_metrics =
        evaluate_stem_consistency(profile, master, stems, stem_policy, &mut diagnostics);

    diagnostics.sort_by(|left, right| {
        left.severity
            .rank_desc()
            .cmp(&right.severity.rank_desc())
            .then_with(|| left.subject_id.cmp(&right.subject_id))
            .then_with(|| left.metric_name.cmp(&right.metric_name))
            .then_with(|| left.code.id().cmp(right.code.id()))
    });

    let blocker_count = diagnostics
        .iter()
        .filter(|item| item.severity == DiagnosticSeverity::Blocker)
        .count();
    let warning_count = diagnostics
        .iter()
        .filter(|item| item.severity == DiagnosticSeverity::Warning)
        .count();
    let verdict = if blocker_count > 0 {
        ComplianceVerdict::Fail
    } else if warning_count > 0 {
        ComplianceVerdict::Warn
    } else {
        ComplianceVerdict::Pass
    };

    let mut summary_metrics = BTreeMap::new();
    summary_metrics.insert(
        String::from("integrated_lufs"),
        format_fixed_3(master.integrated_lufs),
    );
    summary_metrics.insert(
        String::from("integrated_lufs_target"),
        format_fixed_3(profile.integrated_lufs_target),
    );
    summary_metrics.insert(
        String::from("short_term_max_lufs"),
        format_fixed_3(master.short_term_max_lufs),
    );
    summary_metrics.insert(
        String::from("true_peak_dbtp"),
        format_fixed_3(master.true_peak_dbtp),
    );
    summary_metrics.insert(
        String::from("loudness_range_lu"),
        format_fixed_3(master.loudness_range_lu),
    );
    summary_metrics.insert(
        String::from("dc_offset_abs"),
        format_fixed_3(master.dc_offset_abs),
    );
    summary_metrics.insert(
        String::from("leading_silence_ms"),
        format_fixed_3(master.leading_silence_ms),
    );
    summary_metrics.insert(
        String::from("trailing_silence_ms"),
        format_fixed_3(master.trailing_silence_ms),
    );
    summary_metrics.insert(
        String::from("sample_rate_hz"),
        master.sample_rate_hz.to_string(),
    );
    summary_metrics.insert(
        String::from("source_bit_depth"),
        String::from(master.bit_depth_plan.source_depth.id()),
    );
    summary_metrics.insert(
        String::from("target_bit_depth"),
        String::from(master.bit_depth_plan.target_depth.id()),
    );
    summary_metrics.insert(
        String::from("dither_total_count"),
        master
            .bit_depth_plan
            .total_dither_applications()
            .to_string(),
    );

    let mut report = ComplianceAuditReport {
        schema_version: SCHEMA_VERSION,
        track_id: master.track_id.clone(),
        target_profile: profile.target,
        verdict,
        release_blocked: verdict.blocks_release(),
        blocker_count,
        warning_count,
        summary_metrics,
        stem_metrics,
        diagnostics,
        fnv1a64_digest: 0,
        fnv1a64_hex: String::new(),
    };
    let digest = fnv1a_64(report.canonical_payload().as_bytes());
    report.fnv1a64_digest = digest;
    report.fnv1a64_hex = format!("{digest:016x}");
    Ok(report)
}

pub fn evaluate_dither_policy(
    target: DeliveryTargetKind,
    plan: &BitDepthConversionPlan,
    subject_id: &str,
    diagnostics: &mut Vec<ComplianceDiagnostic>,
) {
    if target.requires_cd_16bit_target() && plan.target_depth != SampleBitDepth::Int16 {
        diagnostics.push(ComplianceDiagnostic {
            code: DiagnosticCode::IncompatibleTargetBitDepth,
            severity: DiagnosticSeverity::Blocker,
            subject_id: String::from(subject_id),
            metric_name: String::from("target_bit_depth"),
            measured_value: f64::from(plan.target_depth.bits()),
            limit_value: f64::from(SampleBitDepth::Int16.bits()),
            message: format!(
                "{} 要求输出位深为 16-bit，当前为 {}-bit",
                target.label_zh(),
                plan.target_depth.bits()
            ),
        });
    }

    let mut prev_depth = plan.source_depth;
    for stage in &plan.stages {
        if stage.from_depth != prev_depth {
            diagnostics.push(ComplianceDiagnostic {
                code: DiagnosticCode::DitherChainDiscontinuous,
                severity: DiagnosticSeverity::Blocker,
                subject_id: String::from(subject_id),
                metric_name: String::from("bit_depth_chain"),
                measured_value: f64::from(stage.from_depth.bits()),
                limit_value: f64::from(prev_depth.bits()),
                message: format!(
                    "位深转换阶段 {} 输入为 {}-bit，与上一阶段输出 {}-bit 不一致",
                    stage.stage_label,
                    stage.from_depth.bits(),
                    prev_depth.bits()
                ),
            });
        }
        if stage.algorithm.is_applied() && stage.to_depth.bits() >= stage.from_depth.bits() {
            diagnostics.push(ComplianceDiagnostic {
                code: DiagnosticCode::UnnecessaryDitherOnUpsample,
                severity: DiagnosticSeverity::Warning,
                subject_id: String::from(subject_id),
                metric_name: String::from("dither_stage"),
                measured_value: f64::from(stage.to_depth.bits()),
                limit_value: f64::from(stage.from_depth.bits()),
                message: format!(
                    "阶段 {} 从 {}-bit 到 {}-bit 未降低位深，建议避免冗余抖动",
                    stage.stage_label,
                    stage.from_depth.bits(),
                    stage.to_depth.bits()
                ),
            });
        }
        prev_depth = stage.to_depth;
    }

    let total_dither = plan.total_dither_applications();
    if total_dither > 1 {
        diagnostics.push(ComplianceDiagnostic {
            code: DiagnosticCode::DoubleDitherDetected,
            severity: DiagnosticSeverity::Blocker,
            subject_id: String::from(subject_id),
            metric_name: String::from("dither_applications"),
            measured_value: f64::from(total_dither),
            limit_value: 1.0,
            message: format!(
                "检测到抖动重复叠加（累计 {total_dither} 次），请仅在最终量化步骤施加一次 TPDF 抖动"
            ),
        });
    }

    let reducing_to_16 = plan.source_depth.bits() > SampleBitDepth::Int16.bits()
        && plan.target_depth == SampleBitDepth::Int16;
    let reducing_to_24 = plan.source_depth.bits() > SampleBitDepth::Int24.bits()
        && plan.target_depth == SampleBitDepth::Int24;
    let has_tpdf = plan
        .stages
        .iter()
        .any(|stage| stage.algorithm.is_tpdf_family())
        || plan.prior_dither_count > 0;

    if reducing_to_16 && !has_tpdf {
        diagnostics.push(ComplianceDiagnostic {
            code: DiagnosticCode::MissingTpdfDitherFor16Bit,
            severity: DiagnosticSeverity::Blocker,
            subject_id: String::from(subject_id),
            metric_name: String::from("dither_algorithm_16bit"),
            measured_value: 0.0,
            limit_value: 1.0,
            message: String::from("降位输出至 16-bit PCM 时必须启用 TPDF 或噪声整形 TPDF 抖动"),
        });
    } else if reducing_to_24 && !has_tpdf {
        diagnostics.push(ComplianceDiagnostic {
            code: DiagnosticCode::MissingTpdfDitherFor24Bit,
            severity: DiagnosticSeverity::Warning,
            subject_id: String::from(subject_id),
            metric_name: String::from("dither_algorithm_24bit"),
            measured_value: 0.0,
            limit_value: 1.0,
            message: String::from("降位输出至 24-bit PCM 时建议启用 TPDF 抖动以降低量化失真"),
        });
    }
}

fn evaluate_master_loudness(
    profile: &LoudnessProfile,
    master: &MasterBusMeasurement,
    diagnostics: &mut Vec<ComplianceDiagnostic>,
) {
    let integrated = normalize_zero(master.integrated_lufs);
    let delta = (integrated - profile.integrated_lufs_target).abs();
    if delta > profile.integrated_lufs_tolerance {
        diagnostics.push(ComplianceDiagnostic {
            code: DiagnosticCode::IntegratedLufsOutOfRange,
            severity: DiagnosticSeverity::Blocker,
            subject_id: master.track_id.clone(),
            metric_name: String::from("integrated_lufs"),
            measured_value: integrated,
            limit_value: profile.integrated_lufs_target,
            message: format!(
                "母带积分响度 {:.2} LUFS 超出 {} 目标 {:.2}±{:.2} LUFS",
                integrated,
                profile.target.label_zh(),
                profile.integrated_lufs_target,
                profile.integrated_lufs_tolerance
            ),
        });
    }

    let short_term = normalize_zero(master.short_term_max_lufs);
    if short_term > profile.short_term_max_lufs_limit {
        diagnostics.push(ComplianceDiagnostic {
            code: DiagnosticCode::ShortTermMaxExceeded,
            severity: DiagnosticSeverity::Warning,
            subject_id: master.track_id.clone(),
            metric_name: String::from("short_term_max_lufs"),
            measured_value: short_term,
            limit_value: profile.short_term_max_lufs_limit,
            message: format!(
                "短时最大响度 {:.2} LUFS 高于建议上限 {:.2} LUFS",
                short_term, profile.short_term_max_lufs_limit
            ),
        });
    }

    let true_peak = normalize_zero(master.true_peak_dbtp);
    if true_peak > profile.true_peak_dbtp_limit {
        diagnostics.push(ComplianceDiagnostic {
            code: DiagnosticCode::TruePeakExceeded,
            severity: DiagnosticSeverity::Blocker,
            subject_id: master.track_id.clone(),
            metric_name: String::from("true_peak_dbtp"),
            measured_value: true_peak,
            limit_value: profile.true_peak_dbtp_limit,
            message: format!(
                "真峰值 {:.2} dBTP 超过上限 {:.2} dBTP",
                true_peak, profile.true_peak_dbtp_limit
            ),
        });
    }

    let lra = normalize_zero(master.loudness_range_lu);
    if lra < profile.lra_min_lu {
        diagnostics.push(ComplianceDiagnostic {
            code: DiagnosticCode::LoudnessRangeTooNarrow,
            severity: DiagnosticSeverity::Warning,
            subject_id: master.track_id.clone(),
            metric_name: String::from("loudness_range_lu"),
            measured_value: lra,
            limit_value: profile.lra_min_lu,
            message: format!(
                "响度动态范围 {:.2} LU 低于下限 {:.2} LU，可能存在过度压限",
                lra, profile.lra_min_lu
            ),
        });
    } else if lra > profile.lra_max_lu {
        diagnostics.push(ComplianceDiagnostic {
            code: DiagnosticCode::LoudnessRangeTooWide,
            severity: DiagnosticSeverity::Warning,
            subject_id: master.track_id.clone(),
            metric_name: String::from("loudness_range_lu"),
            measured_value: lra,
            limit_value: profile.lra_max_lu,
            message: format!(
                "响度动态范围 {:.2} LU 高于上限 {:.2} LU",
                lra, profile.lra_max_lu
            ),
        });
    }

    let dc = normalize_zero(master.dc_offset_abs);
    if dc > profile.dc_offset_max_abs {
        diagnostics.push(ComplianceDiagnostic {
            code: DiagnosticCode::DcOffsetExceeded,
            severity: DiagnosticSeverity::Blocker,
            subject_id: master.track_id.clone(),
            metric_name: String::from("dc_offset_abs"),
            measured_value: dc,
            limit_value: profile.dc_offset_max_abs,
            message: format!(
                "直流偏移绝对值 {:.5} 超过上限 {:.5}",
                dc, profile.dc_offset_max_abs
            ),
        });
    }

    let lead_ms = normalize_zero(master.leading_silence_ms);
    if lead_ms < profile.leading_silence_min_ms {
        diagnostics.push(ComplianceDiagnostic {
            code: DiagnosticCode::LeadingSilenceTooShort,
            severity: DiagnosticSeverity::Warning,
            subject_id: master.track_id.clone(),
            metric_name: String::from("leading_silence_ms"),
            measured_value: lead_ms,
            limit_value: profile.leading_silence_min_ms,
            message: format!(
                "开头静音 {:.1} ms 短于建议下限 {:.1} ms",
                lead_ms, profile.leading_silence_min_ms
            ),
        });
    } else if lead_ms > profile.leading_silence_max_ms {
        diagnostics.push(ComplianceDiagnostic {
            code: DiagnosticCode::LeadingSilenceTooLong,
            severity: DiagnosticSeverity::Warning,
            subject_id: master.track_id.clone(),
            metric_name: String::from("leading_silence_ms"),
            measured_value: lead_ms,
            limit_value: profile.leading_silence_max_ms,
            message: format!(
                "开头静音 {:.1} ms 长于建议上限 {:.1} ms",
                lead_ms, profile.leading_silence_max_ms
            ),
        });
    }

    let trail_ms = normalize_zero(master.trailing_silence_ms);
    if trail_ms < profile.trailing_silence_min_ms {
        diagnostics.push(ComplianceDiagnostic {
            code: DiagnosticCode::TrailingSilenceTooShort,
            severity: DiagnosticSeverity::Warning,
            subject_id: master.track_id.clone(),
            metric_name: String::from("trailing_silence_ms"),
            measured_value: trail_ms,
            limit_value: profile.trailing_silence_min_ms,
            message: format!(
                "结尾静音 {:.1} ms 短于建议下限 {:.1} ms",
                trail_ms, profile.trailing_silence_min_ms
            ),
        });
    } else if trail_ms > profile.trailing_silence_max_ms {
        diagnostics.push(ComplianceDiagnostic {
            code: DiagnosticCode::TrailingSilenceTooLong,
            severity: DiagnosticSeverity::Warning,
            subject_id: master.track_id.clone(),
            metric_name: String::from("trailing_silence_ms"),
            measured_value: trail_ms,
            limit_value: profile.trailing_silence_max_ms,
            message: format!(
                "结尾静音 {:.1} ms 长于建议上限 {:.1} ms",
                trail_ms, profile.trailing_silence_max_ms
            ),
        });
    }
}

fn evaluate_stem_consistency(
    profile: &LoudnessProfile,
    master: &MasterBusMeasurement,
    stems: &[StemMeasurement],
    policy: &StemConsistencyPolicy,
    diagnostics: &mut Vec<ComplianceDiagnostic>,
) -> BTreeMap<String, String> {
    let mut metrics = BTreeMap::new();
    metrics.insert(String::from("stem_count"), stems.len().to_string());
    if stems.is_empty() {
        return metrics;
    }

    let mut min_lufs = f64::INFINITY;
    let mut max_lufs = f64::NEG_INFINITY;
    let mut max_drift_ms = 0.0_f64;

    for stem in stems {
        let lufs = normalize_zero(stem.integrated_lufs);
        if lufs < min_lufs {
            min_lufs = lufs;
        }
        if lufs > max_lufs {
            max_lufs = lufs;
        }

        let master_delta = (lufs - master.integrated_lufs).abs();
        if master_delta > policy.max_master_delta_lu {
            diagnostics.push(ComplianceDiagnostic {
                code: DiagnosticCode::StemMasterDeltaExceeded,
                severity: DiagnosticSeverity::Warning,
                subject_id: stem.stem_id.clone(),
                metric_name: String::from("stem_master_delta_lu"),
                measured_value: master_delta,
                limit_value: policy.max_master_delta_lu,
                message: format!(
                    "分轨 {}（{}）与母带响度偏差 {:.2} LU 超过阈值 {:.2} LU",
                    stem.stem_id, stem.stem_role, master_delta, policy.max_master_delta_lu
                ),
            });
        }

        let drift_ms = (stem.duration_ms - master.duration_ms).abs();
        if drift_ms > max_drift_ms {
            max_drift_ms = drift_ms;
        }
        if drift_ms > policy.max_duration_drift_ms {
            diagnostics.push(ComplianceDiagnostic {
                code: DiagnosticCode::StemDurationDriftExceeded,
                severity: DiagnosticSeverity::Blocker,
                subject_id: stem.stem_id.clone(),
                metric_name: String::from("stem_duration_drift_ms"),
                measured_value: drift_ms,
                limit_value: policy.max_duration_drift_ms,
                message: format!(
                    "分轨 {} 时长与母带相差 {:.2} ms，超过允许漂移 {:.2} ms",
                    stem.stem_id, drift_ms, policy.max_duration_drift_ms
                ),
            });
        }

        if stem.true_peak_dbtp > profile.true_peak_dbtp_limit {
            diagnostics.push(ComplianceDiagnostic {
                code: DiagnosticCode::StemTruePeakExceeded,
                severity: DiagnosticSeverity::Blocker,
                subject_id: stem.stem_id.clone(),
                metric_name: String::from("stem_true_peak_dbtp"),
                measured_value: stem.true_peak_dbtp,
                limit_value: profile.true_peak_dbtp_limit,
                message: format!(
                    "分轨 {} 真峰值 {:.2} dBTP 超过上限 {:.2} dBTP",
                    stem.stem_id, stem.true_peak_dbtp, profile.true_peak_dbtp_limit
                ),
            });
        }

        if stem.dc_offset_abs > profile.dc_offset_max_abs {
            diagnostics.push(ComplianceDiagnostic {
                code: DiagnosticCode::StemDcOffsetExceeded,
                severity: DiagnosticSeverity::Blocker,
                subject_id: stem.stem_id.clone(),
                metric_name: String::from("stem_dc_offset_abs"),
                measured_value: stem.dc_offset_abs,
                limit_value: profile.dc_offset_max_abs,
                message: format!(
                    "分轨 {} 直流偏移 {:.5} 超过上限 {:.5}",
                    stem.stem_id, stem.dc_offset_abs, profile.dc_offset_max_abs
                ),
            });
        }
    }

    let spread = normalize_zero(max_lufs - min_lufs);
    if stems.len() > 1 && spread > policy.max_integrated_spread_lu {
        diagnostics.push(ComplianceDiagnostic {
            code: DiagnosticCode::StemSpreadExceeded,
            severity: DiagnosticSeverity::Warning,
            subject_id: master.track_id.clone(),
            metric_name: String::from("stem_integrated_spread_lu"),
            measured_value: spread,
            limit_value: policy.max_integrated_spread_lu,
            message: format!(
                "分轨间积分响度离散度 {:.2} LU 超过阈值 {:.2} LU",
                spread, policy.max_integrated_spread_lu
            ),
        });
    }

    metrics.insert(
        String::from("min_integrated_lufs"),
        format_fixed_3(min_lufs),
    );
    metrics.insert(
        String::from("max_integrated_lufs"),
        format_fixed_3(max_lufs),
    );
    metrics.insert(String::from("integrated_spread_lu"), format_fixed_3(spread));
    metrics.insert(
        String::from("max_duration_drift_ms"),
        format_fixed_3(max_drift_ms),
    );
    metrics
}

fn validate_master_measurement(master: &MasterBusMeasurement) -> Result<(), ComplianceError> {
    if master.track_id.trim().is_empty() {
        return Err(ComplianceError::EmptyTrackId);
    }
    if master.sample_rate_hz == 0 || master.sample_rate_hz > 768_000 {
        return Err(ComplianceError::InvalidSampleRate {
            sample_rate_hz: master.sample_rate_hz,
        });
    }
    if master.bit_depth_plan.stages.len() > MAX_DITHER_STAGES {
        return Err(ComplianceError::TooManyDitherStages {
            count: master.bit_depth_plan.stages.len(),
            max: MAX_DITHER_STAGES,
        });
    }
    ensure_finite(master.integrated_lufs, "母带积分响度")?;
    ensure_finite(master.short_term_max_lufs, "母带短时最大响度")?;
    ensure_finite(master.true_peak_dbtp, "母带真峰值")?;
    ensure_finite(master.loudness_range_lu, "母带响度范围")?;
    ensure_finite(master.dc_offset_abs, "母带直流偏移")?;
    ensure_finite(master.leading_silence_ms, "母带头静音时长")?;
    ensure_finite(master.trailing_silence_ms, "母带尾静音时长")?;
    ensure_finite(master.duration_ms, "母带总时长")?;
    if master.duration_ms < 0.0 {
        return Err(ComplianceError::NegativeDuration {
            field: String::from("母带总时长"),
        });
    }
    if master.leading_silence_ms < 0.0 || master.trailing_silence_ms < 0.0 {
        return Err(ComplianceError::NegativeDuration {
            field: String::from("母带头尾静音时长"),
        });
    }
    Ok(())
}

fn validate_stems(
    stems: &[StemMeasurement],
    policy: &StemConsistencyPolicy,
) -> Result<(), ComplianceError> {
    if policy.require_non_empty_stems && stems.is_empty() {
        return Err(ComplianceError::EmptyStemsRequired);
    }
    if stems.len() > MAX_STEM_SLOTS {
        return Err(ComplianceError::TooManyStems {
            count: stems.len(),
            max: MAX_STEM_SLOTS,
        });
    }
    let mut seen = BTreeMap::new();
    for stem in stems {
        if stem.stem_id.trim().is_empty() {
            return Err(ComplianceError::EmptyStemId);
        }
        if seen.insert(stem.stem_id.as_str(), ()).is_some() {
            return Err(ComplianceError::DuplicateStemId {
                stem_id: stem.stem_id.clone(),
            });
        }
        ensure_finite(stem.integrated_lufs, "分轨积分响度")?;
        ensure_finite(stem.short_term_max_lufs, "分轨短时最大响度")?;
        ensure_finite(stem.true_peak_dbtp, "分轨真峰值")?;
        ensure_finite(stem.loudness_range_lu, "分轨响度范围")?;
        ensure_finite(stem.dc_offset_abs, "分轨直流偏移")?;
        ensure_finite(stem.duration_ms, "分轨总时长")?;
        ensure_finite(stem.leading_silence_ms, "分轨头静音时长")?;
        ensure_finite(stem.trailing_silence_ms, "分轨尾静音时长")?;
        if stem.duration_ms < 0.0 || stem.leading_silence_ms < 0.0 || stem.trailing_silence_ms < 0.0
        {
            return Err(ComplianceError::NegativeDuration {
                field: format!("分轨 {} 时长", stem.stem_id),
            });
        }
    }
    Ok(())
}

fn ensure_finite(value: f64, field: &str) -> Result<(), ComplianceError> {
    if !value.is_finite() {
        return Err(ComplianceError::NonFiniteMetric {
            field: String::from(field),
        });
    }
    Ok(())
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn format_fixed_3(value: f64) -> String {
    let normalized = normalize_zero(value);
    format!("{normalized:.3}")
}

fn push_json_escaped(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_json_kv_str(out: &mut String, key: &str, value: &str, first: bool) {
    if !first {
        out.push(',');
    }
    push_json_escaped(out, key);
    out.push(':');
    push_json_escaped(out, value);
}

fn push_json_kv_bool(out: &mut String, key: &str, value: bool) {
    out.push(',');
    push_json_escaped(out, key);
    out.push(':');
    out.push_str(if value { "true" } else { "false" });
}

fn push_json_kv_usize(out: &mut String, key: &str, value: usize) {
    out.push(',');
    push_json_escaped(out, key);
    out.push(':');
    out.push_str(&value.to_string());
}

fn push_json_btree_map(out: &mut String, map: &BTreeMap<String, String>) {
    out.push('{');
    for (idx, (key, value)) in map.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_json_escaped(out, key);
        out.push(':');
        push_json_escaped(out, value);
    }
    out.push('}');
}

#[cfg(test)]
mod tests;
