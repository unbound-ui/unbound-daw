use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeliveryTarget {
    EbuR128,
    AtscA85,
    Spotify,
    AppleMusic,
    YouTube,
    Tidal,
    AmazonMusic,
    NetEaseCloudMusic,
    QqMusic,
    Custom,
}

impl DeliveryTarget {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EbuR128 => "EBU R128 广播标准",
            Self::AtscA85 => "ATSC A/85 广播标准",
            Self::Spotify => "Spotify 流媒体",
            Self::AppleMusic => "Apple Music 流媒体",
            Self::YouTube => "YouTube 流媒体",
            Self::Tidal => "Tidal 流媒体",
            Self::AmazonMusic => "Amazon Music 流媒体",
            Self::NetEaseCloudMusic => "网易云音乐流媒体",
            Self::QqMusic => "QQ 音乐流媒体",
            Self::Custom => "自定义交付规范",
        }
    }

    pub fn default_profile(self) -> DeliverySpecProfile {
        DeliverySpecProfile::for_target(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemCategory {
    Vocals,
    Drums,
    Bass,
    Instruments,
    Fx,
    Dialogue,
    MusicAndEffects,
    Other,
}

impl StemCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Vocals => "人声分轨",
            Self::Drums => "鼓组分轨",
            Self::Bass => "低音分轨",
            Self::Instruments => "乐器分轨",
            Self::Fx => "音效分轨",
            Self::Dialogue => "对白分轨",
            Self::MusicAndEffects => "音乐与音效分轨",
            Self::Other => "其他分轨",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeliveryAssetRole {
    Master,
    InstrumentalMaster,
    Stem(StemCategory),
}

impl DeliveryAssetRole {
    pub fn is_master_like(self) -> bool {
        matches!(self, Self::Master | Self::InstrumentalMaster)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Master => "成品母带",
            Self::InstrumentalMaster => "伴奏母带",
            Self::Stem(category) => category.label_zh(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FindingSeverity {
    Pass,
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CheckRuleCode {
    IntegratedLoudness,
    TruePeakCeiling,
    LoudnessRange,
    ShortTermMaxLoudness,
    MomentaryMaxLoudness,
    HeadSilenceDuration,
    TailSilenceDuration,
    FullTrackSilence,
    DcOffset,
    SampleRateAllowed,
    BitDepthAllowed,
    ChannelCountAllowed,
    PackageSampleRateConsistency,
    PackageBitDepthConsistency,
    PackageDurationAlignment,
    StemLoudnessVsMaster,
    PackageStructure,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckerError {
    InvalidProfile { detail: String },
    InvalidFormat { detail: String },
    InvalidMetric { field: String, detail: String },
    EmptyPackage,
    DuplicateAssetId { asset_id: String },
    InvalidPcmBuffer { detail: String },
}

impl fmt::Display for CheckerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidProfile { detail } => {
                write!(f, "交付合规规范配置无效：{}", detail)
            }
            Self::InvalidFormat { detail } => {
                write!(f, "音频格式参数无效：{}", detail)
            }
            Self::InvalidMetric { field, detail } => {
                write!(f, "音频测量指标「{}」无效：{}", field, detail)
            }
            Self::EmptyPackage => {
                write!(f, "交付包不能为空，至少需要包含一个音频资产")
            }
            Self::DuplicateAssetId { asset_id } => {
                write!(f, "交付包中存在重复的资产标识：{}", asset_id)
            }
            Self::InvalidPcmBuffer { detail } => {
                write!(f, "PCM 音频采样缓冲区无效：{}", detail)
            }
        }
    }
}

impl Error for CheckerError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioFormatSpec {
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub channel_count: u16,
    pub frame_count: u64,
}

impl AudioFormatSpec {
    pub fn duration_ms(&self) -> f64 {
        if self.sample_rate_hz == 0 {
            return 0.0;
        }
        (self.frame_count as f64) * 1000.0 / (self.sample_rate_hz as f64)
    }

    pub fn validate(&self) -> Result<(), CheckerError> {
        if self.sample_rate_hz == 0 {
            return Err(CheckerError::InvalidFormat {
                detail: String::from("采样率必须大于 0 赫兹"),
            });
        }
        if self.bit_depth == 0 {
            return Err(CheckerError::InvalidFormat {
                detail: String::from("位深必须大于 0 位"),
            });
        }
        if self.channel_count == 0 {
            return Err(CheckerError::InvalidFormat {
                detail: String::from("声道数必须大于 0"),
            });
        }
        if self.frame_count == 0 {
            return Err(CheckerError::InvalidFormat {
                detail: String::from("音频总帧数必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoudnessMetrics {
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub loudness_range_lu: f64,
    pub max_short_term_lufs: Option<f64>,
    pub max_momentary_lufs: Option<f64>,
    pub head_silence_ms: f64,
    pub tail_silence_ms: f64,
    pub dc_offset_linear: f64,
    pub is_all_silent: bool,
}

impl LoudnessMetrics {
    pub fn validate(&self) -> Result<(), CheckerError> {
        validate_finite("综合响度", self.integrated_lufs)?;
        validate_finite("真峰值", self.true_peak_dbtp)?;
        validate_finite("响度范围", self.loudness_range_lu)?;
        if self.loudness_range_lu < 0.0 {
            return Err(CheckerError::InvalidMetric {
                field: String::from("响度范围"),
                detail: String::from("响度范围不能为负数"),
            });
        }
        if let Some(short_term) = self.max_short_term_lufs {
            validate_finite("最大短期响度", short_term)?;
        }
        if let Some(momentary) = self.max_momentary_lufs {
            validate_finite("最大瞬时响度", momentary)?;
        }
        validate_finite("前导静音时长", self.head_silence_ms)?;
        if self.head_silence_ms < 0.0 {
            return Err(CheckerError::InvalidMetric {
                field: String::from("前导静音时长"),
                detail: String::from("前导静音时长不能为负数"),
            });
        }
        validate_finite("尾部静音时长", self.tail_silence_ms)?;
        if self.tail_silence_ms < 0.0 {
            return Err(CheckerError::InvalidMetric {
                field: String::from("尾部静音时长"),
                detail: String::from("尾部静音时长不能为负数"),
            });
        }
        validate_finite("直流偏置", self.dc_offset_linear)?;
        if self.dc_offset_linear.abs() > 1.0 {
            return Err(CheckerError::InvalidMetric {
                field: String::from("直流偏置"),
                detail: String::from("直流偏置绝对值不能超过 1.0"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeliverySpecProfile {
    pub target: DeliveryTarget,
    pub profile_name: String,
    pub target_integrated_lufs: f64,
    pub loudness_tolerance_lu: f64,
    pub max_true_peak_dbtp: f64,
    pub true_peak_warning_margin_db: f64,
    pub min_lra_lu: f64,
    pub max_lra_lu: f64,
    pub max_short_term_lufs: Option<f64>,
    pub max_momentary_lufs: Option<f64>,
    pub min_head_silence_ms: f64,
    pub max_head_silence_ms: f64,
    pub min_tail_silence_ms: f64,
    pub max_tail_silence_ms: f64,
    pub silence_threshold_dbfs: f64,
    pub max_dc_offset_linear: f64,
    pub allowed_sample_rates_hz: BTreeSet<u32>,
    pub allowed_bit_depths: BTreeSet<u16>,
    pub allowed_channel_counts: BTreeSet<u16>,
    pub max_stem_duration_drift_ms: f64,
    pub require_master_in_package: bool,
    pub allow_stem_louder_than_master_db: f64,
    pub treat_warnings_as_errors: bool,
}

impl DeliverySpecProfile {
    pub fn for_target(target: DeliveryTarget) -> Self {
        let broadcast_rates = build_u32_set(&[48_000, 96_000]);
        let streaming_rates = build_u32_set(&[44_100, 48_000, 88_200, 96_000]);
        let standard_depths = build_u16_set(&[24, 32]);
        let streaming_depths = build_u16_set(&[16, 24, 32]);
        let broadcast_channels = build_u16_set(&[1, 2, 6]);
        let stereo_channels = build_u16_set(&[1, 2]);

        match target {
            DeliveryTarget::EbuR128 => Self {
                target,
                profile_name: String::from(target.label_zh()),
                target_integrated_lufs: -23.0,
                loudness_tolerance_lu: 0.5,
                max_true_peak_dbtp: -1.0,
                true_peak_warning_margin_db: 0.2,
                min_lra_lu: 4.0,
                max_lra_lu: 18.0,
                max_short_term_lufs: Some(-18.0),
                max_momentary_lufs: None,
                min_head_silence_ms: 100.0,
                max_head_silence_ms: 2_000.0,
                min_tail_silence_ms: 200.0,
                max_tail_silence_ms: 5_000.0,
                silence_threshold_dbfs: -60.0,
                max_dc_offset_linear: 0.001,
                allowed_sample_rates_hz: broadcast_rates,
                allowed_bit_depths: standard_depths,
                allowed_channel_counts: broadcast_channels,
                max_stem_duration_drift_ms: 1.0,
                require_master_in_package: true,
                allow_stem_louder_than_master_db: 0.0,
                treat_warnings_as_errors: false,
            },
            DeliveryTarget::AtscA85 => Self {
                target,
                profile_name: String::from(target.label_zh()),
                target_integrated_lufs: -24.0,
                loudness_tolerance_lu: 2.0,
                max_true_peak_dbtp: -2.0,
                true_peak_warning_margin_db: 0.2,
                min_lra_lu: 3.0,
                max_lra_lu: 20.0,
                max_short_term_lufs: Some(-18.0),
                max_momentary_lufs: None,
                min_head_silence_ms: 100.0,
                max_head_silence_ms: 2_000.0,
                min_tail_silence_ms: 200.0,
                max_tail_silence_ms: 5_000.0,
                silence_threshold_dbfs: -60.0,
                max_dc_offset_linear: 0.001,
                allowed_sample_rates_hz: broadcast_rates,
                allowed_bit_depths: standard_depths,
                allowed_channel_counts: broadcast_channels,
                max_stem_duration_drift_ms: 1.0,
                require_master_in_package: true,
                allow_stem_louder_than_master_db: 0.0,
                treat_warnings_as_errors: false,
            },
            DeliveryTarget::Spotify => Self {
                target,
                profile_name: String::from(target.label_zh()),
                target_integrated_lufs: -14.0,
                loudness_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                true_peak_warning_margin_db: 0.2,
                min_lra_lu: 2.0,
                max_lra_lu: 15.0,
                max_short_term_lufs: None,
                max_momentary_lufs: None,
                min_head_silence_ms: 50.0,
                max_head_silence_ms: 1_500.0,
                min_tail_silence_ms: 150.0,
                max_tail_silence_ms: 4_000.0,
                silence_threshold_dbfs: -60.0,
                max_dc_offset_linear: 0.001,
                allowed_sample_rates_hz: streaming_rates,
                allowed_bit_depths: streaming_depths,
                allowed_channel_counts: stereo_channels,
                max_stem_duration_drift_ms: 2.0,
                require_master_in_package: true,
                allow_stem_louder_than_master_db: 0.0,
                treat_warnings_as_errors: false,
            },
            DeliveryTarget::AppleMusic => Self {
                target,
                profile_name: String::from(target.label_zh()),
                target_integrated_lufs: -16.0,
                loudness_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                true_peak_warning_margin_db: 0.2,
                min_lra_lu: 2.0,
                max_lra_lu: 16.0,
                max_short_term_lufs: None,
                max_momentary_lufs: None,
                min_head_silence_ms: 50.0,
                max_head_silence_ms: 1_500.0,
                min_tail_silence_ms: 150.0,
                max_tail_silence_ms: 4_000.0,
                silence_threshold_dbfs: -60.0,
                max_dc_offset_linear: 0.001,
                allowed_sample_rates_hz: streaming_rates,
                allowed_bit_depths: standard_depths,
                allowed_channel_counts: stereo_channels,
                max_stem_duration_drift_ms: 2.0,
                require_master_in_package: true,
                allow_stem_louder_than_master_db: 0.0,
                treat_warnings_as_errors: false,
            },
            DeliveryTarget::YouTube | DeliveryTarget::Tidal => Self {
                target,
                profile_name: String::from(target.label_zh()),
                target_integrated_lufs: -14.0,
                loudness_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                true_peak_warning_margin_db: 0.2,
                min_lra_lu: 2.0,
                max_lra_lu: 16.0,
                max_short_term_lufs: None,
                max_momentary_lufs: None,
                min_head_silence_ms: 50.0,
                max_head_silence_ms: 1_500.0,
                min_tail_silence_ms: 150.0,
                max_tail_silence_ms: 4_000.0,
                silence_threshold_dbfs: -60.0,
                max_dc_offset_linear: 0.001,
                allowed_sample_rates_hz: streaming_rates,
                allowed_bit_depths: streaming_depths,
                allowed_channel_counts: stereo_channels,
                max_stem_duration_drift_ms: 2.0,
                require_master_in_package: true,
                allow_stem_louder_than_master_db: 0.0,
                treat_warnings_as_errors: false,
            },
            DeliveryTarget::AmazonMusic => Self {
                target,
                profile_name: String::from(target.label_zh()),
                target_integrated_lufs: -14.0,
                loudness_tolerance_lu: 2.0,
                max_true_peak_dbtp: -2.0,
                true_peak_warning_margin_db: 0.2,
                min_lra_lu: 2.0,
                max_lra_lu: 16.0,
                max_short_term_lufs: None,
                max_momentary_lufs: None,
                min_head_silence_ms: 50.0,
                max_head_silence_ms: 1_500.0,
                min_tail_silence_ms: 150.0,
                max_tail_silence_ms: 4_000.0,
                silence_threshold_dbfs: -60.0,
                max_dc_offset_linear: 0.001,
                allowed_sample_rates_hz: streaming_rates,
                allowed_bit_depths: streaming_depths,
                allowed_channel_counts: stereo_channels,
                max_stem_duration_drift_ms: 2.0,
                require_master_in_package: true,
                allow_stem_louder_than_master_db: 0.0,
                treat_warnings_as_errors: false,
            },
            DeliveryTarget::NetEaseCloudMusic | DeliveryTarget::QqMusic => Self {
                target,
                profile_name: String::from(target.label_zh()),
                target_integrated_lufs: -14.0,
                loudness_tolerance_lu: 1.5,
                max_true_peak_dbtp: -1.0,
                true_peak_warning_margin_db: 0.2,
                min_lra_lu: 2.0,
                max_lra_lu: 15.0,
                max_short_term_lufs: None,
                max_momentary_lufs: None,
                min_head_silence_ms: 50.0,
                max_head_silence_ms: 2_000.0,
                min_tail_silence_ms: 150.0,
                max_tail_silence_ms: 4_000.0,
                silence_threshold_dbfs: -60.0,
                max_dc_offset_linear: 0.001,
                allowed_sample_rates_hz: streaming_rates,
                allowed_bit_depths: streaming_depths,
                allowed_channel_counts: stereo_channels,
                max_stem_duration_drift_ms: 2.0,
                require_master_in_package: true,
                allow_stem_louder_than_master_db: 0.0,
                treat_warnings_as_errors: false,
            },
            DeliveryTarget::Custom => Self {
                target,
                profile_name: String::from(target.label_zh()),
                target_integrated_lufs: -14.0,
                loudness_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                true_peak_warning_margin_db: 0.2,
                min_lra_lu: 2.0,
                max_lra_lu: 18.0,
                max_short_term_lufs: None,
                max_momentary_lufs: None,
                min_head_silence_ms: 50.0,
                max_head_silence_ms: 2_000.0,
                min_tail_silence_ms: 150.0,
                max_tail_silence_ms: 5_000.0,
                silence_threshold_dbfs: -60.0,
                max_dc_offset_linear: 0.001,
                allowed_sample_rates_hz: streaming_rates,
                allowed_bit_depths: streaming_depths,
                allowed_channel_counts: stereo_channels,
                max_stem_duration_drift_ms: 2.0,
                require_master_in_package: true,
                allow_stem_louder_than_master_db: 0.0,
                treat_warnings_as_errors: false,
            },
        }
    }

    pub fn validate(&self) -> Result<(), CheckerError> {
        if self.profile_name.trim().is_empty() {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("规范名称不能为空"),
            });
        }
        if !self.target_integrated_lufs.is_finite()
            || self.target_integrated_lufs < -70.0
            || self.target_integrated_lufs > 0.0
        {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("目标综合响度必须位于 -70.0 至 0.0 LUFS 之间"),
            });
        }
        if !self.loudness_tolerance_lu.is_finite() || self.loudness_tolerance_lu < 0.0 {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("响度容差必须为非负有限数值"),
            });
        }
        if !self.max_true_peak_dbtp.is_finite()
            || self.max_true_peak_dbtp > 0.0
            || self.max_true_peak_dbtp < -24.0
        {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("真峰值上限必须位于 -24.0 至 0.0 dBTP 之间"),
            });
        }
        if !self.true_peak_warning_margin_db.is_finite() || self.true_peak_warning_margin_db < 0.0 {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("真峰值预警余量必须为非负有限数值"),
            });
        }
        if !self.min_lra_lu.is_finite()
            || !self.max_lra_lu.is_finite()
            || self.min_lra_lu < 0.0
            || self.min_lra_lu > self.max_lra_lu
        {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("响度范围上下限无效，要求 0 <= 下限 <= 上限"),
            });
        }
        if let Some(st) = self.max_short_term_lufs {
            if !st.is_finite() || st > 0.0 || st < -70.0 {
                return Err(CheckerError::InvalidProfile {
                    detail: String::from("短期响度上限必须位于 -70.0 至 0.0 LUFS 之间"),
                });
            }
        }
        if let Some(mom) = self.max_momentary_lufs {
            if !mom.is_finite() || mom > 0.0 || mom < -70.0 {
                return Err(CheckerError::InvalidProfile {
                    detail: String::from("瞬时响度上限必须位于 -70.0 至 0.0 LUFS 之间"),
                });
            }
        }
        if !self.min_head_silence_ms.is_finite()
            || !self.max_head_silence_ms.is_finite()
            || self.min_head_silence_ms < 0.0
            || self.min_head_silence_ms > self.max_head_silence_ms
        {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("前导静音时长上下限无效，要求 0 <= 下限 <= 上限"),
            });
        }
        if !self.min_tail_silence_ms.is_finite()
            || !self.max_tail_silence_ms.is_finite()
            || self.min_tail_silence_ms < 0.0
            || self.min_tail_silence_ms > self.max_tail_silence_ms
        {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("尾部静音时长上下限无效，要求 0 <= 下限 <= 上限"),
            });
        }
        if !self.silence_threshold_dbfs.is_finite() || self.silence_threshold_dbfs >= 0.0 {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("静音判定阈值必须小于 0.0 dBFS"),
            });
        }
        if !self.max_dc_offset_linear.is_finite()
            || self.max_dc_offset_linear < 0.0
            || self.max_dc_offset_linear > 1.0
        {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("直流偏置上限必须位于 0.0 至 1.0 之间"),
            });
        }
        if self.allowed_sample_rates_hz.is_empty() {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("允许的采样率集合不能为空"),
            });
        }
        if self.allowed_bit_depths.is_empty() {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("允许的位深集合不能为空"),
            });
        }
        if self.allowed_channel_counts.is_empty() {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("允许的声道数集合不能为空"),
            });
        }
        if !self.max_stem_duration_drift_ms.is_finite() || self.max_stem_duration_drift_ms < 0.0 {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("分轨与母带时长偏差上限必须为非负有限数值"),
            });
        }
        if !self.allow_stem_louder_than_master_db.is_finite() {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("分轨相对母带响度容差必须为有限数值"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeliveryAsset {
    pub asset_id: String,
    pub display_name: String,
    pub role: DeliveryAssetRole,
    pub format: AudioFormatSpec,
    pub metrics: LoudnessMetrics,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeliveryPackage {
    pub package_id: String,
    pub project_name: String,
    pub assets: Vec<DeliveryAsset>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComplianceFinding {
    pub rule: CheckRuleCode,
    pub severity: FindingSeverity,
    pub asset_id: String,
    pub measured: String,
    pub expected: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GainRecommendation {
    pub recommended_gain_db: f64,
    pub projected_integrated_lufs: f64,
    pub projected_true_peak_dbtp: f64,
    pub requires_true_peak_limiter: bool,
    pub summary_zh: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AssetComplianceReport {
    pub asset_id: String,
    pub display_name: String,
    pub role: DeliveryAssetRole,
    pub target: DeliveryTarget,
    pub passed: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub findings: Vec<ComplianceFinding>,
    pub gain_recommendation: Option<GainRecommendation>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PackageComplianceReport {
    pub package_id: String,
    pub project_name: String,
    pub target: DeliveryTarget,
    pub passed: bool,
    pub total_assets: usize,
    pub failed_asset_ids: BTreeSet<String>,
    pub rule_violation_counts: BTreeMap<CheckRuleCode, usize>,
    pub asset_reports: Vec<AssetComplianceReport>,
    pub package_findings: Vec<ComplianceFinding>,
    pub total_errors: usize,
    pub total_warnings: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeasuredPcmStats {
    pub metrics: LoudnessMetrics,
    pub channel_dc_offsets: Vec<f64>,
    pub sample_peak_dbfs: f64,
}

#[derive(Clone, Debug)]
pub struct DeliveryLoudnessChecker {
    profile: DeliverySpecProfile,
}

impl DeliveryLoudnessChecker {
    pub fn new(profile: DeliverySpecProfile) -> Result<Self, CheckerError> {
        profile.validate()?;
        Ok(Self { profile })
    }

    pub fn for_target(target: DeliveryTarget) -> Result<Self, CheckerError> {
        Self::new(DeliverySpecProfile::for_target(target))
    }

    pub fn profile(&self) -> &DeliverySpecProfile {
        &self.profile
    }

    pub fn check_asset(
        &self,
        asset: &DeliveryAsset,
    ) -> Result<AssetComplianceReport, CheckerError> {
        if asset.asset_id.trim().is_empty() {
            return Err(CheckerError::InvalidFormat {
                detail: String::from("资产标识不能为空"),
            });
        }
        asset.format.validate()?;
        asset.metrics.validate()?;

        let mut findings = Vec::new();
        self.check_format_rules(asset, &mut findings);
        self.check_silence_and_dc_rules(asset, &mut findings);
        self.check_true_peak_rule(asset, &mut findings);

        let gain_recommendation = if asset.role.is_master_like() && !asset.metrics.is_all_silent {
            self.check_master_loudness_rules(asset, &mut findings);
            Some(self.build_gain_recommendation(&asset.metrics))
        } else {
            None
        };

        let mut error_count = 0usize;
        let mut warning_count = 0usize;
        for item in &findings {
            match item.severity {
                FindingSeverity::Error => error_count += 1,
                FindingSeverity::Warning => warning_count += 1,
                FindingSeverity::Pass => {}
            }
        }
        let passed =
            error_count == 0 && (!self.profile.treat_warnings_as_errors || warning_count == 0);

        Ok(AssetComplianceReport {
            asset_id: asset.asset_id.clone(),
            display_name: asset.display_name.clone(),
            role: asset.role,
            target: self.profile.target,
            passed,
            error_count,
            warning_count,
            findings,
            gain_recommendation,
        })
    }

    pub fn check_package(
        &self,
        package: &DeliveryPackage,
    ) -> Result<PackageComplianceReport, CheckerError> {
        if package.assets.is_empty() {
            return Err(CheckerError::EmptyPackage);
        }

        let mut seen_ids = BTreeSet::new();
        for asset in &package.assets {
            if !seen_ids.insert(asset.asset_id.clone()) {
                return Err(CheckerError::DuplicateAssetId {
                    asset_id: asset.asset_id.clone(),
                });
            }
        }

        let mut asset_reports = Vec::with_capacity(package.assets.len());
        for asset in &package.assets {
            asset_reports.push(self.check_asset(asset)?);
        }

        let mut package_findings = Vec::new();
        let master_asset = package
            .assets
            .iter()
            .find(|a| a.role == DeliveryAssetRole::Master);

        if self.profile.require_master_in_package && master_asset.is_none() {
            package_findings.push(ComplianceFinding {
                rule: CheckRuleCode::PackageStructure,
                severity: FindingSeverity::Error,
                asset_id: package.package_id.clone(),
                measured: String::from("0 个成品母带"),
                expected: String::from("至少 1 个成品母带"),
                message: String::from("交付包缺少成品母带文件，无法完成母带与分轨联合交付校验"),
            });
        }

        let reference_asset = match master_asset {
            Some(m) => m,
            None => &package.assets[0],
        };

        let ref_sr = reference_asset.format.sample_rate_hz;
        let ref_bd = reference_asset.format.bit_depth;
        let ref_duration_ms = reference_asset.format.duration_ms();

        for asset in &package.assets {
            if asset.asset_id == reference_asset.asset_id {
                continue;
            }
            if asset.format.sample_rate_hz != ref_sr {
                package_findings.push(ComplianceFinding {
                    rule: CheckRuleCode::PackageSampleRateConsistency,
                    severity: FindingSeverity::Error,
                    asset_id: asset.asset_id.clone(),
                    measured: format!("{} Hz", asset.format.sample_rate_hz),
                    expected: format!(
                        "与基准资产 {} 一致（{} Hz）",
                        reference_asset.asset_id, ref_sr
                    ),
                    message: format!(
                        "资产「{}」的采样率（{} Hz）与基准资产「{}」（{} Hz）不一致",
                        asset.display_name,
                        asset.format.sample_rate_hz,
                        reference_asset.display_name,
                        ref_sr
                    ),
                });
            }
            if asset.format.bit_depth != ref_bd {
                package_findings.push(ComplianceFinding {
                    rule: CheckRuleCode::PackageBitDepthConsistency,
                    severity: FindingSeverity::Error,
                    asset_id: asset.asset_id.clone(),
                    measured: format!("{} bit", asset.format.bit_depth),
                    expected: format!(
                        "与基准资产 {} 一致（{} bit）",
                        reference_asset.asset_id, ref_bd
                    ),
                    message: format!(
                        "资产「{}」的位深（{} bit）与基准资产「{}」（{} bit）不一致",
                        asset.display_name,
                        asset.format.bit_depth,
                        reference_asset.display_name,
                        ref_bd
                    ),
                });
            }
            let drift_ms = (asset.format.duration_ms() - ref_duration_ms).abs();
            if drift_ms > self.profile.max_stem_duration_drift_ms {
                package_findings.push(ComplianceFinding {
                    rule: CheckRuleCode::PackageDurationAlignment,
                    severity: FindingSeverity::Error,
                    asset_id: asset.asset_id.clone(),
                    measured: format!("偏差 {:.2} ms", drift_ms),
                    expected: format!("<= {:.2} ms", self.profile.max_stem_duration_drift_ms),
                    message: format!(
                        "资产「{}」与基准资产「{}」的时长偏差为 {:.2} ms，超出允许对齐误差 {:.2} ms",
                        asset.display_name,
                        reference_asset.display_name,
                        drift_ms,
                        self.profile.max_stem_duration_drift_ms
                    ),
                });
            }

            if let Some(master) = master_asset {
                if matches!(asset.role, DeliveryAssetRole::Stem(_))
                    && !asset.metrics.is_all_silent
                    && !master.metrics.is_all_silent
                {
                    let max_allowed_stem_lufs = master.metrics.integrated_lufs
                        + self.profile.allow_stem_louder_than_master_db;
                    if asset.metrics.integrated_lufs > max_allowed_stem_lufs {
                        package_findings.push(ComplianceFinding {
                            rule: CheckRuleCode::StemLoudnessVsMaster,
                            severity: FindingSeverity::Warning,
                            asset_id: asset.asset_id.clone(),
                            measured: format!("{:.2} LUFS", asset.metrics.integrated_lufs),
                            expected: format!("<= {:.2} LUFS", max_allowed_stem_lufs),
                            message: format!(
                                "分轨「{}」（{}）综合响度 {:.2} LUFS 高于母带允许上限 {:.2} LUFS，存在合轨过载风险",
                                asset.display_name,
                                asset.role.label_zh(),
                                asset.metrics.integrated_lufs,
                                max_allowed_stem_lufs
                            ),
                        });
                    }
                }
            }
        }

        let mut failed_asset_ids = BTreeSet::new();
        let mut rule_violation_counts = BTreeMap::new();
        let mut total_errors = 0usize;
        let mut total_warnings = 0usize;

        for report in &asset_reports {
            total_errors += report.error_count;
            total_warnings += report.warning_count;
            if !report.passed {
                failed_asset_ids.insert(report.asset_id.clone());
            }
            for finding in &report.findings {
                if self.is_violation(finding.severity) {
                    let count = rule_violation_counts.entry(finding.rule).or_insert(0);
                    *count += 1;
                }
            }
        }

        for finding in &package_findings {
            match finding.severity {
                FindingSeverity::Error => total_errors += 1,
                FindingSeverity::Warning => total_warnings += 1,
                FindingSeverity::Pass => {}
            }
            if self.is_violation(finding.severity) {
                let count = rule_violation_counts.entry(finding.rule).or_insert(0);
                *count += 1;
                failed_asset_ids.insert(finding.asset_id.clone());
            }
        }

        let passed =
            total_errors == 0 && (!self.profile.treat_warnings_as_errors || total_warnings == 0);

        Ok(PackageComplianceReport {
            package_id: package.package_id.clone(),
            project_name: package.project_name.clone(),
            target: self.profile.target,
            passed,
            total_assets: package.assets.len(),
            failed_asset_ids,
            rule_violation_counts,
            asset_reports,
            package_findings,
            total_errors,
            total_warnings,
        })
    }

    pub fn check_package_across_targets(
        package: &DeliveryPackage,
        targets: &[DeliveryTarget],
    ) -> Result<BTreeMap<DeliveryTarget, PackageComplianceReport>, CheckerError> {
        let mut reports = BTreeMap::new();
        for &target in targets {
            let checker = Self::for_target(target)?;
            let report = checker.check_package(package)?;
            reports.insert(target, report);
        }
        Ok(reports)
    }

    pub fn measure_pcm_interleaved(
        samples: &[f64],
        format: AudioFormatSpec,
        silence_threshold_dbfs: f64,
    ) -> Result<MeasuredPcmStats, CheckerError> {
        format.validate()?;
        if !silence_threshold_dbfs.is_finite() || silence_threshold_dbfs >= 0.0 {
            return Err(CheckerError::InvalidProfile {
                detail: String::from("静音判定阈值必须小于 0.0 dBFS"),
            });
        }
        let channels = usize::from(format.channel_count);
        let expected_samples = (format.frame_count as usize)
            .checked_mul(channels)
            .ok_or_else(|| CheckerError::InvalidPcmBuffer {
                detail: String::from("帧数与声道数乘积溢出"),
            })?;
        if samples.len() != expected_samples {
            return Err(CheckerError::InvalidPcmBuffer {
                detail: format!(
                    "采样总数不匹配：实际 {} 个，预期 {} 个",
                    samples.len(),
                    expected_samples
                ),
            });
        }
        for (idx, &val) in samples.iter().enumerate() {
            if !val.is_finite() {
                return Err(CheckerError::InvalidPcmBuffer {
                    detail: format!("第 {} 个采样值为非法非有限浮点数", idx),
                });
            }
        }

        let frames = format.frame_count as usize;
        let threshold_linear = db_to_linear(silence_threshold_dbfs);

        let mut channel_sums = vec![0.0_f64; channels];
        let mut sample_peak = 0.0_f64;
        let mut first_active_frame: Option<usize> = None;
        let mut last_active_frame: Option<usize> = None;

        for frame_idx in 0..frames {
            let base = frame_idx * channels;
            let mut frame_peak = 0.0_f64;
            for ch in 0..channels {
                let s = samples[base + ch];
                channel_sums[ch] += s;
                let a = s.abs();
                if a > frame_peak {
                    frame_peak = a;
                }
                if a > sample_peak {
                    sample_peak = a;
                }
            }
            if frame_peak >= threshold_linear {
                if first_active_frame.is_none() {
                    first_active_frame = Some(frame_idx);
                }
                last_active_frame = Some(frame_idx);
            }
        }

        let channel_dc_offsets: Vec<f64> = channel_sums
            .iter()
            .map(|&sum| sum / (frames as f64))
            .collect();
        let mut worst_dc_offset = 0.0_f64;
        for &dc in &channel_dc_offsets {
            if dc.abs() > worst_dc_offset.abs() {
                worst_dc_offset = dc;
            }
        }

        let true_peak_linear = compute_true_peak_4x(samples, frames, channels);
        let true_peak_dbtp = linear_to_db(true_peak_linear);
        let sample_peak_dbfs = linear_to_db(sample_peak);

        let sr = format.sample_rate_hz as f64;
        let (head_silence_ms, tail_silence_ms, is_all_silent) =
            match (first_active_frame, last_active_frame) {
                (Some(first), Some(last)) => {
                    let head_frames = first as f64;
                    let tail_frames = (frames - 1 - last) as f64;
                    (head_frames * 1000.0 / sr, tail_frames * 1000.0 / sr, false)
                }
                _ => {
                    let total_ms = (frames as f64) * 1000.0 / sr;
                    (total_ms, total_ms, true)
                }
            };

        let (integrated_lufs, loudness_range_lu, max_short_term_lufs, max_momentary_lufs) =
            if is_all_silent {
                (-70.0, 0.0, Some(-70.0), Some(-70.0))
            } else {
                compute_gated_loudness_stats(samples, frames, channels, format.sample_rate_hz)
            };

        let metrics = LoudnessMetrics {
            integrated_lufs,
            true_peak_dbtp,
            loudness_range_lu,
            max_short_term_lufs,
            max_momentary_lufs,
            head_silence_ms,
            tail_silence_ms,
            dc_offset_linear: worst_dc_offset,
            is_all_silent,
        };

        Ok(MeasuredPcmStats {
            metrics,
            channel_dc_offsets,
            sample_peak_dbfs,
        })
    }

    fn is_violation(&self, severity: FindingSeverity) -> bool {
        match severity {
            FindingSeverity::Error => true,
            FindingSeverity::Warning => self.profile.treat_warnings_as_errors,
            FindingSeverity::Pass => false,
        }
    }

    fn check_format_rules(&self, asset: &DeliveryAsset, findings: &mut Vec<ComplianceFinding>) {
        if !self
            .profile
            .allowed_sample_rates_hz
            .contains(&asset.format.sample_rate_hz)
        {
            findings.push(ComplianceFinding {
                rule: CheckRuleCode::SampleRateAllowed,
                severity: FindingSeverity::Error,
                asset_id: asset.asset_id.clone(),
                measured: format!("{} Hz", asset.format.sample_rate_hz),
                expected: format_u32_set(&self.profile.allowed_sample_rates_hz, "Hz"),
                message: format!(
                    "资产「{}」采样率 {} Hz 不在规范「{}」允许范围内",
                    asset.display_name, asset.format.sample_rate_hz, self.profile.profile_name
                ),
            });
        }
        if !self
            .profile
            .allowed_bit_depths
            .contains(&asset.format.bit_depth)
        {
            findings.push(ComplianceFinding {
                rule: CheckRuleCode::BitDepthAllowed,
                severity: FindingSeverity::Error,
                asset_id: asset.asset_id.clone(),
                measured: format!("{} bit", asset.format.bit_depth),
                expected: format_u16_set(&self.profile.allowed_bit_depths, "bit"),
                message: format!(
                    "资产「{}」位深 {} bit 不在规范「{}」允许范围内",
                    asset.display_name, asset.format.bit_depth, self.profile.profile_name
                ),
            });
        }
        if !self
            .profile
            .allowed_channel_counts
            .contains(&asset.format.channel_count)
        {
            findings.push(ComplianceFinding {
                rule: CheckRuleCode::ChannelCountAllowed,
                severity: FindingSeverity::Error,
                asset_id: asset.asset_id.clone(),
                measured: format!("{} 声道", asset.format.channel_count),
                expected: format_u16_set(&self.profile.allowed_channel_counts, "声道"),
                message: format!(
                    "资产「{}」声道数（{}）不符合规范「{}」要求",
                    asset.display_name, asset.format.channel_count, self.profile.profile_name
                ),
            });
        }
    }

    fn check_silence_and_dc_rules(
        &self,
        asset: &DeliveryAsset,
        findings: &mut Vec<ComplianceFinding>,
    ) {
        if asset.metrics.is_all_silent {
            findings.push(ComplianceFinding {
                rule: CheckRuleCode::FullTrackSilence,
                severity: FindingSeverity::Error,
                asset_id: asset.asset_id.clone(),
                measured: String::from("全轨静音"),
                expected: String::from("包含有效音频信号"),
                message: format!(
                    "资产「{}」检测到全轨静音，低于静音阈值 {:.1} dBFS",
                    asset.display_name, self.profile.silence_threshold_dbfs
                ),
            });
        } else {
            if asset.metrics.head_silence_ms < self.profile.min_head_silence_ms {
                findings.push(ComplianceFinding {
                    rule: CheckRuleCode::HeadSilenceDuration,
                    severity: FindingSeverity::Error,
                    asset_id: asset.asset_id.clone(),
                    measured: format!("{:.1} ms", asset.metrics.head_silence_ms),
                    expected: format!(
                        "{:.1}..={:.1} ms",
                        self.profile.min_head_silence_ms, self.profile.max_head_silence_ms
                    ),
                    message: format!(
                        "资产「{}」前导静音时长仅 {:.1} ms，低于下限 {:.1} ms，存在音频切头风险",
                        asset.display_name,
                        asset.metrics.head_silence_ms,
                        self.profile.min_head_silence_ms
                    ),
                });
            } else if asset.metrics.head_silence_ms > self.profile.max_head_silence_ms {
                findings.push(ComplianceFinding {
                    rule: CheckRuleCode::HeadSilenceDuration,
                    severity: FindingSeverity::Warning,
                    asset_id: asset.asset_id.clone(),
                    measured: format!("{:.1} ms", asset.metrics.head_silence_ms),
                    expected: format!(
                        "{:.1}..={:.1} ms",
                        self.profile.min_head_silence_ms, self.profile.max_head_silence_ms
                    ),
                    message: format!(
                        "资产「{}」前导静音时长 {:.1} ms 超出建议上限 {:.1} ms",
                        asset.display_name,
                        asset.metrics.head_silence_ms,
                        self.profile.max_head_silence_ms
                    ),
                });
            }

            if asset.metrics.tail_silence_ms < self.profile.min_tail_silence_ms {
                findings.push(ComplianceFinding {
                    rule: CheckRuleCode::TailSilenceDuration,
                    severity: FindingSeverity::Error,
                    asset_id: asset.asset_id.clone(),
                    measured: format!("{:.1} ms", asset.metrics.tail_silence_ms),
                    expected: format!(
                        "{:.1}..={:.1} ms",
                        self.profile.min_tail_silence_ms, self.profile.max_tail_silence_ms
                    ),
                    message: format!(
                        "资产「{}」尾部静音时长仅 {:.1} ms，低于下限 {:.1} ms，存在尾音或混响截断风险",
                        asset.display_name,
                        asset.metrics.tail_silence_ms,
                        self.profile.min_tail_silence_ms
                    ),
                });
            } else if asset.metrics.tail_silence_ms > self.profile.max_tail_silence_ms {
                findings.push(ComplianceFinding {
                    rule: CheckRuleCode::TailSilenceDuration,
                    severity: FindingSeverity::Warning,
                    asset_id: asset.asset_id.clone(),
                    measured: format!("{:.1} ms", asset.metrics.tail_silence_ms),
                    expected: format!(
                        "{:.1}..={:.1} ms",
                        self.profile.min_tail_silence_ms, self.profile.max_tail_silence_ms
                    ),
                    message: format!(
                        "资产「{}」尾部静音时长 {:.1} ms 超出建议上限 {:.1} ms",
                        asset.display_name,
                        asset.metrics.tail_silence_ms,
                        self.profile.max_tail_silence_ms
                    ),
                });
            }
        }

        let abs_dc = asset.metrics.dc_offset_linear.abs();
        if abs_dc > self.profile.max_dc_offset_linear {
            findings.push(ComplianceFinding {
                rule: CheckRuleCode::DcOffset,
                severity: FindingSeverity::Error,
                asset_id: asset.asset_id.clone(),
                measured: format!(
                    "{:.6}（{:.2}%）",
                    asset.metrics.dc_offset_linear,
                    abs_dc * 100.0
                ),
                expected: format!(
                    "<= {:.6}（{:.2}%）",
                    self.profile.max_dc_offset_linear,
                    self.profile.max_dc_offset_linear * 100.0
                ),
                message: format!(
                    "资产「{}」直流偏置绝对值 {:.6} 超出上限 {:.6}，请先执行去直流滤波",
                    asset.display_name, abs_dc, self.profile.max_dc_offset_linear
                ),
            });
        }
    }

    fn check_true_peak_rule(&self, asset: &DeliveryAsset, findings: &mut Vec<ComplianceFinding>) {
        let tp = asset.metrics.true_peak_dbtp;
        let ceiling = self.profile.max_true_peak_dbtp;
        let warn_floor = ceiling - self.profile.true_peak_warning_margin_db;

        if tp > ceiling {
            findings.push(ComplianceFinding {
                rule: CheckRuleCode::TruePeakCeiling,
                severity: FindingSeverity::Error,
                asset_id: asset.asset_id.clone(),
                measured: format!("{:.2} dBTP", tp),
                expected: format!("<= {:.2} dBTP", ceiling),
                message: format!(
                    "资产「{}」真峰值 {:.2} dBTP 超出规范上限 {:.2} dBTP（超限 {:.2} dB）",
                    asset.display_name,
                    tp,
                    ceiling,
                    tp - ceiling
                ),
            });
        } else if self.profile.true_peak_warning_margin_db > 0.0 && tp > warn_floor {
            findings.push(ComplianceFinding {
                rule: CheckRuleCode::TruePeakCeiling,
                severity: FindingSeverity::Warning,
                asset_id: asset.asset_id.clone(),
                measured: format!("{:.2} dBTP", tp),
                expected: format!(
                    "<= {:.2} dBTP（建议余量 {:.2} dB）",
                    ceiling, self.profile.true_peak_warning_margin_db
                ),
                message: format!(
                    "资产「{}」真峰值 {:.2} dBTP 逼近上限 {:.2} dBTP，有损转码时存在削波风险",
                    asset.display_name, tp, ceiling
                ),
            });
        }
    }

    fn check_master_loudness_rules(
        &self,
        asset: &DeliveryAsset,
        findings: &mut Vec<ComplianceFinding>,
    ) {
        let min_lufs = self.profile.target_integrated_lufs - self.profile.loudness_tolerance_lu;
        let max_lufs = self.profile.target_integrated_lufs + self.profile.loudness_tolerance_lu;
        let lufs = asset.metrics.integrated_lufs;

        if lufs < min_lufs || lufs > max_lufs {
            let direction = if lufs < min_lufs { "偏低" } else { "偏高" };
            findings.push(ComplianceFinding {
                rule: CheckRuleCode::IntegratedLoudness,
                severity: FindingSeverity::Error,
                asset_id: asset.asset_id.clone(),
                measured: format!("{:.2} LUFS", lufs),
                expected: format!(
                    "{:.2} ± {:.2} LUFS（{:.2}..={:.2}）",
                    self.profile.target_integrated_lufs,
                    self.profile.loudness_tolerance_lu,
                    min_lufs,
                    max_lufs
                ),
                message: format!(
                    "资产「{}」综合响度 {:.2} LUFS {}，不符合「{}」目标 {:.2} ± {:.2} LUFS",
                    asset.display_name,
                    lufs,
                    direction,
                    self.profile.profile_name,
                    self.profile.target_integrated_lufs,
                    self.profile.loudness_tolerance_lu
                ),
            });
        }

        let lra = asset.metrics.loudness_range_lu;
        if lra < self.profile.min_lra_lu {
            findings.push(ComplianceFinding {
                rule: CheckRuleCode::LoudnessRange,
                severity: FindingSeverity::Warning,
                asset_id: asset.asset_id.clone(),
                measured: format!("{:.2} LU", lra),
                expected: format!(
                    "{:.2}..={:.2} LU",
                    self.profile.min_lra_lu, self.profile.max_lra_lu
                ),
                message: format!(
                    "资产「{}」响度范围 {:.2} LU 低于下限 {:.2} LU，动态可能过度压缩",
                    asset.display_name, lra, self.profile.min_lra_lu
                ),
            });
        } else if lra > self.profile.max_lra_lu {
            findings.push(ComplianceFinding {
                rule: CheckRuleCode::LoudnessRange,
                severity: FindingSeverity::Error,
                asset_id: asset.asset_id.clone(),
                measured: format!("{:.2} LU", lra),
                expected: format!(
                    "{:.2}..={:.2} LU",
                    self.profile.min_lra_lu, self.profile.max_lra_lu
                ),
                message: format!(
                    "资产「{}」响度范围 {:.2} LU 超出上限 {:.2} LU，动态起伏过大",
                    asset.display_name, lra, self.profile.max_lra_lu
                ),
            });
        }

        if let (Some(limit), Some(measured)) = (
            self.profile.max_short_term_lufs,
            asset.metrics.max_short_term_lufs,
        ) {
            if measured > limit {
                findings.push(ComplianceFinding {
                    rule: CheckRuleCode::ShortTermMaxLoudness,
                    severity: FindingSeverity::Error,
                    asset_id: asset.asset_id.clone(),
                    measured: format!("{:.2} LUFS", measured),
                    expected: format!("<= {:.2} LUFS", limit),
                    message: format!(
                        "资产「{}」最大短期响度 {:.2} LUFS 超出上限 {:.2} LUFS",
                        asset.display_name, measured, limit
                    ),
                });
            }
        }

        if let (Some(limit), Some(measured)) = (
            self.profile.max_momentary_lufs,
            asset.metrics.max_momentary_lufs,
        ) {
            if measured > limit {
                findings.push(ComplianceFinding {
                    rule: CheckRuleCode::MomentaryMaxLoudness,
                    severity: FindingSeverity::Error,
                    asset_id: asset.asset_id.clone(),
                    measured: format!("{:.2} LUFS", measured),
                    expected: format!("<= {:.2} LUFS", limit),
                    message: format!(
                        "资产「{}」最大瞬时响度 {:.2} LUFS 超出上限 {:.2} LUFS",
                        asset.display_name, measured, limit
                    ),
                });
            }
        }
    }

    fn build_gain_recommendation(&self, metrics: &LoudnessMetrics) -> GainRecommendation {
        let gain_db = self.profile.target_integrated_lufs - metrics.integrated_lufs;
        let projected_lufs = metrics.integrated_lufs + gain_db;
        let projected_tp = metrics.true_peak_dbtp + gain_db;
        let requires_limiter = projected_tp > self.profile.max_true_peak_dbtp;
        let summary_zh = if gain_db.abs() <= 0.05 && !requires_limiter {
            String::from("当前综合响度与真峰值已贴合目标，无需增益调整")
        } else if requires_limiter {
            format!(
                "建议整体增益调整 {:+.2} dB 以对齐 {:.2} LUFS，调整后预测真峰值为 {:.2} dBTP（超出上限 {:.2} dBTP），需启用真峰值限制器",
                gain_db,
                self.profile.target_integrated_lufs,
                projected_tp,
                self.profile.max_true_peak_dbtp
            )
        } else {
            format!(
                "建议整体增益调整 {:+.2} dB 以对齐 {:.2} LUFS，调整后预测真峰值为 {:.2} dBTP，满足上限要求",
                gain_db, self.profile.target_integrated_lufs, projected_tp
            )
        };
        GainRecommendation {
            recommended_gain_db: gain_db,
            projected_integrated_lufs: projected_lufs,
            projected_true_peak_dbtp: projected_tp,
            requires_true_peak_limiter: requires_limiter,
            summary_zh,
        }
    }
}

fn validate_finite(field: &str, value: f64) -> Result<(), CheckerError> {
    if !value.is_finite() {
        return Err(CheckerError::InvalidMetric {
            field: String::from(field),
            detail: String::from("数值必须为有限浮点数"),
        });
    }
    Ok(())
}

fn build_u32_set(values: &[u32]) -> BTreeSet<u32> {
    let mut set = BTreeSet::new();
    for &v in values {
        set.insert(v);
    }
    set
}

fn build_u16_set(values: &[u16]) -> BTreeSet<u16> {
    let mut set = BTreeSet::new();
    for &v in values {
        set.insert(v);
    }
    set
}

fn format_u32_set(set: &BTreeSet<u32>, unit: &str) -> String {
    let parts: Vec<String> = set.iter().map(|v| format!("{} {}", v, unit)).collect();
    parts.join(" / ")
}

fn format_u16_set(set: &BTreeSet<u16>, unit: &str) -> String {
    let parts: Vec<String> = set.iter().map(|v| format!("{} {}", v, unit)).collect();
    parts.join(" / ")
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    if linear <= 1e-12 {
        -240.0
    } else {
        20.0 * linear.log10()
    }
}

fn compute_true_peak_4x(samples: &[f64], frames: usize, channels: usize) -> f64 {
    let mut peak = 0.0_f64;
    for ch in 0..channels {
        for f in 0..frames {
            let y1 = samples[f * channels + ch];
            if y1.abs() > peak {
                peak = y1.abs();
            }
            if frames >= 4 && f + 1 < frames {
                let y0 = if f == 0 {
                    y1
                } else {
                    samples[(f - 1) * channels + ch]
                };
                let y2 = samples[(f + 1) * channels + ch];
                let y3 = if f + 2 < frames {
                    samples[(f + 2) * channels + ch]
                } else {
                    y2
                };
                for step in 1..4 {
                    let t = (step as f64) * 0.25;
                    let interp = catmull_rom(y0, y1, y2, y3, t).abs();
                    if interp > peak {
                        peak = interp;
                    }
                }
            }
        }
    }
    peak
}

fn catmull_rom(y0: f64, y1: f64, y2: f64, y3: f64, t: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * y1)
        + (-y0 + y2) * t
        + (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3) * t2
        + (-y0 + 3.0 * y1 - 3.0 * y2 + y3) * t3)
}

fn compute_gated_loudness_stats(
    samples: &[f64],
    frames: usize,
    channels: usize,
    sample_rate_hz: u32,
) -> (f64, f64, Option<f64>, Option<f64>) {
    let mut frame_powers = Vec::with_capacity(frames);
    for f in 0..frames {
        let base = f * channels;
        let mut sum_sq = 0.0_f64;
        for ch in 0..channels {
            let s = samples[base + ch];
            sum_sq += s * s;
        }
        frame_powers.push(sum_sq);
    }

    let momentary_len = ((sample_rate_hz as f64) * 0.4).round().max(1.0) as usize;
    let momentary_hop = ((sample_rate_hz as f64) * 0.1).round().max(1.0) as usize;
    let momentary_blocks = collect_block_energies(&frame_powers, momentary_len, momentary_hop);

    let mut abs_gated = Vec::new();
    let mut max_momentary: Option<f64> = None;
    for &energy in &momentary_blocks {
        let lufs = energy_to_lufs(energy);
        max_momentary = Some(match max_momentary {
            Some(prev) => prev.max(lufs),
            None => lufs,
        });
        if lufs > -70.0 {
            abs_gated.push(energy);
        }
    }

    let integrated_lufs = if abs_gated.is_empty() {
        let mean_energy = mean_slice(&frame_powers);
        energy_to_lufs(mean_energy)
    } else {
        let ungated_mean = mean_slice(&abs_gated);
        let relative_gate_lufs = energy_to_lufs(ungated_mean) - 10.0;
        let mut rel_gated = Vec::new();
        for &energy in &abs_gated {
            if energy_to_lufs(energy) > relative_gate_lufs {
                rel_gated.push(energy);
            }
        }
        if rel_gated.is_empty() {
            energy_to_lufs(ungated_mean)
        } else {
            energy_to_lufs(mean_slice(&rel_gated))
        }
    };

    let short_term_len = ((sample_rate_hz as f64) * 3.0).round().max(1.0) as usize;
    let short_term_hop = ((sample_rate_hz as f64) * 0.5).round().max(1.0) as usize;
    let short_term_blocks = collect_block_energies(&frame_powers, short_term_len, short_term_hop);

    let mut st_lufs_values = Vec::new();
    let mut max_short_term: Option<f64> = None;
    for &energy in &short_term_blocks {
        let lufs = energy_to_lufs(energy);
        max_short_term = Some(match max_short_term {
            Some(prev) => prev.max(lufs),
            None => lufs,
        });
        if lufs > -70.0 {
            st_lufs_values.push(lufs);
        }
    }

    let loudness_range_lu = if st_lufs_values.len() < 2 {
        0.0
    } else {
        st_lufs_values.sort_by(|a, b| a.total_cmp(b));
        let p10 = percentile_sorted(&st_lufs_values, 0.10);
        let p95 = percentile_sorted(&st_lufs_values, 0.95);
        (p95 - p10).max(0.0)
    };

    (
        integrated_lufs,
        loudness_range_lu,
        max_short_term,
        max_momentary,
    )
}

fn collect_block_energies(frame_powers: &[f64], block_len: usize, hop: usize) -> Vec<f64> {
    if frame_powers.is_empty() {
        return Vec::new();
    }
    if frame_powers.len() <= block_len {
        return vec![mean_slice(frame_powers)];
    }
    let mut prefix = Vec::with_capacity(frame_powers.len() + 1);
    prefix.push(0.0_f64);
    for &p in frame_powers {
        let last = match prefix.last() {
            Some(&v) => v,
            None => 0.0,
        };
        prefix.push(last + p);
    }
    let mut result = Vec::new();
    let mut start = 0usize;
    while start + block_len <= frame_powers.len() {
        let sum = prefix[start + block_len] - prefix[start];
        result.push(sum / (block_len as f64));
        start += hop;
    }
    result
}

fn mean_slice(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    for &v in values {
        sum += v;
    }
    sum / (values.len() as f64)
}

fn energy_to_lufs(energy: f64) -> f64 {
    if energy <= 1e-12 {
        -70.0
    } else {
        -0.691 + 10.0 * energy.log10()
    }
}

fn percentile_sorted(sorted: &[f64], ratio: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let max_idx = (sorted.len() - 1) as f64;
    let pos = (ratio.clamp(0.0, 1.0)) * max_idx;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    if lo == hi {
        sorted[lo]
    } else {
        let frac = pos - (lo as f64);
        sorted[lo] + (sorted[hi] - sorted[lo]) * frac
    }
}

#[cfg(test)]
mod tests;
