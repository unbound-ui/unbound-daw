use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeliveryPlatform {
    Spotify,
    AppleMusic,
    YouTube,
    Tidal,
    AmazonMusic,
    Deezer,
    SoundCloud,
    BroadcastEbuR128,
    BroadcastAtscA85,
    BroadcastArbTrB32,
    PodcastMono,
    PodcastStereo,
    CinemaTrailer,
    Custom,
}

impl DeliveryPlatform {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::Spotify => "spotify",
            Self::AppleMusic => "apple_music",
            Self::YouTube => "youtube",
            Self::Tidal => "tidal",
            Self::AmazonMusic => "amazon_music",
            Self::Deezer => "deezer",
            Self::SoundCloud => "soundcloud",
            Self::BroadcastEbuR128 => "broadcast_ebu_r128",
            Self::BroadcastAtscA85 => "broadcast_atsc_a85",
            Self::BroadcastArbTrB32 => "broadcast_arb_tr_b32",
            Self::PodcastMono => "podcast_mono",
            Self::PodcastStereo => "podcast_stereo",
            Self::CinemaTrailer => "cinema_trailer",
            Self::Custom => "custom",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Spotify => "Spotify 流媒体",
            Self::AppleMusic => "Apple Music 流媒体",
            Self::YouTube => "YouTube 视频与音乐",
            Self::Tidal => "Tidal 高解析流媒体",
            Self::AmazonMusic => "Amazon Music 流媒体",
            Self::Deezer => "Deezer 流媒体",
            Self::SoundCloud => "SoundCloud 流媒体",
            Self::BroadcastEbuR128 => "EBU R128 广播电视",
            Self::BroadcastAtscA85 => "ATSC A/85 北美广播",
            Self::BroadcastArbTrB32 => "ARIB TR-B32 日本广播",
            Self::PodcastMono => "单声道播客",
            Self::PodcastStereo => "立体声播客",
            Self::CinemaTrailer => "影院预告片",
            Self::Custom => "自定义目标平台",
        }
    }

    pub fn all_standard_platforms() -> Vec<Self> {
        vec![
            Self::Spotify,
            Self::AppleMusic,
            Self::YouTube,
            Self::Tidal,
            Self::AmazonMusic,
            Self::Deezer,
            Self::SoundCloud,
            Self::BroadcastEbuR128,
            Self::BroadcastAtscA85,
            Self::BroadcastArbTrB32,
            Self::PodcastMono,
            Self::PodcastStereo,
            Self::CinemaTrailer,
        ]
    }

    pub fn is_broadcast(&self) -> bool {
        matches!(
            self,
            Self::BroadcastEbuR128 | Self::BroadcastAtscA85 | Self::BroadcastArbTrB32
        )
    }

    pub fn is_streaming(&self) -> bool {
        matches!(
            self,
            Self::Spotify
                | Self::AppleMusic
                | Self::YouTube
                | Self::Tidal
                | Self::AmazonMusic
                | Self::Deezer
                | Self::SoundCloud
        )
    }

    pub fn is_podcast(&self) -> bool {
        matches!(self, Self::PodcastMono | Self::PodcastStereo)
    }
}

impl fmt::Display for DeliveryPlatform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LoudnessStandard {
    ItuBs1770Rev4,
    EbuR128Rev2023,
    AtscA85,
    AribTrB32,
    AesTd1008,
    CustomStandard,
}

impl LoudnessStandard {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::ItuBs1770Rev4 => "ITU-R BS.1770-4",
            Self::EbuR128Rev2023 => "EBU R128-2023",
            Self::AtscA85 => "ATSC A/85",
            Self::AribTrB32 => "ARIB TR-B32",
            Self::AesTd1008 => "AES TD1008",
            Self::CustomStandard => "自定义响度标准",
        }
    }
}

impl fmt::Display for LoudnessStandard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TruePeakPolicy {
    StrictCeiling,
    AdvisoryCeiling,
    DynamicHeadroom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Blocker,
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Blocker => "阻断",
            Self::Error => "错误",
            Self::Warning => "警告",
            Self::Info => "提示",
        }
    }

    pub fn weight(&self) -> u8 {
        match self {
            Self::Blocker => 4,
            Self::Error => 3,
            Self::Warning => 2,
            Self::Info => 1,
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CheckCategory {
    IntegratedLoudness,
    TruePeak,
    LoudnessRange,
    ShortTermPeak,
    MomentaryPeak,
    DialogAnchor,
    DynamicRange,
    PhaseCorrelation,
    DcOffset,
    SilenceTrim,
    SampleRateBitDepth,
    ChecksumIntegrity,
    MetadataCompleteness,
    CueSheetValidity,
    ArtworkCompliance,
    IsrcUpcFormat,
    StemSyncAlignment,
    DitherPolicy,
}

impl CheckCategory {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::IntegratedLoudness => "综合响度",
            Self::TruePeak => "真峰值",
            Self::LoudnessRange => "响度范围",
            Self::ShortTermPeak => "短时峰值响度",
            Self::MomentaryPeak => "瞬时峰值响度",
            Self::DialogAnchor => "对白锚点响度",
            Self::DynamicRange => "动态范围",
            Self::PhaseCorrelation => "相位相关性",
            Self::DcOffset => "直流偏移",
            Self::SilenceTrim => "首尾静音裁剪",
            Self::SampleRateBitDepth => "采样率与位深",
            Self::ChecksumIntegrity => "校验和完整性",
            Self::MetadataCompleteness => "元数据完整性",
            Self::CueSheetValidity => "分轨索引有效性",
            Self::ArtworkCompliance => "封面图合规性",
            Self::IsrcUpcFormat => "ISRC 与 UPC 编码格式",
            Self::StemSyncAlignment => "分轨同步对齐",
            Self::DitherPolicy => "抖动策略",
        }
    }
}

impl fmt::Display for CheckCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChecklistStatus {
    Pending,
    Passed,
    Failed,
    Waived,
    Skipped,
    Blocked,
}

impl ChecklistStatus {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Pending => "待检查",
            Self::Passed => "已通过",
            Self::Failed => "未通过",
            Self::Waived => "已豁免",
            Self::Skipped => "已跳过",
            Self::Blocked => "已阻断",
        }
    }

    pub fn can_transition_to(&self, next: Self) -> bool {
        if *self == next {
            return true;
        }
        match (self, next) {
            (
                Self::Pending,
                Self::Passed | Self::Failed | Self::Skipped | Self::Blocked | Self::Waived,
            ) => true,
            (Self::Blocked, Self::Pending | Self::Failed | Self::Skipped) => true,
            (Self::Failed, Self::Pending | Self::Passed | Self::Waived | Self::Blocked) => true,
            (Self::Waived, Self::Pending | Self::Passed | Self::Failed) => true,
            (Self::Passed, Self::Pending | Self::Failed) => true,
            (Self::Skipped, Self::Pending | Self::Passed | Self::Failed) => true,
            _ => false,
        }
    }

    pub fn is_terminal_satisfied(&self) -> bool {
        matches!(self, Self::Passed | Self::Waived | Self::Skipped)
    }
}

impl fmt::Display for ChecklistStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeliverableFormat {
    Wav24Bit48k,
    Wav24Bit44k1,
    Wav24Bit96k,
    Wav16Bit44k1,
    Flac24Bit,
    Flac16Bit,
    BwfBroadcast,
    Aiff24Bit,
    AdmBwfDolbyAtmos,
    Mp3Cbr320,
    Aac256,
    DdpImage,
}

impl DeliverableFormat {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Wav24Bit48k => "WAV 24-bit 48kHz",
            Self::Wav24Bit44k1 => "WAV 24-bit 44.1kHz",
            Self::Wav24Bit96k => "WAV 24-bit 96kHz",
            Self::Wav16Bit44k1 => "WAV 16-bit 44.1kHz",
            Self::Flac24Bit => "FLAC 24-bit",
            Self::Flac16Bit => "FLAC 16-bit",
            Self::BwfBroadcast => "BWF 广播母带",
            Self::Aiff24Bit => "AIFF 24-bit",
            Self::AdmBwfDolbyAtmos => "ADM BWF 杜比全景声",
            Self::Mp3Cbr320 => "MP3 CBR 320kbps",
            Self::Aac256 => "AAC 256kbps",
            Self::DdpImage => "DDP 镜像",
        }
    }

    pub fn is_lossless(&self) -> bool {
        !matches!(self, Self::Mp3Cbr320 | Self::Aac256)
    }

    pub fn requires_bwf_chunk(&self) -> bool {
        matches!(self, Self::BwfBroadcast | Self::AdmBwfDolbyAtmos)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GateDecision {
    Approved,
    ApprovedWithWaivers,
    Rejected,
    Incomplete,
    HoldForReview,
}

impl GateDecision {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Approved => "准予发行",
            Self::ApprovedWithWaivers => "豁免后准予发行",
            Self::Rejected => "驳回整改",
            Self::Incomplete => "未完成验收",
            Self::HoldForReview => "挂起复核",
        }
    }

    pub fn is_releasable(&self) -> bool {
        matches!(self, Self::Approved | Self::ApprovedWithWaivers)
    }
}

impl fmt::Display for GateDecision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WaiverScope {
    SinglePlatform,
    SingleCheck,
    EntireRelease,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WaiverStatus {
    Active,
    Expired,
    Revoked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReleaseStage {
    MixBounce,
    PreMaster,
    MasterCandidate,
    DistributionPackage,
    ArchivalFreeze,
}

impl ReleaseStage {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::MixBounce => "混音导出",
            Self::PreMaster => "预母带",
            Self::MasterCandidate => "母带候选版",
            Self::DistributionPackage => "发行交付包",
            Self::ArchivalFreeze => "归档冻结",
        }
    }

    pub fn requires_checksums(&self) -> bool {
        matches!(
            self,
            Self::MasterCandidate | Self::DistributionPackage | Self::ArchivalFreeze
        )
    }

    pub fn requires_strict_metadata(&self) -> bool {
        matches!(self, Self::DistributionPackage | Self::ArchivalFreeze)
    }
}

impl fmt::Display for ReleaseStage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SignOffRole {
    MasteringEngineer,
    MixEngineer,
    QualityAssurance,
    ComplianceOfficer,
    ReleaseProducer,
}

impl SignOffRole {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::MasteringEngineer => "母带工程师",
            Self::MixEngineer => "混音工程师",
            Self::QualityAssurance => "质量保证工程师",
            Self::ComplianceOfficer => "合规审计员",
            Self::ReleaseProducer => "发行制作人",
        }
    }
}

impl fmt::Display for SignOffRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComplianceError {
    EmptyIdentifier {
        field: String,
    },
    InvalidNumericRange {
        field: String,
        value: String,
        min: String,
        max: String,
    },
    NonFiniteMetric {
        field: String,
    },
    PlatformNotFound {
        platform_id: String,
    },
    DuplicatePlatform {
        platform_id: String,
    },
    DuplicateChecklistItem {
        item_id: String,
    },
    ChecklistItemNotFound {
        item_id: String,
    },
    DeliverableNotFound {
        deliverable_id: String,
    },
    DuplicateDeliverable {
        deliverable_id: String,
    },
    InvalidIsrc {
        isrc: String,
    },
    InvalidUpc {
        upc: String,
    },
    InvalidChecksum {
        checksum: String,
    },
    WaiverNotFound {
        waiver_id: String,
    },
    WaiverAlreadyExists {
        waiver_id: String,
    },
    WaiverExpired {
        waiver_id: String,
        current_epoch_ms: u64,
        expires_at_ms: u64,
    },
    BlockerCannotBeWaived {
        check_code: String,
    },
    InvalidTransition {
        from: ChecklistStatus,
        to: ChecklistStatus,
    },
    MissingRequiredSignOff {
        role: SignOffRole,
    },
    InvalidSessionRevision {
        revision: u64,
    },
    TooManyItems {
        collection: String,
        limit: usize,
    },
    DependencyNotMet {
        item_id: String,
        required_item_id: String,
    },
    CyclicDependency {
        item_id: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBitDepth {
        bit_depth: u8,
    },
    InvalidChannelCount {
        channels: u16,
    },
    DurationMismatch {
        deliverable_id: String,
        expected_ms: u64,
        actual_ms: u64,
        tolerance_ms: u64,
    },
    InvalidTimestamp {
        field: String,
        timestamp_ms: u64,
    },
    UnsupportedStandard {
        standard: String,
    },
    PolicyConflict {
        message: String,
    },
    InternalInvariantViolation {
        detail: String,
    },
}

impl fmt::Display for ComplianceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "标识字段不能为空：{}", field),
            Self::InvalidNumericRange {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "字段 {} 数值 {} 超出允许范围 [{}, {}]",
                    field, value, min, max
                )
            }
            Self::NonFiniteMetric { field } => write!(f, "指标字段 {} 包含非有限数值", field),
            Self::PlatformNotFound { platform_id } => {
                write!(f, "未找到目标平台配置：{}", platform_id)
            }
            Self::DuplicatePlatform { platform_id } => {
                write!(f, "目标平台配置重复：{}", platform_id)
            }
            Self::DuplicateChecklistItem { item_id } => write!(f, "检查单项已存在：{}", item_id),
            Self::ChecklistItemNotFound { item_id } => write!(f, "未找到检查单项：{}", item_id),
            Self::DeliverableNotFound { deliverable_id } => {
                write!(f, "未找到交付产物：{}", deliverable_id)
            }
            Self::DuplicateDeliverable { deliverable_id } => {
                write!(f, "交付产物重复：{}", deliverable_id)
            }
            Self::InvalidIsrc { isrc } => write!(f, "ISRC 编码格式无效：{}", isrc),
            Self::InvalidUpc { upc } => write!(f, "UPC 或 EAN 编码校验失败：{}", upc),
            Self::InvalidChecksum { checksum } => write!(f, "SHA-256 校验和格式无效：{}", checksum),
            Self::WaiverNotFound { waiver_id } => write!(f, "未找到豁免记录：{}", waiver_id),
            Self::WaiverAlreadyExists { waiver_id } => write!(f, "豁免记录已存在：{}", waiver_id),
            Self::WaiverExpired {
                waiver_id,
                current_epoch_ms,
                expires_at_ms,
            } => {
                write!(
                    f,
                    "豁免记录 {} 已过期，当前时间 {} 晚于失效时间 {}",
                    waiver_id, current_epoch_ms, expires_at_ms
                )
            }
            Self::BlockerCannotBeWaived { check_code } => {
                write!(f, "阻断级检查项 {} 不允许豁免", check_code)
            }
            Self::InvalidTransition { from, to } => {
                write!(f, "检查单状态不允许从 {} 流转至 {}", from, to)
            }
            Self::MissingRequiredSignOff { role } => write!(f, "缺少必需的签核角色：{}", role),
            Self::InvalidSessionRevision { revision } => write!(f, "会话修订号无效：{}", revision),
            Self::TooManyItems { collection, limit } => {
                write!(f, "集合 {} 元素数量超出上限 {}", collection, limit)
            }
            Self::DependencyNotMet {
                item_id,
                required_item_id,
            } => {
                write!(
                    f,
                    "检查项 {} 的前置依赖 {} 尚未满足",
                    item_id, required_item_id
                )
            }
            Self::CyclicDependency { item_id } => {
                write!(f, "检查单依赖存在循环引用，起始项：{}", item_id)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率不受支持：{} Hz", sample_rate_hz)
            }
            Self::InvalidBitDepth { bit_depth } => write!(f, "位深不受支持：{} bit", bit_depth),
            Self::InvalidChannelCount { channels } => write!(f, "声道数不受支持：{}", channels),
            Self::DurationMismatch {
                deliverable_id,
                expected_ms,
                actual_ms,
                tolerance_ms,
            } => {
                write!(
                    f,
                    "交付物 {} 时长不一致，预期 {} ms，实际 {} ms，允许误差 {} ms",
                    deliverable_id, expected_ms, actual_ms, tolerance_ms
                )
            }
            Self::InvalidTimestamp {
                field,
                timestamp_ms,
            } => {
                write!(f, "时间戳字段 {} 无效：{} ms", field, timestamp_ms)
            }
            Self::UnsupportedStandard { standard } => write!(f, "不支持的响度标准：{}", standard),
            Self::PolicyConflict { message } => write!(f, "策略配置冲突：{}", message),
            Self::InternalInvariantViolation { detail } => {
                write!(f, "内部不变量校验失败：{}", detail)
            }
        }
    }
}

impl std::error::Error for ComplianceError {}

#[derive(Debug, Clone, PartialEq)]
pub struct PlatformLoudnessProfile {
    pub platform: DeliveryPlatform,
    pub standard: LoudnessStandard,
    pub target_lufs: f64,
    pub tolerance_minus_lu: f64,
    pub tolerance_plus_lu: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub true_peak_policy: TruePeakPolicy,
    pub max_short_term_lufs: Option<f64>,
    pub max_momentary_lufs: Option<f64>,
    pub min_lra_lu: f64,
    pub max_lra_lu: f64,
    pub dialog_gated: bool,
    pub dialog_anchor_lufs: Option<f64>,
    pub min_sample_rate_hz: u32,
    pub min_bit_depth: u8,
    pub required_channels: Option<u16>,
    pub max_dc_offset: f64,
    pub min_phase_correlation: f64,
    pub max_leading_silence_ms: u64,
    pub max_trailing_silence_ms: u64,
    pub require_isrc: bool,
    pub require_upc: bool,
    pub require_artwork: bool,
    pub min_artwork_px: u32,
    pub require_lossless: bool,
}

impl PlatformLoudnessProfile {
    fn base(
        platform: DeliveryPlatform,
        standard: LoudnessStandard,
        target_lufs: f64,
        tolerance_minus_lu: f64,
        tolerance_plus_lu: f64,
        true_peak_ceiling_dbtp: f64,
        min_sample_rate_hz: u32,
        min_bit_depth: u8,
    ) -> Self {
        Self {
            platform,
            standard,
            target_lufs,
            tolerance_minus_lu,
            tolerance_plus_lu,
            true_peak_ceiling_dbtp,
            true_peak_policy: TruePeakPolicy::StrictCeiling,
            max_short_term_lufs: Some(target_lufs + 5.0),
            max_momentary_lufs: None,
            min_lra_lu: 2.0,
            max_lra_lu: 16.0,
            dialog_gated: false,
            dialog_anchor_lufs: None,
            min_sample_rate_hz,
            min_bit_depth,
            required_channels: Some(2),
            max_dc_offset: 0.001,
            min_phase_correlation: -0.2,
            max_leading_silence_ms: 500,
            max_trailing_silence_ms: 2000,
            require_isrc: true,
            require_upc: true,
            require_artwork: true,
            min_artwork_px: 1400,
            require_lossless: true,
        }
    }

    pub fn default_for(platform: DeliveryPlatform) -> Self {
        match platform {
            DeliveryPlatform::Spotify => {
                let mut p = Self::base(
                    platform,
                    LoudnessStandard::ItuBs1770Rev4,
                    -14.0,
                    1.5,
                    1.0,
                    -1.0,
                    44100,
                    16,
                );
                p.max_momentary_lufs = Some(-6.0);
                p
            }
            DeliveryPlatform::AppleMusic => {
                let mut p = Self::base(
                    platform,
                    LoudnessStandard::ItuBs1770Rev4,
                    -16.0,
                    1.5,
                    1.0,
                    -1.0,
                    44100,
                    24,
                );
                p.max_short_term_lufs = Some(-10.0);
                p.max_momentary_lufs = Some(-7.0);
                p.min_lra_lu = 2.5;
                p.max_lra_lu = 18.0;
                p.min_artwork_px = 3000;
                p
            }
            DeliveryPlatform::YouTube => {
                let mut p = Self::base(
                    platform,
                    LoudnessStandard::ItuBs1770Rev4,
                    -14.0,
                    2.0,
                    1.0,
                    -1.0,
                    48000,
                    24,
                );
                p.max_short_term_lufs = Some(-8.5);
                p.max_lra_lu = 18.0;
                p.max_dc_offset = 0.002;
                p.min_phase_correlation = -0.25;
                p.max_leading_silence_ms = 1000;
                p.max_trailing_silence_ms = 3000;
                p.require_isrc = false;
                p.require_upc = false;
                p.require_artwork = false;
                p.min_artwork_px = 0;
                p
            }
            DeliveryPlatform::Tidal => {
                let mut p = Self::base(
                    platform,
                    LoudnessStandard::ItuBs1770Rev4,
                    -14.0,
                    1.5,
                    1.0,
                    -1.0,
                    44100,
                    24,
                );
                p.max_lra_lu = 18.0;
                p.min_artwork_px = 1500;
                p
            }
            DeliveryPlatform::AmazonMusic => {
                let mut p = Self::base(
                    platform,
                    LoudnessStandard::ItuBs1770Rev4,
                    -14.0,
                    1.5,
                    1.0,
                    -2.0,
                    44100,
                    16,
                );
                p.min_artwork_px = 1600;
                p
            }
            DeliveryPlatform::Deezer => {
                let mut p = Self::base(
                    platform,
                    LoudnessStandard::ItuBs1770Rev4,
                    -15.0,
                    1.5,
                    1.0,
                    -1.0,
                    44100,
                    16,
                );
                p.max_short_term_lufs = None;
                p
            }
            DeliveryPlatform::SoundCloud => {
                let mut p = Self::base(
                    platform,
                    LoudnessStandard::ItuBs1770Rev4,
                    -14.0,
                    2.0,
                    1.5,
                    -1.0,
                    44100,
                    16,
                );
                p.true_peak_policy = TruePeakPolicy::AdvisoryCeiling;
                p.max_short_term_lufs = None;
                p.min_lra_lu = 1.5;
                p.max_lra_lu = 20.0;
                p.max_dc_offset = 0.002;
                p.min_phase_correlation = -0.3;
                p.max_leading_silence_ms = 1000;
                p.max_trailing_silence_ms = 3000;
                p.require_isrc = false;
                p.require_upc = false;
                p.require_artwork = false;
                p.min_artwork_px = 0;
                p
            }
            DeliveryPlatform::BroadcastEbuR128 => {
                let mut p = Self::base(
                    platform,
                    LoudnessStandard::EbuR128Rev2023,
                    -23.0,
                    1.0,
                    1.0,
                    -1.0,
                    48000,
                    24,
                );
                p.max_momentary_lufs = Some(-15.0);
                p.min_lra_lu = 3.0;
                p.max_lra_lu = 15.0;
                p.max_dc_offset = 0.0005;
                p.min_phase_correlation = 0.0;
                p.max_leading_silence_ms = 250;
                p.max_trailing_silence_ms = 1000;
                p.require_isrc = false;
                p.require_upc = false;
                p.require_artwork = false;
                p.min_artwork_px = 0;
                p
            }
            DeliveryPlatform::BroadcastAtscA85 => {
                let mut p = Self::base(
                    platform,
                    LoudnessStandard::AtscA85,
                    -24.0,
                    2.0,
                    2.0,
                    -2.0,
                    48000,
                    24,
                );
                p.max_short_term_lufs = Some(-18.0);
                p.max_momentary_lufs = Some(-14.0);
                p.min_lra_lu = 3.0;
                p.dialog_gated = true;
                p.dialog_anchor_lufs = Some(-24.0);
                p.required_channels = None;
                p.max_dc_offset = 0.0005;
                p.min_phase_correlation = 0.0;
                p.max_leading_silence_ms = 250;
                p.max_trailing_silence_ms = 1000;
                p.require_isrc = false;
                p.require_upc = false;
                p.require_artwork = false;
                p.min_artwork_px = 0;
                p
            }
            DeliveryPlatform::BroadcastArbTrB32 => {
                let mut p = Self::base(
                    platform,
                    LoudnessStandard::AribTrB32,
                    -24.0,
                    1.0,
                    1.0,
                    -1.0,
                    48000,
                    24,
                );
                p.max_short_term_lufs = Some(-18.0);
                p.max_momentary_lufs = Some(-14.0);
                p.min_lra_lu = 3.0;
                p.max_lra_lu = 14.0;
                p.max_dc_offset = 0.0005;
                p.min_phase_correlation = 0.0;
                p.max_leading_silence_ms = 250;
                p.max_trailing_silence_ms = 1000;
                p.require_isrc = false;
                p.require_upc = false;
                p.require_artwork = false;
                p.min_artwork_px = 0;
                p
            }
            DeliveryPlatform::PodcastMono => {
                let mut p = Self::base(
                    platform,
                    LoudnessStandard::AesTd1008,
                    -19.0,
                    1.5,
                    1.0,
                    -1.0,
                    44100,
                    16,
                );
                p.max_lra_lu = 10.0;
                p.dialog_gated = true;
                p.dialog_anchor_lufs = Some(-19.0);
                p.required_channels = Some(1);
                p.min_phase_correlation = 0.5;
                p.max_trailing_silence_ms = 1500;
                p.require_isrc = false;
                p.require_upc = false;
                p.require_lossless = false;
                p
            }
            DeliveryPlatform::PodcastStereo => {
                let mut p = Self::base(
                    platform,
                    LoudnessStandard::AesTd1008,
                    -16.0,
                    1.5,
                    1.0,
                    -1.0,
                    44100,
                    16,
                );
                p.max_lra_lu = 12.0;
                p.dialog_gated = true;
                p.dialog_anchor_lufs = Some(-16.0);
                p.min_phase_correlation = 0.0;
                p.max_trailing_silence_ms = 1500;
                p.require_isrc = false;
                p.require_upc = false;
                p.require_lossless = false;
                p
            }
            DeliveryPlatform::CinemaTrailer | DeliveryPlatform::Custom => {
                let mut p = Self::base(
                    platform,
                    LoudnessStandard::CustomStandard,
                    -20.0,
                    2.0,
                    2.0,
                    -1.0,
                    48000,
                    24,
                );
                p.true_peak_policy = TruePeakPolicy::DynamicHeadroom;
                p.max_short_term_lufs = Some(-12.0);
                p.max_momentary_lufs = Some(-8.0);
                p.min_lra_lu = 4.0;
                p.max_lra_lu = 22.0;
                p.required_channels = None;
                p.require_isrc = false;
                p.require_upc = false;
                p.require_artwork = false;
                p.min_artwork_px = 0;
                p
            }
        }
    }

    pub fn effective_min_lufs(&self) -> f64 {
        self.target_lufs - self.tolerance_minus_lu
    }

    pub fn effective_max_lufs(&self) -> f64 {
        self.target_lufs + self.tolerance_plus_lu
    }

    pub fn validate(&self) -> Result<(), ComplianceError> {
        ensure_finite("target_lufs", self.target_lufs)?;
        ensure_finite("tolerance_minus_lu", self.tolerance_minus_lu)?;
        ensure_finite("tolerance_plus_lu", self.tolerance_plus_lu)?;
        ensure_finite("true_peak_ceiling_dbtp", self.true_peak_ceiling_dbtp)?;
        ensure_finite("min_lra_lu", self.min_lra_lu)?;
        ensure_finite("max_lra_lu", self.max_lra_lu)?;
        ensure_finite("max_dc_offset", self.max_dc_offset)?;
        ensure_finite("min_phase_correlation", self.min_phase_correlation)?;
        ensure_range("target_lufs", self.target_lufs, -60.0, 0.0)?;
        ensure_range("tolerance_minus_lu", self.tolerance_minus_lu, 0.0, 12.0)?;
        ensure_range("tolerance_plus_lu", self.tolerance_plus_lu, 0.0, 12.0)?;
        ensure_range(
            "true_peak_ceiling_dbtp",
            self.true_peak_ceiling_dbtp,
            -12.0,
            0.0,
        )?;
        ensure_range("min_lra_lu", self.min_lra_lu, 0.0, 40.0)?;
        ensure_range("max_lra_lu", self.max_lra_lu, self.min_lra_lu, 40.0)?;
        ensure_range("max_dc_offset", self.max_dc_offset, 0.0, 0.5)?;
        ensure_range(
            "min_phase_correlation",
            self.min_phase_correlation,
            -1.0,
            1.0,
        )?;
        if !is_supported_sample_rate(self.min_sample_rate_hz) {
            return Err(ComplianceError::InvalidSampleRate {
                sample_rate_hz: self.min_sample_rate_hz,
            });
        }
        if !is_supported_bit_depth(self.min_bit_depth) {
            return Err(ComplianceError::InvalidBitDepth {
                bit_depth: self.min_bit_depth,
            });
        }
        if let Some(ch) = self.required_channels
            && !is_supported_channel_count(ch)
        {
            return Err(ComplianceError::InvalidChannelCount { channels: ch });
        }
        if let Some(st) = self.max_short_term_lufs {
            ensure_finite("max_short_term_lufs", st)?;
            ensure_range("max_short_term_lufs", st, -60.0, 0.0)?;
        }
        if let Some(m) = self.max_momentary_lufs {
            ensure_finite("max_momentary_lufs", m)?;
            ensure_range("max_momentary_lufs", m, -60.0, 0.0)?;
        }
        if let Some(da) = self.dialog_anchor_lufs {
            ensure_finite("dialog_anchor_lufs", da)?;
            ensure_range("dialog_anchor_lufs", da, -60.0, 0.0)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessMeasurementSnapshot {
    pub integrated_lufs: f64,
    pub short_term_max_lufs: f64,
    pub momentary_max_lufs: f64,
    pub loudness_range_lu: f64,
    pub true_peak_dbtp: f64,
    pub sample_peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub dialog_gated_lufs: Option<f64>,
    pub phase_correlation_min: f64,
    pub phase_correlation_avg: f64,
    pub dc_offset_linear: f64,
    pub leading_silence_ms: u64,
    pub trailing_silence_ms: u64,
    pub clipped_samples: u64,
    pub inter_sample_peaks: u64,
    pub duration_ms: u64,
    pub sample_rate_hz: u32,
    pub bit_depth: u8,
    pub channels: u16,
    pub measured_at_ms: u64,
}

impl LoudnessMeasurementSnapshot {
    pub fn compute_crest_factor_db(&self) -> f64 {
        self.sample_peak_dbfs - self.rms_dbfs
    }

    pub fn compute_plr_db(&self) -> f64 {
        self.true_peak_dbtp - self.integrated_lufs
    }

    pub fn compute_psr_db(&self) -> f64 {
        self.true_peak_dbtp - self.short_term_max_lufs
    }

    pub fn validate(&self) -> Result<(), ComplianceError> {
        ensure_finite("integrated_lufs", self.integrated_lufs)?;
        ensure_finite("short_term_max_lufs", self.short_term_max_lufs)?;
        ensure_finite("momentary_max_lufs", self.momentary_max_lufs)?;
        ensure_finite("loudness_range_lu", self.loudness_range_lu)?;
        ensure_finite("true_peak_dbtp", self.true_peak_dbtp)?;
        ensure_finite("sample_peak_dbfs", self.sample_peak_dbfs)?;
        ensure_finite("rms_dbfs", self.rms_dbfs)?;
        ensure_finite("phase_correlation_min", self.phase_correlation_min)?;
        ensure_finite("phase_correlation_avg", self.phase_correlation_avg)?;
        ensure_finite("dc_offset_linear", self.dc_offset_linear)?;

        ensure_range("loudness_range_lu", self.loudness_range_lu, 0.0, 60.0)?;
        ensure_range(
            "phase_correlation_min",
            self.phase_correlation_min,
            -1.0,
            1.0,
        )?;
        ensure_range(
            "phase_correlation_avg",
            self.phase_correlation_avg,
            -1.0,
            1.0,
        )?;
        ensure_range("dc_offset_linear", self.dc_offset_linear.abs(), 0.0, 1.0)?;

        if let Some(d) = self.dialog_gated_lufs {
            ensure_finite("dialog_gated_lufs", d)?;
        }
        if !is_supported_sample_rate(self.sample_rate_hz) {
            return Err(ComplianceError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !is_supported_bit_depth(self.bit_depth) {
            return Err(ComplianceError::InvalidBitDepth {
                bit_depth: self.bit_depth,
            });
        }
        if !is_supported_channel_count(self.channels) {
            return Err(ComplianceError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if self.duration_ms == 0 {
            return Err(ComplianceError::InvalidNumericRange {
                field: "duration_ms".to_string(),
                value: "0".to_string(),
                min: "1".to_string(),
                max: u64::MAX.to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeliverableArtifact {
    pub id: String,
    pub title: String,
    pub format: DeliverableFormat,
    pub platform: DeliveryPlatform,
    pub file_name: String,
    pub file_size_bytes: u64,
    pub sha256_hex: String,
    pub isrc: Option<String>,
    pub upc: Option<String>,
    pub has_bwf_chunk: bool,
    pub has_tags: bool,
    pub has_cue_sheet: bool,
    pub has_artwork: bool,
    pub artwork_width_px: u32,
    pub artwork_height_px: u32,
    pub loudness: LoudnessMeasurementSnapshot,
    pub created_at_ms: u64,
}

impl DeliverableArtifact {
    pub fn validate(&self) -> Result<(), ComplianceError> {
        ensure_non_empty("deliverable.id", &self.id)?;
        ensure_non_empty("deliverable.title", &self.title)?;
        ensure_non_empty("deliverable.file_name", &self.file_name)?;
        if !self.sha256_hex.is_empty() && !validate_sha256_hex(&self.sha256_hex) {
            return Err(ComplianceError::InvalidChecksum {
                checksum: self.sha256_hex.clone(),
            });
        }
        if let Some(ref isrc) = self.isrc
            && !validate_isrc(isrc)
        {
            return Err(ComplianceError::InvalidIsrc { isrc: isrc.clone() });
        }
        if let Some(ref upc) = self.upc
            && !validate_upc_ean(upc)
        {
            return Err(ComplianceError::InvalidUpc { upc: upc.clone() });
        }
        self.loudness.validate()?;
        Ok(())
    }

    pub fn is_checksum_valid(&self) -> bool {
        validate_sha256_hex(&self.sha256_hex)
    }

    pub fn matches_duration(&self, expected_ms: u64, tolerance_ms: u64) -> bool {
        self.loudness.duration_ms.abs_diff(expected_ms) <= tolerance_ms
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceFinding {
    pub code: String,
    pub category: CheckCategory,
    pub severity: Severity,
    pub platform: DeliveryPlatform,
    pub deliverable_id: String,
    pub message: String,
    pub measured_value: String,
    pub threshold_value: String,
    pub delta_value: String,
    pub auto_fix_hint: String,
    pub waived_by_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComplianceWaiver {
    pub id: String,
    pub scope: WaiverScope,
    pub platform: Option<DeliveryPlatform>,
    pub check_code: Option<String>,
    pub reason: String,
    pub approved_by: String,
    pub role: SignOffRole,
    pub created_at_ms: u64,
    pub expires_at_ms: u64,
    pub status: WaiverStatus,
}

impl ComplianceWaiver {
    pub fn validate(&self) -> Result<(), ComplianceError> {
        ensure_non_empty("waiver.id", &self.id)?;
        ensure_non_empty("waiver.reason", &self.reason)?;
        ensure_non_empty("waiver.approved_by", &self.approved_by)?;
        if self.expires_at_ms <= self.created_at_ms {
            return Err(ComplianceError::InvalidTimestamp {
                field: "waiver.expires_at_ms".to_string(),
                timestamp_ms: self.expires_at_ms,
            });
        }
        if matches!(self.scope, WaiverScope::SinglePlatform) && self.platform.is_none() {
            return Err(ComplianceError::PolicyConflict {
                message: "单平台豁免必须指定目标平台".to_string(),
            });
        }
        if matches!(self.scope, WaiverScope::SingleCheck) && self.check_code.is_none() {
            return Err(ComplianceError::PolicyConflict {
                message: "单项豁免必须指定检查项编码".to_string(),
            });
        }
        Ok(())
    }

    pub fn is_active_at(&self, now_ms: u64) -> bool {
        self.status == WaiverStatus::Active && now_ms < self.expires_at_ms
    }

    pub fn matches_finding(&self, finding: &ComplianceFinding) -> bool {
        match self.scope {
            WaiverScope::EntireRelease => true,
            WaiverScope::SinglePlatform => self.platform == Some(finding.platform),
            WaiverScope::SingleCheck => {
                let code_ok = self.check_code.as_deref() == Some(finding.code.as_str());
                let platform_ok =
                    self.platform.is_none() || self.platform == Some(finding.platform);
                code_ok && platform_ok
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecklistItem {
    pub id: String,
    pub title: String,
    pub category: CheckCategory,
    pub platform: Option<DeliveryPlatform>,
    pub required: bool,
    pub status: ChecklistStatus,
    pub owner: Option<String>,
    pub note: String,
    pub depends_on: BTreeSet<String>,
    pub evidence_deliverable_id: Option<String>,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignOffRecord {
    pub role: SignOffRole,
    pub signer_name: String,
    pub statement: String,
    pub signed_at_ms: u64,
    pub revision: u64,
    pub artifact_digest_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlatformEvaluationSummary {
    pub platform: DeliveryPlatform,
    pub passed_checks: usize,
    pub failed_checks: usize,
    pub waived_checks: usize,
    pub blocker_count: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub loudness_delta_lu: f64,
    pub true_peak_margin_db: f64,
    pub lra_in_range: bool,
    pub is_compliant: bool,
    pub findings: Vec<ComplianceFinding>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GateEvaluationReport {
    pub session_id: String,
    pub revision: u64,
    pub stage: ReleaseStage,
    pub evaluated_at_ms: u64,
    pub decision: GateDecision,
    pub platform_summaries: BTreeMap<DeliveryPlatform, PlatformEvaluationSummary>,
    pub checklist_total: usize,
    pub checklist_passed: usize,
    pub checklist_failed: usize,
    pub checklist_pending: usize,
    pub checklist_waived: usize,
    pub checklist_blocked: usize,
    pub missing_sign_offs: Vec<SignOffRole>,
    pub total_blockers: usize,
    pub total_errors: usize,
    pub total_warnings: usize,
    pub active_waivers_applied: usize,
    pub summary_message: String,
    pub recommendation_hints: Vec<String>,
    pub canonical_digest: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RemediationAction {
    pub priority: u8,
    pub platform: DeliveryPlatform,
    pub deliverable_id: String,
    pub category: CheckCategory,
    pub gain_adjustment_db: Option<f64>,
    pub description: String,
    pub target_value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub action: String,
    pub actor: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportDiff {
    pub previous_decision: GateDecision,
    pub current_decision: GateDecision,
    pub blocker_delta: isize,
    pub error_delta: isize,
    pub warning_delta: isize,
    pub checklist_passed_delta: isize,
    pub decision_improved: bool,
}

fn mk_finding(
    platform: DeliveryPlatform,
    suffix: &str,
    category: CheckCategory,
    severity: Severity,
    deliverable_id: &str,
    message: String,
    measured: String,
    threshold: String,
    delta: String,
    hint: &str,
) -> ComplianceFinding {
    ComplianceFinding {
        code: format!("{}_{}", platform.as_code().to_uppercase(), suffix),
        category,
        severity,
        platform,
        deliverable_id: deliverable_id.to_string(),
        message,
        measured_value: measured,
        threshold_value: threshold,
        delta_value: delta,
        auto_fix_hint: hint.to_string(),
        waived_by_id: None,
    }
}

#[derive(Debug, Clone)]
pub struct SessionLoudnessGateSpec {
    session_id: String,
    revision: u64,
    stage: ReleaseStage,
    profiles: BTreeMap<DeliveryPlatform, PlatformLoudnessProfile>,
    deliverables: BTreeMap<String, DeliverableArtifact>,
    checklist: BTreeMap<String, ChecklistItem>,
    waivers: BTreeMap<String, ComplianceWaiver>,
    sign_offs: BTreeMap<SignOffRole, SignOffRecord>,
    required_sign_off_roles: BTreeSet<SignOffRole>,
    duration_tolerance_ms: u64,
    max_deliverables: usize,
    max_checklist_items: usize,
    audit_trail: Vec<AuditEvent>,
}

impl SessionLoudnessGateSpec {
    pub fn new(session_id: String, stage: ReleaseStage) -> Result<Self, ComplianceError> {
        ensure_non_empty("session_id", &session_id)?;
        let mut required_roles = BTreeSet::new();
        required_roles.insert(SignOffRole::MasteringEngineer);
        required_roles.insert(SignOffRole::QualityAssurance);
        if matches!(
            stage,
            ReleaseStage::DistributionPackage | ReleaseStage::ArchivalFreeze
        ) {
            required_roles.insert(SignOffRole::ComplianceOfficer);
            required_roles.insert(SignOffRole::ReleaseProducer);
        }
        Ok(Self {
            session_id,
            revision: 1,
            stage,
            profiles: BTreeMap::new(),
            deliverables: BTreeMap::new(),
            checklist: BTreeMap::new(),
            waivers: BTreeMap::new(),
            sign_offs: BTreeMap::new(),
            required_sign_off_roles: required_roles,
            duration_tolerance_ms: 100,
            max_deliverables: 256,
            max_checklist_items: 512,
            audit_trail: Vec::new(),
        })
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn stage(&self) -> ReleaseStage {
        self.stage
    }

    pub fn advance_revision(&mut self, actor: &str, timestamp_ms: u64) {
        self.revision = self.revision.saturating_add(1);
        self.push_audit(
            timestamp_ms,
            "修订号递增",
            actor,
            format!("新修订号 {}", self.revision),
        );
    }

    pub fn set_duration_tolerance_ms(&mut self, tolerance_ms: u64) -> Result<(), ComplianceError> {
        if tolerance_ms > 5000 {
            return Err(ComplianceError::InvalidNumericRange {
                field: "duration_tolerance_ms".to_string(),
                value: tolerance_ms.to_string(),
                min: "0".to_string(),
                max: "5000".to_string(),
            });
        }
        self.duration_tolerance_ms = tolerance_ms;
        Ok(())
    }

    pub fn add_required_sign_off_role(&mut self, role: SignOffRole) {
        self.required_sign_off_roles.insert(role);
    }

    pub fn upsert_profile(
        &mut self,
        profile: PlatformLoudnessProfile,
    ) -> Result<(), ComplianceError> {
        profile.validate()?;
        self.profiles.insert(profile.platform, profile);
        Ok(())
    }

    pub fn add_default_profiles(
        &mut self,
        platforms: &[DeliveryPlatform],
    ) -> Result<(), ComplianceError> {
        for platform in platforms {
            let profile = PlatformLoudnessProfile::default_for(*platform);
            self.upsert_profile(profile)?;
        }
        Ok(())
    }

    pub fn profile(&self, platform: DeliveryPlatform) -> Option<&PlatformLoudnessProfile> {
        self.profiles.get(&platform)
    }

    pub fn register_deliverable(
        &mut self,
        artifact: DeliverableArtifact,
        actor: &str,
    ) -> Result<(), ComplianceError> {
        if self.deliverables.len() >= self.max_deliverables {
            return Err(ComplianceError::TooManyItems {
                collection: "deliverables".to_string(),
                limit: self.max_deliverables,
            });
        }
        if self.deliverables.contains_key(&artifact.id) {
            return Err(ComplianceError::DuplicateDeliverable {
                deliverable_id: artifact.id,
            });
        }
        artifact.validate()?;
        let id = artifact.id.clone();
        let ts = artifact.created_at_ms;
        let platform_name = artifact.platform.display_name().to_string();
        self.deliverables.insert(id.clone(), artifact);
        self.push_audit(
            ts,
            "登记交付物",
            actor,
            format!("{} ({})", id, platform_name),
        );
        Ok(())
    }

    pub fn add_checklist_item(&mut self, item: ChecklistItem) -> Result<(), ComplianceError> {
        ensure_non_empty("checklist_item.id", &item.id)?;
        ensure_non_empty("checklist_item.title", &item.title)?;
        if self.checklist.len() >= self.max_checklist_items {
            return Err(ComplianceError::TooManyItems {
                collection: "checklist".to_string(),
                limit: self.max_checklist_items,
            });
        }
        if self.checklist.contains_key(&item.id) {
            return Err(ComplianceError::DuplicateChecklistItem { item_id: item.id });
        }
        let id = item.id.clone();
        self.checklist.insert(id.clone(), item);
        if let Some(cycle_id) = detect_checklist_cycles(&self.checklist) {
            self.checklist.remove(&id);
            return Err(ComplianceError::CyclicDependency { item_id: cycle_id });
        }
        Ok(())
    }

    pub fn update_checklist_status(
        &mut self,
        item_id: &str,
        next_status: ChecklistStatus,
        note: String,
        actor: &str,
        timestamp_ms: u64,
    ) -> Result<(), ComplianceError> {
        let required_deps = match self.checklist.get(item_id) {
            Some(item) => {
                if !item.status.can_transition_to(next_status) {
                    return Err(ComplianceError::InvalidTransition {
                        from: item.status,
                        to: next_status,
                    });
                }
                item.depends_on.clone()
            }
            None => {
                return Err(ComplianceError::ChecklistItemNotFound {
                    item_id: item_id.to_string(),
                });
            }
        };
        if matches!(next_status, ChecklistStatus::Passed) {
            for dep_id in &required_deps {
                let satisfied = self
                    .checklist
                    .get(dep_id)
                    .map(|d| d.status.is_terminal_satisfied())
                    .unwrap_or(false);
                if !satisfied {
                    return Err(ComplianceError::DependencyNotMet {
                        item_id: item_id.to_string(),
                        required_item_id: dep_id.clone(),
                    });
                }
            }
        }
        if let Some(item) = self.checklist.get_mut(item_id) {
            item.status = next_status;
            item.note = note;
            item.updated_at_ms = timestamp_ms;
        }
        self.push_audit(
            timestamp_ms,
            "更新检查单",
            actor,
            format!("{} -> {}", item_id, next_status),
        );
        Ok(())
    }

    pub fn add_waiver(
        &mut self,
        waiver: ComplianceWaiver,
        actor: &str,
    ) -> Result<(), ComplianceError> {
        waiver.validate()?;
        if self.waivers.contains_key(&waiver.id) {
            return Err(ComplianceError::WaiverAlreadyExists {
                waiver_id: waiver.id,
            });
        }
        let id = waiver.id.clone();
        let ts = waiver.created_at_ms;
        self.waivers.insert(id.clone(), waiver);
        self.push_audit(ts, "新增豁免", actor, id);
        Ok(())
    }

    pub fn revoke_waiver(
        &mut self,
        waiver_id: &str,
        actor: &str,
        timestamp_ms: u64,
    ) -> Result<(), ComplianceError> {
        let waiver =
            self.waivers
                .get_mut(waiver_id)
                .ok_or_else(|| ComplianceError::WaiverNotFound {
                    waiver_id: waiver_id.to_string(),
                })?;
        waiver.status = WaiverStatus::Revoked;
        self.push_audit(timestamp_ms, "撤销豁免", actor, waiver_id.to_string());
        Ok(())
    }

    pub fn record_sign_off(&mut self, record: SignOffRecord) -> Result<(), ComplianceError> {
        ensure_non_empty("sign_off.signer_name", &record.signer_name)?;
        if record.revision != self.revision {
            return Err(ComplianceError::InvalidSessionRevision {
                revision: record.revision,
            });
        }
        if !validate_sha256_hex(&record.artifact_digest_hex) {
            return Err(ComplianceError::InvalidChecksum {
                checksum: record.artifact_digest_hex,
            });
        }
        let ts = record.signed_at_ms;
        let role_name = record.role.display_name().to_string();
        let signer = record.signer_name.clone();
        self.sign_offs.insert(record.role, record);
        self.push_audit(ts, "角色签核", &signer, role_name);
        Ok(())
    }

    pub fn evaluate(&self, evaluated_at_ms: u64) -> GateEvaluationReport {
        let mut summaries = BTreeMap::new();
        let mut total_blockers = 0usize;
        let mut total_errors = 0usize;
        let mut total_warnings = 0usize;
        let mut active_waivers_applied = 0usize;
        let mut hints = Vec::new();
        let baseline_duration_ms = self
            .deliverables
            .values()
            .next()
            .map(|d| d.loudness.duration_ms);

        for (platform, profile) in &self.profiles {
            let mut findings = Vec::new();
            let mut passed = 0usize;
            let mut failed = 0usize;
            let mut waived = 0usize;
            let mut best_delta = 0.0f64;
            let mut best_tp_margin = 0.0f64;
            let mut lra_ok = true;
            let mut matched_any = false;

            for artifact in self
                .deliverables
                .values()
                .filter(|d| d.platform == *platform)
            {
                matched_any = true;
                let m = &artifact.loudness;
                let delta = m.integrated_lufs - profile.target_lufs;
                best_delta = delta;
                best_tp_margin = profile.true_peak_ceiling_dbtp - m.true_peak_dbtp;

                if m.integrated_lufs < profile.effective_min_lufs()
                    || m.integrated_lufs > profile.effective_max_lufs()
                {
                    failed += 1;
                    let (gain, clamped) = calculate_gain_normalization_db(
                        m.integrated_lufs,
                        profile.target_lufs,
                        m.true_peak_dbtp,
                        profile.true_peak_ceiling_dbtp,
                    );
                    let fix = if clamped {
                        format!("建议增益调整 {:+.2} dB 并开启真峰值限制器", gain)
                    } else {
                        format!("建议增益调整 {:+.2} dB 以对齐目标响度", gain)
                    };
                    findings.push(mk_finding(
                        *platform,
                        "LUFS_OUT_OF_RANGE",
                        CheckCategory::IntegratedLoudness,
                        Severity::Error,
                        &artifact.id,
                        format!("综合响度超出 {} 允许区间", profile.platform.display_name()),
                        format!("{:.2} LUFS", m.integrated_lufs),
                        format!(
                            "[{:.2}, {:.2}] LUFS",
                            profile.effective_min_lufs(),
                            profile.effective_max_lufs()
                        ),
                        format!("{:+.2} LU", delta),
                        &fix,
                    ));
                } else {
                    passed += 1;
                }

                if m.true_peak_dbtp > profile.true_peak_ceiling_dbtp {
                    failed += 1;
                    let sev = if profile.true_peak_policy == TruePeakPolicy::StrictCeiling {
                        Severity::Blocker
                    } else {
                        Severity::Warning
                    };
                    findings.push(mk_finding(
                        *platform,
                        "TRUE_PEAK_EXCEEDED",
                        CheckCategory::TruePeak,
                        sev,
                        &artifact.id,
                        "真峰值超过平台上限，存在削波与转码失真风险".to_string(),
                        format!("{:.2} dBTP", m.true_peak_dbtp),
                        format!("<= {:.2} dBTP", profile.true_peak_ceiling_dbtp),
                        format!(
                            "{:+.2} dB",
                            m.true_peak_dbtp - profile.true_peak_ceiling_dbtp
                        ),
                        "启用 4x 过采样真峰值限制器并留出至少 0.2 dB 余量",
                    ));
                } else {
                    passed += 1;
                }

                if m.loudness_range_lu < profile.min_lra_lu
                    || m.loudness_range_lu > profile.max_lra_lu
                {
                    lra_ok = false;
                    failed += 1;
                    findings.push(ComplianceFinding {
                        code: format!("{}_LRA_OUT_OF_RANGE", platform.as_code().to_uppercase()),
                        category: CheckCategory::LoudnessRange,
                        severity: Severity::Warning,
                        platform: *platform,
                        deliverable_id: artifact.id.clone(),
                        message: "响度范围偏离平台推荐区间".to_string(),
                        measured_value: format!("{:.2} LU", m.loudness_range_lu),
                        threshold_value: format!(
                            "[{:.2}, {:.2}] LU",
                            profile.min_lra_lu, profile.max_lra_lu
                        ),
                        delta_value: format!("{:.2} LU", m.loudness_range_lu),
                        auto_fix_hint: "微调总线压缩或动态均衡以优化动态一致性".to_string(),
                        waived_by_id: None,
                    });
                } else {
                    passed += 1;
                }

                if m.clipped_samples > 0 {
                    failed += 1;
                    findings.push(ComplianceFinding {
                        code: format!("{}_CLIPPING_DETECTED", platform.as_code().to_uppercase()),
                        category: CheckCategory::TruePeak,
                        severity: Severity::Blocker,
                        platform: *platform,
                        deliverable_id: artifact.id.clone(),
                        message: format!("检测到 {} 个硬削波采样点", m.clipped_samples),
                        measured_value: m.clipped_samples.to_string(),
                        threshold_value: "0".to_string(),
                        delta_value: format!("+{}", m.clipped_samples),
                        auto_fix_hint: "回退母带增益并重新导出母带文件".to_string(),
                        waived_by_id: None,
                    });
                } else {
                    passed += 1;
                }

                if m.dc_offset_linear.abs() > profile.max_dc_offset {
                    failed += 1;
                    findings.push(ComplianceFinding {
                        code: format!("{}_DC_OFFSET", platform.as_code().to_uppercase()),
                        category: CheckCategory::DcOffset,
                        severity: Severity::Warning,
                        platform: *platform,
                        deliverable_id: artifact.id.clone(),
                        message: "直流偏移超过安全阈值".to_string(),
                        measured_value: format!("{:.5}", m.dc_offset_linear),
                        threshold_value: format!("<= {:.5}", profile.max_dc_offset),
                        delta_value: format!(
                            "{:+.5}",
                            m.dc_offset_linear.abs() - profile.max_dc_offset
                        ),
                        auto_fix_hint: "在母带链首端挂载 10Hz 高通滤波器".to_string(),
                        waived_by_id: None,
                    });
                } else {
                    passed += 1;
                }

                if m.phase_correlation_min < profile.min_phase_correlation {
                    failed += 1;
                    findings.push(ComplianceFinding {
                        code: format!("{}_PHASE_CORRELATION", platform.as_code().to_uppercase()),
                        category: CheckCategory::PhaseCorrelation,
                        severity: Severity::Warning,
                        platform: *platform,
                        deliverable_id: artifact.id.clone(),
                        message: "最小相位相关性偏低，存在单声道兼容性风险".to_string(),
                        measured_value: format!("{:.2}", m.phase_correlation_min),
                        threshold_value: format!(">= {:.2}", profile.min_phase_correlation),
                        delta_value: format!(
                            "{:+.2}",
                            m.phase_correlation_min - profile.min_phase_correlation
                        ),
                        auto_fix_hint: "检查立体声扩展器及低频段声像收敛".to_string(),
                        waived_by_id: None,
                    });
                } else {
                    passed += 1;
                }

                if m.sample_rate_hz < profile.min_sample_rate_hz
                    || m.bit_depth < profile.min_bit_depth
                {
                    failed += 1;
                    findings.push(ComplianceFinding {
                        code: format!("{}_FORMAT_BELOW_MIN", platform.as_code().to_uppercase()),
                        category: CheckCategory::SampleRateBitDepth,
                        severity: Severity::Error,
                        platform: *platform,
                        deliverable_id: artifact.id.clone(),
                        message: "交付物采样率或位深低于平台最低规格".to_string(),
                        measured_value: format!("{} Hz / {} bit", m.sample_rate_hz, m.bit_depth),
                        threshold_value: format!(
                            ">= {} Hz / {} bit",
                            profile.min_sample_rate_hz, profile.min_bit_depth
                        ),
                        delta_value: "规格不足".to_string(),
                        auto_fix_hint: "从工程母带重新导出满足采样率与位深要求的版本".to_string(),
                        waived_by_id: None,
                    });
                } else {
                    passed += 1;
                }

                if profile.require_lossless && !artifact.format.is_lossless() {
                    failed += 1;
                    findings.push(ComplianceFinding {
                        code: format!("{}_LOSSLESS_REQUIRED", platform.as_code().to_uppercase()),
                        category: CheckCategory::SampleRateBitDepth,
                        severity: Severity::Blocker,
                        platform: *platform,
                        deliverable_id: artifact.id.clone(),
                        message: "目标平台要求无损母带格式".to_string(),
                        measured_value: artifact.format.display_name().to_string(),
                        threshold_value: "无损格式".to_string(),
                        delta_value: "有损".to_string(),
                        auto_fix_hint: "切换为 WAV、FLAC 或 AIFF 无损交付格式".to_string(),
                        waived_by_id: None,
                    });
                }

                if self.stage.requires_checksums() && !artifact.is_checksum_valid() {
                    failed += 1;
                    findings.push(ComplianceFinding {
                        code: format!("{}_MISSING_CHECKSUM", platform.as_code().to_uppercase()),
                        category: CheckCategory::ChecksumIntegrity,
                        severity: Severity::Error,
                        platform: *platform,
                        deliverable_id: artifact.id.clone(),
                        message: "当前阶段必须附带有效的 SHA-256 文件校验和".to_string(),
                        measured_value: "缺失或无效".to_string(),
                        threshold_value: "64 位十六进制 SHA-256".to_string(),
                        delta_value: "缺失".to_string(),
                        auto_fix_hint: "重新计算并写入交付文件 SHA-256 摘要".to_string(),
                        waived_by_id: None,
                    });
                }

                if self.stage.requires_strict_metadata() {
                    if profile.require_isrc && artifact.isrc.is_none() {
                        failed += 1;
                        findings.push(ComplianceFinding {
                            code: format!("{}_MISSING_ISRC", platform.as_code().to_uppercase()),
                            category: CheckCategory::IsrcUpcFormat,
                            severity: Severity::Error,
                            platform: *platform,
                            deliverable_id: artifact.id.clone(),
                            message: "发行交付阶段缺少必需的 ISRC 编码".to_string(),
                            measured_value: "未提供".to_string(),
                            threshold_value: "有效 ISRC".to_string(),
                            delta_value: "缺失".to_string(),
                            auto_fix_hint: "向发行方补齐并填写 12 位 ISRC 编码".to_string(),
                            waived_by_id: None,
                        });
                    }
                    if profile.require_upc && artifact.upc.is_none() {
                        failed += 1;
                        findings.push(ComplianceFinding {
                            code: format!("{}_MISSING_UPC", platform.as_code().to_uppercase()),
                            category: CheckCategory::IsrcUpcFormat,
                            severity: Severity::Error,
                            platform: *platform,
                            deliverable_id: artifact.id.clone(),
                            message: "发行交付阶段缺少必需的 UPC 或 EAN 编码".to_string(),
                            measured_value: "未提供".to_string(),
                            threshold_value: "有效 UPC/EAN".to_string(),
                            delta_value: "缺失".to_string(),
                            auto_fix_hint: "补齐专辑发行 UPC 或 EAN 校验码".to_string(),
                            waived_by_id: None,
                        });
                    }
                    if profile.require_artwork
                        && (!artifact.has_artwork
                            || artifact.artwork_width_px < profile.min_artwork_px
                            || artifact.artwork_height_px < profile.min_artwork_px)
                    {
                        failed += 1;
                        findings.push(ComplianceFinding {
                            code: format!(
                                "{}_ARTWORK_NONCOMPLIANT",
                                platform.as_code().to_uppercase()
                            ),
                            category: CheckCategory::ArtworkCompliance,
                            severity: Severity::Warning,
                            platform: *platform,
                            deliverable_id: artifact.id.clone(),
                            message: "封面图缺失或分辨率未达标".to_string(),
                            measured_value: format!(
                                "{}x{}",
                                artifact.artwork_width_px, artifact.artwork_height_px
                            ),
                            threshold_value: format!(
                                ">={}x{}",
                                profile.min_artwork_px, profile.min_artwork_px
                            ),
                            delta_value: "分辨率不足".to_string(),
                            auto_fix_hint: "提供高分辨率正方形发行封面图".to_string(),
                            waived_by_id: None,
                        });
                    }
                }

                if let Some(base_ms) = baseline_duration_ms
                    && !artifact.matches_duration(base_ms, self.duration_tolerance_ms)
                {
                    failed += 1;
                    findings.push(ComplianceFinding {
                        code: format!("{}_DURATION_MISMATCH", platform.as_code().to_uppercase()),
                        category: CheckCategory::StemSyncAlignment,
                        severity: Severity::Warning,
                        platform: *platform,
                        deliverable_id: artifact.id.clone(),
                        message: "多平台交付物总时长超出同步容差".to_string(),
                        measured_value: format!("{} ms", m.duration_ms),
                        threshold_value: format!(
                            "{} ms (±{} ms)",
                            base_ms, self.duration_tolerance_ms
                        ),
                        delta_value: format!("{} ms", m.duration_ms.abs_diff(base_ms)),
                        auto_fix_hint: "核对首尾淡入淡出及静音裁剪边界".to_string(),
                        waived_by_id: None,
                    });
                }
            }

            if !matched_any {
                failed += 1;
                findings.push(ComplianceFinding {
                    code: format!("{}_NO_DELIVERABLE", platform.as_code().to_uppercase()),
                    category: CheckCategory::MetadataCompleteness,
                    severity: Severity::Error,
                    platform: *platform,
                    deliverable_id: "缺失".to_string(),
                    message: format!("未登记 {} 对应的交付产物", profile.platform.display_name()),
                    measured_value: "0 份".to_string(),
                    threshold_value: ">= 1 份".to_string(),
                    delta_value: "-1".to_string(),
                    auto_fix_hint: "为该平台导出并登记至少一份母带交付物".to_string(),
                    waived_by_id: None,
                });
            }

            let mut p_blockers = 0usize;
            let mut p_errors = 0usize;
            let mut p_warnings = 0usize;
            let mut p_infos = 0usize;

            for finding in &mut findings {
                if finding.severity != Severity::Blocker
                    && let Some(w) = self
                        .waivers
                        .values()
                        .find(|w| w.is_active_at(evaluated_at_ms) && w.matches_finding(finding))
                {
                    finding.waived_by_id = Some(w.id.clone());
                    waived += 1;
                    active_waivers_applied += 1;
                    continue;
                }
                match finding.severity {
                    Severity::Blocker => p_blockers += 1,
                    Severity::Error => p_errors += 1,
                    Severity::Warning => p_warnings += 1,
                    Severity::Info => p_infos += 1,
                }
            }

            total_blockers += p_blockers;
            total_errors += p_errors;
            total_warnings += p_warnings;

            summaries.insert(
                *platform,
                PlatformEvaluationSummary {
                    platform: *platform,
                    passed_checks: passed,
                    failed_checks: failed,
                    waived_checks: waived,
                    blocker_count: p_blockers,
                    error_count: p_errors,
                    warning_count: p_warnings,
                    info_count: p_infos,
                    loudness_delta_lu: best_delta,
                    true_peak_margin_db: best_tp_margin,
                    lra_in_range: lra_ok,
                    is_compliant: p_blockers == 0 && p_errors == 0,
                    findings,
                },
            );
        }

        let mut c_passed = 0usize;
        let mut c_failed = 0usize;
        let mut c_pending = 0usize;
        let mut c_waived = 0usize;
        let mut c_blocked = 0usize;
        for item in self.checklist.values() {
            match item.status {
                ChecklistStatus::Passed => c_passed += 1,
                ChecklistStatus::Failed => c_failed += 1,
                ChecklistStatus::Pending => c_pending += 1,
                ChecklistStatus::Waived => c_waived += 1,
                ChecklistStatus::Blocked => c_blocked += 1,
                ChecklistStatus::Skipped => c_passed += 1,
            }
        }

        let missing_sign_offs: Vec<SignOffRole> = self
            .required_sign_off_roles
            .iter()
            .copied()
            .filter(|role| {
                self.sign_offs
                    .get(role)
                    .map(|rec| rec.revision != self.revision)
                    .unwrap_or(true)
            })
            .collect();

        let decision = if total_blockers > 0 || total_errors > 0 || c_failed > 0 || c_blocked > 0 {
            GateDecision::Rejected
        } else if self.profiles.is_empty() || c_pending > 0 || !missing_sign_offs.is_empty() {
            GateDecision::Incomplete
        } else if active_waivers_applied > 0 || c_waived > 0 {
            GateDecision::ApprovedWithWaivers
        } else {
            GateDecision::Approved
        };

        if total_blockers > 0 {
            hints.push("存在阻断级缺陷（真峰值超限、硬削波或无损格式缺失），不可豁免".to_string());
        }
        if !missing_sign_offs.is_empty() {
            hints.push("仍有必需角色未完成当前修订号的签核".to_string());
        }
        if c_pending > 0 {
            hints.push("检查单尚有待检查项，请完成验收后再申请发行".to_string());
        }

        let summary_message = format!(
            "会话 {} (修订 {}) 门禁判定：{} | 阻断 {} / 错误 {} / 警告 {} | 检查单 {}/{} 完成",
            self.session_id,
            self.revision,
            decision,
            total_blockers,
            total_errors,
            total_warnings,
            c_passed + c_waived,
            self.checklist.len()
        );
        let canonical_digest = compute_canonical_digest(&summary_message);

        GateEvaluationReport {
            session_id: self.session_id.clone(),
            revision: self.revision,
            stage: self.stage,
            evaluated_at_ms,
            decision,
            platform_summaries: summaries,
            checklist_total: self.checklist.len(),
            checklist_passed: c_passed,
            checklist_failed: c_failed,
            checklist_pending: c_pending,
            checklist_waived: c_waived,
            checklist_blocked: c_blocked,
            missing_sign_offs,
            total_blockers,
            total_errors,
            total_warnings,
            active_waivers_applied,
            summary_message,
            recommendation_hints: hints,
            canonical_digest,
        }
    }

    pub fn build_remediation_plan(&self, report: &GateEvaluationReport) -> Vec<RemediationAction> {
        let mut actions = Vec::new();
        for summary in report.platform_summaries.values() {
            for finding in &summary.findings {
                if finding.waived_by_id.is_some() {
                    continue;
                }
                let gain = if finding.category == CheckCategory::IntegratedLoudness {
                    if let (Some(profile), Some(art)) = (
                        self.profiles.get(&finding.platform),
                        self.deliverables.get(&finding.deliverable_id),
                    ) {
                        let (db, _) = calculate_gain_normalization_db(
                            art.loudness.integrated_lufs,
                            profile.target_lufs,
                            art.loudness.true_peak_dbtp,
                            profile.true_peak_ceiling_dbtp,
                        );
                        Some(db)
                    } else {
                        None
                    }
                } else {
                    None
                };
                actions.push(RemediationAction {
                    priority: 5u8.saturating_sub(finding.severity.weight()),
                    platform: finding.platform,
                    deliverable_id: finding.deliverable_id.clone(),
                    category: finding.category,
                    gain_adjustment_db: gain,
                    description: finding.auto_fix_hint.clone(),
                    target_value: finding.threshold_value.clone(),
                });
            }
        }
        actions.sort_by_key(|a| (a.priority, a.platform, a.deliverable_id.clone()));
        actions
    }

    pub fn audit_trail(&self) -> &[AuditEvent] {
        &self.audit_trail
    }

    fn push_audit(&mut self, timestamp_ms: u64, action: &str, actor: &str, detail: String) {
        let seq = (self.audit_trail.len() as u64).saturating_add(1);
        self.audit_trail.push(AuditEvent {
            sequence: seq,
            timestamp_ms,
            action: action.to_string(),
            actor: actor.to_string(),
            detail,
        });
    }
}

pub fn ensure_non_empty(field: &str, value: &str) -> Result<(), ComplianceError> {
    if value.trim().is_empty() {
        return Err(ComplianceError::EmptyIdentifier {
            field: field.to_string(),
        });
    }
    Ok(())
}

pub fn ensure_finite(field: &str, value: f64) -> Result<(), ComplianceError> {
    if !value.is_finite() {
        return Err(ComplianceError::NonFiniteMetric {
            field: field.to_string(),
        });
    }
    Ok(())
}

pub fn ensure_range(field: &str, value: f64, min: f64, max: f64) -> Result<(), ComplianceError> {
    if value < min || value > max {
        return Err(ComplianceError::InvalidNumericRange {
            field: field.to_string(),
            value: format!("{:.4}", value),
            min: format!("{:.4}", min),
            max: format!("{:.4}", max),
        });
    }
    Ok(())
}

pub fn is_supported_sample_rate(sample_rate_hz: u32) -> bool {
    matches!(
        sample_rate_hz,
        44100 | 48000 | 88200 | 96000 | 176400 | 192000
    )
}

pub fn is_supported_bit_depth(bit_depth: u8) -> bool {
    matches!(bit_depth, 16 | 24 | 32)
}

pub fn is_supported_channel_count(channels: u16) -> bool {
    matches!(channels, 1 | 2 | 6 | 8 | 12 | 16)
}

pub fn validate_isrc(isrc: &str) -> bool {
    let cleaned: String = isrc.chars().filter(|c| *c != '-').collect();
    if cleaned.len() != 12 {
        return false;
    }
    let bytes = cleaned.as_bytes();
    bytes[0].is_ascii_uppercase()
        && bytes[1].is_ascii_uppercase()
        && bytes[2].is_ascii_alphanumeric()
        && bytes[3].is_ascii_alphanumeric()
        && bytes[4].is_ascii_alphanumeric()
        && bytes[5].is_ascii_digit()
        && bytes[6].is_ascii_digit()
        && bytes[7..12].iter().all(|b| b.is_ascii_digit())
}

pub fn validate_upc_ean(code: &str) -> bool {
    if !code.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let digits: Vec<u32> = code.bytes().map(|b| (b - b'0') as u32).collect();
    match digits.len() {
        12 => {
            let sum: u32 = digits[..11]
                .iter()
                .enumerate()
                .map(|(i, d)| if i % 2 == 0 { d * 3 } else { *d })
                .sum();
            (10 - (sum % 10)) % 10 == digits[11]
        }
        13 => {
            let sum: u32 = digits[..12]
                .iter()
                .enumerate()
                .map(|(i, d)| if i % 2 == 0 { *d } else { d * 3 })
                .sum();
            (10 - (sum % 10)) % 10 == digits[12]
        }
        _ => false,
    }
}

pub fn validate_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn compute_canonical_digest(input: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in input.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{:016x}", hash)
}

pub fn calculate_gain_normalization_db(
    measured_lufs: f64,
    target_lufs: f64,
    true_peak_dbtp: f64,
    ceiling_dbtp: f64,
) -> (f64, bool) {
    let desired = target_lufs - measured_lufs;
    let max_safe = ceiling_dbtp - true_peak_dbtp;
    if desired > max_safe {
        (max_safe, true)
    } else {
        (desired, false)
    }
}

pub fn detect_checklist_cycles(items: &BTreeMap<String, ChecklistItem>) -> Option<String> {
    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();
    for id in items.keys() {
        if let Some(cycle) = dfs_cycle(id, items, &mut visiting, &mut visited) {
            return Some(cycle);
        }
    }
    None
}

fn dfs_cycle(
    id: &str,
    items: &BTreeMap<String, ChecklistItem>,
    visiting: &mut BTreeSet<String>,
    visited: &mut BTreeSet<String>,
) -> Option<String> {
    if visiting.contains(id) {
        return Some(id.to_string());
    }
    if visited.contains(id) {
        return None;
    }
    visiting.insert(id.to_string());
    if let Some(item) = items.get(id) {
        for dep in &item.depends_on {
            if let Some(found) = dfs_cycle(dep, items, visiting, visited) {
                return Some(found);
            }
        }
    }
    visiting.remove(id);
    visited.insert(id.to_string());
    None
}

pub fn topological_sort_checklist(
    items: &BTreeMap<String, ChecklistItem>,
) -> Result<Vec<String>, ComplianceError> {
    if let Some(cycle_id) = detect_checklist_cycles(items) {
        return Err(ComplianceError::CyclicDependency { item_id: cycle_id });
    }
    let mut order = Vec::with_capacity(items.len());
    let mut visited = BTreeSet::new();
    for id in items.keys() {
        visit_topo(id, items, &mut visited, &mut order);
    }
    Ok(order)
}

fn visit_topo(
    id: &str,
    items: &BTreeMap<String, ChecklistItem>,
    visited: &mut BTreeSet<String>,
    order: &mut Vec<String>,
) {
    if visited.contains(id) {
        return;
    }
    visited.insert(id.to_string());
    if let Some(item) = items.get(id) {
        for dep in &item.depends_on {
            if items.contains_key(dep) {
                visit_topo(dep, items, visited, order);
            }
        }
    }
    order.push(id.to_string());
}

pub fn compare_reports(
    previous: &GateEvaluationReport,
    current: &GateEvaluationReport,
) -> ReportDiff {
    let improved = (current.decision.is_releasable() && !previous.decision.is_releasable())
        || (current.total_blockers < previous.total_blockers)
        || (current.total_errors < previous.total_errors);
    ReportDiff {
        previous_decision: previous.decision,
        current_decision: current.decision,
        blocker_delta: current.total_blockers as isize - previous.total_blockers as isize,
        error_delta: current.total_errors as isize - previous.total_errors as isize,
        warning_delta: current.total_warnings as isize - previous.total_warnings as isize,
        checklist_passed_delta: current.checklist_passed as isize
            - previous.checklist_passed as isize,
        decision_improved: improved,
    }
}

#[cfg(test)]
mod tests;
