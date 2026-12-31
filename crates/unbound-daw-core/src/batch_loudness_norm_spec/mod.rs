use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const BATCH_LOUDNESS_NORM_SCHEMA_VERSION: u32 = 1;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;
pub const MIN_LOUDNESS_LUFS: f64 = -70.0;
pub const MAX_LOUDNESS_LUFS: f64 = 0.0;
pub const MIN_TRUE_PEAK_DBTP: f64 = -70.0;
pub const MAX_TRUE_PEAK_DBTP: f64 = 12.0;
pub const MIN_CEILING_DBTP: f64 = -24.0;
pub const MAX_CEILING_DBTP: f64 = 0.0;
pub const MAX_TOLERANCE_LU: f64 = 12.0;
pub const MAX_LRA_LU: f64 = 40.0;
pub const MAX_TRIM_GAIN_DB: f64 = 24.0;
pub const MAX_LIMITER_GR_DB: f64 = 12.0;
pub const MAX_INTENDED_OFFSET_LU: f64 = 18.0;
pub const BUILTIN_PLATFORM_COUNT: usize = 13;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlatformCategory {
    StreamingMusic,
    Broadcast,
    StreamingVideo,
    ShortVideo,
    PhysicalMaster,
}

impl PlatformCategory {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::StreamingMusic => "流媒体音乐",
            Self::Broadcast => "广播电视",
            Self::StreamingVideo => "流媒体视频",
            Self::ShortVideo => "短视频",
            Self::PhysicalMaster => "实体母带",
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::StreamingMusic => "streaming_music",
            Self::Broadcast => "broadcast",
            Self::StreamingVideo => "streaming_video",
            Self::ShortVideo => "short_video",
            Self::PhysicalMaster => "physical_master",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoudnessUnit {
    Lufs,
    Lkfs,
}

impl LoudnessUnit {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lufs => "LUFS",
            Self::Lkfs => "LKFS",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalizationMode {
    Bidirectional,
    AttenuateOnly,
    AlbumPreserving,
}

impl NormalizationMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Bidirectional => "双向响度归一",
            Self::AttenuateOnly => "仅衰减防削波",
            Self::AlbumPreserving => "专辑相对动态保持",
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Bidirectional => "bidirectional",
            Self::AttenuateOnly => "attenuate_only",
            Self::AlbumPreserving => "album_preserving",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TruePeakPolicy {
    StrictReject,
    ClampGain,
    RequireLimiter { max_limiter_gr_tenths_db: u16 },
}

impl TruePeakPolicy {
    pub const fn code(self) -> &'static str {
        match self {
            Self::StrictReject => "strict_reject",
            Self::ClampGain => "clamp_gain",
            Self::RequireLimiter { .. } => "require_limiter",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::StrictReject => "真峰值超限严格拒绝",
            Self::ClampGain => "按真峰值余量钳制增益",
            Self::RequireLimiter { .. } => "允许限幅器补偿",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AlbumAnchorStrategy {
    DurationWeightedPowerMean,
    PeakEnergyTrack,
    MedianIntegrated,
    ManualAnchor { lufs: f64 },
}

impl AlbumAnchorStrategy {
    pub const fn code(self) -> &'static str {
        match self {
            Self::DurationWeightedPowerMean => "duration_weighted_power_mean",
            Self::PeakEnergyTrack => "peak_energy_track",
            Self::MedianIntegrated => "median_integrated",
            Self::ManualAnchor { .. } => "manual_anchor",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::DurationWeightedPowerMean => "时长加权能量均值",
            Self::PeakEnergyTrack => "最响曲目能量锚点",
            Self::MedianIntegrated => "曲目集成响度中位数",
            Self::ManualAnchor { .. } => "手动指定专辑锚点",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComplianceStatus {
    Pass,
    PassPeakLimited,
    PassWithLimiter,
    FailTruePeak,
    FailLoudnessTarget,
    FailLoudnessRange,
    FailShortTerm,
}

impl ComplianceStatus {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Pass => "合规通过",
            Self::PassPeakLimited => "受真峰值钳制后通过",
            Self::PassWithLimiter => "需限幅器补偿后通过",
            Self::FailTruePeak => "真峰值余量违规",
            Self::FailLoudnessTarget => "集成响度超出容差",
            Self::FailLoudnessRange => "响度范围超出上限",
            Self::FailShortTerm => "短时响度超出上限",
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::PassPeakLimited => "pass_peak_limited",
            Self::PassWithLimiter => "pass_with_limiter",
            Self::FailTruePeak => "fail_true_peak",
            Self::FailLoudnessTarget => "fail_loudness_target",
            Self::FailLoudnessRange => "fail_loudness_range",
            Self::FailShortTerm => "fail_short_term",
        }
    }

    pub const fn is_pass(self) -> bool {
        matches!(
            self,
            Self::Pass | Self::PassPeakLimited | Self::PassWithLimiter
        )
    }

    pub const fn is_warning(self) -> bool {
        matches!(self, Self::PassPeakLimited | Self::PassWithLimiter)
    }

    pub const fn is_fail(self) -> bool {
        !self.is_pass()
    }

    pub const fn severity_rank(self) -> u8 {
        match self {
            Self::Pass => 0,
            Self::PassPeakLimited => 1,
            Self::PassWithLimiter => 2,
            Self::FailShortTerm => 3,
            Self::FailLoudnessRange => 4,
            Self::FailLoudnessTarget => 5,
            Self::FailTruePeak => 6,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum BatchLoudnessNormError {
    EmptyAlbumId,
    EmptyTracks,
    EmptyPlatforms,
    DuplicateTrackId {
        track_id: String,
    },
    DuplicateTrackIndex {
        track_index: usize,
    },
    EmptyTrackId {
        track_index: usize,
    },
    EmptyTrackTitle {
        track_id: String,
    },
    ZeroTrackDuration {
        track_id: String,
    },
    NonFiniteMetric {
        field: &'static str,
        detail: String,
    },
    MetricOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    EmptyPlatformCode,
    EmptyPlatformLabel {
        code: String,
    },
    DuplicatePlatformCode {
        code: String,
    },
    InvalidLimiterLimit {
        max_gr_db: f64,
    },
}

impl fmt::Display for BatchLoudnessNormError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAlbumId => write!(f, "专辑标识不能为空"),
            Self::EmptyTracks => write!(f, "专辑曲目列表不能为空"),
            Self::EmptyPlatforms => write!(f, "目标平台档案列表不能为空"),
            Self::DuplicateTrackId { track_id } => {
                write!(f, "检测到重复的曲目标识：{track_id}")
            }
            Self::DuplicateTrackIndex { track_index } => {
                write!(f, "检测到重复的曲目序号：{track_index}")
            }
            Self::EmptyTrackId { track_index } => {
                write!(f, "第 {track_index} 首曲目的标识不能为空")
            }
            Self::EmptyTrackTitle { track_id } => {
                write!(f, "曲目 {track_id} 的标题不能为空")
            }
            Self::ZeroTrackDuration { track_id } => {
                write!(f, "曲目 {track_id} 的时长必须大于零毫秒")
            }
            Self::NonFiniteMetric { field, detail } => {
                write!(f, "参数 {field} 存在非法非有限浮点值：{detail}")
            }
            Self::MetricOutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "参数 {field} 数值 {value:.3} 超出允许范围 [{min:.3}, {max:.3}]"
                )
            }
            Self::EmptyPlatformCode => write!(f, "平台档案编码不能为空"),
            Self::EmptyPlatformLabel { code } => {
                write!(f, "平台档案 {code} 的中文名称不能为空")
            }
            Self::DuplicatePlatformCode { code } => {
                write!(f, "检测到重复的平台档案编码：{code}")
            }
            Self::InvalidLimiterLimit { max_gr_db } => {
                write!(
                    f,
                    "限幅器最大增益衰减 {max_gr_db:.2} dB 超出允许范围 [0.00, {MAX_LIMITER_GR_DB:.2}]"
                )
            }
        }
    }
}

impl std::error::Error for BatchLoudnessNormError {}

#[derive(Clone, Debug, PartialEq)]
pub struct LoudnessPlatformProfile {
    pub code: String,
    pub label_zh: String,
    pub category: PlatformCategory,
    pub unit: LoudnessUnit,
    pub mode: NormalizationMode,
    pub target_lufs: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub tolerance_lu: f64,
    pub max_lra_lu: f64,
    pub max_short_term_lufs: Option<f64>,
}

impl LoudnessPlatformProfile {
    pub fn validate(&self) -> Result<(), BatchLoudnessNormError> {
        if self.code.trim().is_empty() {
            return Err(BatchLoudnessNormError::EmptyPlatformCode);
        }
        if self.label_zh.trim().is_empty() {
            return Err(BatchLoudnessNormError::EmptyPlatformLabel {
                code: self.code.clone(),
            });
        }
        validate_finite_range(
            "target_lufs",
            self.target_lufs,
            MIN_LOUDNESS_LUFS,
            MAX_LOUDNESS_LUFS,
        )?;
        validate_finite_range(
            "true_peak_ceiling_dbtp",
            self.true_peak_ceiling_dbtp,
            MIN_CEILING_DBTP,
            MAX_CEILING_DBTP,
        )?;
        validate_finite_range("tolerance_lu", self.tolerance_lu, 0.0, MAX_TOLERANCE_LU)?;
        validate_finite_range("max_lra_lu", self.max_lra_lu, 0.0, MAX_LRA_LU)?;
        if let Some(st_max) = self.max_short_term_lufs {
            validate_finite_range(
                "max_short_term_lufs",
                st_max,
                MIN_LOUDNESS_LUFS,
                MAX_LOUDNESS_LUFS,
            )?;
        }
        Ok(())
    }

    pub fn spotify() -> Self {
        Self {
            code: "spotify".to_string(),
            label_zh: "Spotify 流媒体".to_string(),
            category: PlatformCategory::StreamingMusic,
            unit: LoudnessUnit::Lufs,
            mode: NormalizationMode::AlbumPreserving,
            target_lufs: -14.0,
            true_peak_ceiling_dbtp: -1.0,
            tolerance_lu: 1.0,
            max_lra_lu: 14.0,
            max_short_term_lufs: Some(-8.0),
        }
    }

    pub fn apple_music() -> Self {
        Self {
            code: "apple_music".to_string(),
            label_zh: "Apple Music 流媒体".to_string(),
            category: PlatformCategory::StreamingMusic,
            unit: LoudnessUnit::Lufs,
            mode: NormalizationMode::AttenuateOnly,
            target_lufs: -16.0,
            true_peak_ceiling_dbtp: -1.0,
            tolerance_lu: 1.0,
            max_lra_lu: 15.0,
            max_short_term_lufs: Some(-9.0),
        }
    }

    pub fn youtube() -> Self {
        Self {
            code: "youtube".to_string(),
            label_zh: "YouTube 视频平台".to_string(),
            category: PlatformCategory::StreamingVideo,
            unit: LoudnessUnit::Lufs,
            mode: NormalizationMode::AttenuateOnly,
            target_lufs: -14.0,
            true_peak_ceiling_dbtp: -1.0,
            tolerance_lu: 1.0,
            max_lra_lu: 14.0,
            max_short_term_lufs: Some(-8.0),
        }
    }

    pub fn tidal() -> Self {
        Self {
            code: "tidal".to_string(),
            label_zh: "Tidal 无损流媒体".to_string(),
            category: PlatformCategory::StreamingMusic,
            unit: LoudnessUnit::Lufs,
            mode: NormalizationMode::AlbumPreserving,
            target_lufs: -14.0,
            true_peak_ceiling_dbtp: -1.0,
            tolerance_lu: 1.0,
            max_lra_lu: 14.0,
            max_short_term_lufs: Some(-8.0),
        }
    }

    pub fn amazon_music() -> Self {
        Self {
            code: "amazon_music".to_string(),
            label_zh: "Amazon Music 流媒体".to_string(),
            category: PlatformCategory::StreamingMusic,
            unit: LoudnessUnit::Lufs,
            mode: NormalizationMode::AttenuateOnly,
            target_lufs: -14.0,
            true_peak_ceiling_dbtp: -2.0,
            tolerance_lu: 1.0,
            max_lra_lu: 14.0,
            max_short_term_lufs: Some(-8.0),
        }
    }

    pub fn deezer() -> Self {
        Self {
            code: "deezer".to_string(),
            label_zh: "Deezer 流媒体".to_string(),
            category: PlatformCategory::StreamingMusic,
            unit: LoudnessUnit::Lufs,
            mode: NormalizationMode::AttenuateOnly,
            target_lufs: -15.0,
            true_peak_ceiling_dbtp: -1.0,
            tolerance_lu: 1.0,
            max_lra_lu: 14.0,
            max_short_term_lufs: Some(-9.0),
        }
    }

    pub fn ebu_r128() -> Self {
        Self {
            code: "ebu_r128".to_string(),
            label_zh: "EBU R128 广播标准".to_string(),
            category: PlatformCategory::Broadcast,
            unit: LoudnessUnit::Lufs,
            mode: NormalizationMode::Bidirectional,
            target_lufs: -23.0,
            true_peak_ceiling_dbtp: -1.0,
            tolerance_lu: 0.5,
            max_lra_lu: 18.0,
            max_short_term_lufs: Some(-18.0),
        }
    }

    pub fn atsc_a85() -> Self {
        Self {
            code: "atsc_a85".to_string(),
            label_zh: "ATSC A/85 广播标准".to_string(),
            category: PlatformCategory::Broadcast,
            unit: LoudnessUnit::Lkfs,
            mode: NormalizationMode::Bidirectional,
            target_lufs: -24.0,
            true_peak_ceiling_dbtp: -2.0,
            tolerance_lu: 2.0,
            max_lra_lu: 18.0,
            max_short_term_lufs: Some(-18.0),
        }
    }

    pub fn arib_tr_b32() -> Self {
        Self {
            code: "arib_tr_b32".to_string(),
            label_zh: "ARIB TR-B32 广播标准".to_string(),
            category: PlatformCategory::Broadcast,
            unit: LoudnessUnit::Lkfs,
            mode: NormalizationMode::Bidirectional,
            target_lufs: -24.0,
            true_peak_ceiling_dbtp: -1.0,
            tolerance_lu: 1.0,
            max_lra_lu: 18.0,
            max_short_term_lufs: Some(-18.0),
        }
    }

    pub fn netflix() -> Self {
        Self {
            code: "netflix".to_string(),
            label_zh: "Netflix 影视交付".to_string(),
            category: PlatformCategory::StreamingVideo,
            unit: LoudnessUnit::Lkfs,
            mode: NormalizationMode::Bidirectional,
            target_lufs: -27.0,
            true_peak_ceiling_dbtp: -2.0,
            tolerance_lu: 2.0,
            max_lra_lu: 18.0,
            max_short_term_lufs: None,
        }
    }

    pub fn douyin() -> Self {
        Self {
            code: "douyin".to_string(),
            label_zh: "抖音短视频".to_string(),
            category: PlatformCategory::ShortVideo,
            unit: LoudnessUnit::Lufs,
            mode: NormalizationMode::AttenuateOnly,
            target_lufs: -14.0,
            true_peak_ceiling_dbtp: -1.0,
            tolerance_lu: 1.5,
            max_lra_lu: 12.0,
            max_short_term_lufs: Some(-8.0),
        }
    }

    pub fn bilibili() -> Self {
        Self {
            code: "bilibili".to_string(),
            label_zh: "B站视频平台".to_string(),
            category: PlatformCategory::StreamingVideo,
            unit: LoudnessUnit::Lufs,
            mode: NormalizationMode::AttenuateOnly,
            target_lufs: -14.0,
            true_peak_ceiling_dbtp: -1.0,
            tolerance_lu: 1.5,
            max_lra_lu: 14.0,
            max_short_term_lufs: Some(-8.0),
        }
    }

    pub fn cd_master() -> Self {
        Self {
            code: "cd_master".to_string(),
            label_zh: "CD 实体母带参考".to_string(),
            category: PlatformCategory::PhysicalMaster,
            unit: LoudnessUnit::Lufs,
            mode: NormalizationMode::Bidirectional,
            target_lufs: -9.0,
            true_peak_ceiling_dbtp: -0.3,
            tolerance_lu: 1.5,
            max_lra_lu: 10.0,
            max_short_term_lufs: Some(-5.0),
        }
    }

    pub fn builtin_registry() -> BTreeMap<String, Self> {
        let profiles = [
            Self::spotify(),
            Self::apple_music(),
            Self::youtube(),
            Self::tidal(),
            Self::amazon_music(),
            Self::deezer(),
            Self::ebu_r128(),
            Self::atsc_a85(),
            Self::arib_tr_b32(),
            Self::netflix(),
            Self::douyin(),
            Self::bilibili(),
            Self::cd_master(),
        ];
        let mut map = BTreeMap::new();
        for profile in profiles {
            map.insert(profile.code.clone(), profile);
        }
        map
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AlbumTrackLoudnessInput {
    pub track_index: usize,
    pub track_id: String,
    pub title: String,
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub short_term_max_lufs: f64,
    pub loudness_range_lu: f64,
    pub duration_ms: u64,
    pub intended_offset_lu: f64,
}

impl AlbumTrackLoudnessInput {
    pub fn validate(&self) -> Result<(), BatchLoudnessNormError> {
        if self.track_id.trim().is_empty() {
            return Err(BatchLoudnessNormError::EmptyTrackId {
                track_index: self.track_index,
            });
        }
        if self.title.trim().is_empty() {
            return Err(BatchLoudnessNormError::EmptyTrackTitle {
                track_id: self.track_id.clone(),
            });
        }
        if self.duration_ms == 0 {
            return Err(BatchLoudnessNormError::ZeroTrackDuration {
                track_id: self.track_id.clone(),
            });
        }
        validate_finite_range(
            "integrated_lufs",
            self.integrated_lufs,
            MIN_LOUDNESS_LUFS,
            MAX_LOUDNESS_LUFS,
        )?;
        validate_finite_range(
            "true_peak_dbtp",
            self.true_peak_dbtp,
            MIN_TRUE_PEAK_DBTP,
            MAX_TRUE_PEAK_DBTP,
        )?;
        validate_finite_range(
            "short_term_max_lufs",
            self.short_term_max_lufs,
            MIN_LOUDNESS_LUFS,
            MAX_LOUDNESS_LUFS,
        )?;
        validate_finite_range("loudness_range_lu", self.loudness_range_lu, 0.0, MAX_LRA_LU)?;
        validate_finite_range(
            "intended_offset_lu",
            self.intended_offset_lu,
            -MAX_INTENDED_OFFSET_LU,
            MAX_INTENDED_OFFSET_LU,
        )?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackRelativeBalance {
    pub track_index: usize,
    pub track_id: String,
    pub relative_to_album_lu: f64,
    pub balance_error_lu: f64,
    pub suggested_trim_db: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AlbumLoudnessMetrics {
    pub track_count: usize,
    pub total_duration_ms: u64,
    pub anchor_lufs: f64,
    pub duration_weighted_lufs: f64,
    pub loudest_track_id: String,
    pub loudest_track_lufs: f64,
    pub quietest_track_id: String,
    pub quietest_track_lufs: f64,
    pub loudness_spread_lu: f64,
    pub max_abs_deviation_lu: f64,
    pub rms_deviation_lu: f64,
    pub per_track_balance: BTreeMap<String, TrackRelativeBalance>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeadroomAudit {
    pub measured_true_peak_dbtp: f64,
    pub ceiling_dbtp: f64,
    pub max_allowed_gain_db: f64,
    pub requested_gain_db: f64,
    pub applied_gain_db: f64,
    pub peak_limited_reduction_db: f64,
    pub required_limiter_gr_db: f64,
    pub projected_true_peak_dbtp: f64,
    pub headroom_margin_db: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackNormResult {
    pub track_index: usize,
    pub track_id: String,
    pub title: String,
    pub measured_integrated_lufs: f64,
    pub measured_short_term_max_lufs: f64,
    pub measured_lra_lu: f64,
    pub relative_to_album_lu: f64,
    pub balance_error_lu: f64,
    pub applied_gain_db: f64,
    pub projected_integrated_lufs: f64,
    pub projected_short_term_max_lufs: f64,
    pub target_error_lu: f64,
    pub headroom: HeadroomAudit,
    pub status: ComplianceStatus,
    pub issues_zh: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlatformBatchReport {
    pub platform_code: String,
    pub platform_label_zh: String,
    pub category: PlatformCategory,
    pub unit: LoudnessUnit,
    pub mode: NormalizationMode,
    pub target_lufs: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub tolerance_lu: f64,
    pub max_lra_lu: f64,
    pub album_raw_gain_db: f64,
    pub album_applied_gain_db: f64,
    pub album_peak_limited_reduction_db: f64,
    pub album_projected_lufs: f64,
    pub album_projected_true_peak_dbtp: f64,
    pub album_min_headroom_db: f64,
    pub track_results: BTreeMap<String, TrackNormResult>,
    pub pass_count: usize,
    pub warning_count: usize,
    pub fail_count: usize,
    pub overall_status: ComplianceStatus,
    pub digest_u64: u64,
    pub digest_hex: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BatchLoudnessNormSpec {
    pub album_id: String,
    pub anchor_strategy: AlbumAnchorStrategy,
    pub true_peak_policy: TruePeakPolicy,
    pub balance_trim_limit_db: f64,
    pub tracks: Vec<AlbumTrackLoudnessInput>,
    pub platforms: Vec<LoudnessPlatformProfile>,
}

impl BatchLoudnessNormSpec {
    pub fn validate(&self) -> Result<(), BatchLoudnessNormError> {
        if self.album_id.trim().is_empty() {
            return Err(BatchLoudnessNormError::EmptyAlbumId);
        }
        if self.tracks.is_empty() {
            return Err(BatchLoudnessNormError::EmptyTracks);
        }
        if self.platforms.is_empty() {
            return Err(BatchLoudnessNormError::EmptyPlatforms);
        }
        validate_finite_range(
            "balance_trim_limit_db",
            self.balance_trim_limit_db,
            0.0,
            MAX_TRIM_GAIN_DB,
        )?;
        if let AlbumAnchorStrategy::ManualAnchor { lufs } = self.anchor_strategy {
            validate_finite_range(
                "manual_anchor_lufs",
                lufs,
                MIN_LOUDNESS_LUFS,
                MAX_LOUDNESS_LUFS,
            )?;
        }
        if let TruePeakPolicy::RequireLimiter {
            max_limiter_gr_tenths_db,
        } = self.true_peak_policy
        {
            let max_gr_db = f64::from(max_limiter_gr_tenths_db) / 10.0;
            if max_gr_db > MAX_LIMITER_GR_DB {
                return Err(BatchLoudnessNormError::InvalidLimiterLimit { max_gr_db });
            }
        }
        let mut seen_track_ids = BTreeSet::new();
        let mut seen_indices = BTreeSet::new();
        for track in &self.tracks {
            track.validate()?;
            if !seen_track_ids.insert(track.track_id.clone()) {
                return Err(BatchLoudnessNormError::DuplicateTrackId {
                    track_id: track.track_id.clone(),
                });
            }
            if !seen_indices.insert(track.track_index) {
                return Err(BatchLoudnessNormError::DuplicateTrackIndex {
                    track_index: track.track_index,
                });
            }
        }
        let mut seen_platform_codes = BTreeSet::new();
        for profile in &self.platforms {
            profile.validate()?;
            if !seen_platform_codes.insert(profile.code.clone()) {
                return Err(BatchLoudnessNormError::DuplicatePlatformCode {
                    code: profile.code.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn evaluate(&self) -> Result<BatchLoudnessNormReport, BatchLoudnessNormError> {
        self.validate()?;
        let mut sorted_tracks = self.tracks.clone();
        sorted_tracks.sort_by(|a, b| {
            a.track_index
                .cmp(&b.track_index)
                .then_with(|| a.track_id.cmp(&b.track_id))
        });

        let album_metrics = compute_album_metrics(
            &sorted_tracks,
            self.anchor_strategy,
            self.balance_trim_limit_db,
        );

        let mut platform_reports = BTreeMap::new();
        let mut summary_counts = BTreeMap::new();
        summary_counts.insert("album_track_count".to_string(), sorted_tracks.len());
        summary_counts.insert("platform_count".to_string(), self.platforms.len());
        let mut total_pass_platforms = 0usize;
        let mut total_warning_platforms = 0usize;
        let mut total_fail_platforms = 0usize;

        for profile in &self.platforms {
            let report = evaluate_platform(
                &sorted_tracks,
                &album_metrics,
                profile,
                self.true_peak_policy,
            );
            if report.overall_status.is_fail() {
                total_fail_platforms += 1;
            } else if report.overall_status.is_warning() {
                total_warning_platforms += 1;
            } else {
                total_pass_platforms += 1;
            }
            platform_reports.insert(profile.code.clone(), report);
        }

        summary_counts.insert("platforms_clean_pass".to_string(), total_pass_platforms);
        summary_counts.insert(
            "platforms_warning_pass".to_string(),
            total_warning_platforms,
        );
        summary_counts.insert("platforms_failed".to_string(), total_fail_platforms);

        let mut report = BatchLoudnessNormReport {
            schema_version: BATCH_LOUDNESS_NORM_SCHEMA_VERSION,
            album_id: self.album_id.clone(),
            anchor_strategy: self.anchor_strategy,
            true_peak_policy: self.true_peak_policy,
            album_metrics,
            platform_reports,
            summary_counts,
            fnv1a_64: 0,
            digest_hex: String::new(),
        };
        let digest = compute_report_fnv1a64(&report);
        report.fnv1a_64 = digest;
        report.digest_hex = format!("{digest:016x}");
        Ok(report)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BatchLoudnessNormReport {
    pub schema_version: u32,
    pub album_id: String,
    pub anchor_strategy: AlbumAnchorStrategy,
    pub true_peak_policy: TruePeakPolicy,
    pub album_metrics: AlbumLoudnessMetrics,
    pub platform_reports: BTreeMap<String, PlatformBatchReport>,
    pub summary_counts: BTreeMap<String, usize>,
    pub fnv1a_64: u64,
    pub digest_hex: String,
}

impl BatchLoudnessNormReport {
    pub fn recompute_digest(&self) -> u64 {
        compute_report_fnv1a64(self)
    }

    pub fn to_canonical_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "schema={};album={};anchor={};policy={};tracks={};duration_ms={};anchor_lufs={:.3};spread_lu={:.3};rms_dev_lu={:.3};digest={}\n",
            self.schema_version,
            self.album_id,
            self.anchor_strategy.code(),
            self.true_peak_policy.code(),
            self.album_metrics.track_count,
            self.album_metrics.total_duration_ms,
            normalize_zero(self.album_metrics.anchor_lufs),
            normalize_zero(self.album_metrics.loudness_spread_lu),
            normalize_zero(self.album_metrics.rms_deviation_lu),
            self.digest_hex,
        ));
        for (code, platform) in &self.platform_reports {
            out.push_str(&format!(
                "platform={};target={:.2};ceil={:.2};mode={};album_gain={:.3};status={};pass={};warn={};fail={};p_digest={}\n",
                code,
                normalize_zero(platform.target_lufs),
                normalize_zero(platform.true_peak_ceiling_dbtp),
                platform.mode.code(),
                normalize_zero(platform.album_applied_gain_db),
                platform.overall_status.code(),
                platform.pass_count,
                platform.warning_count,
                platform.fail_count,
                platform.digest_hex,
            ));
        }
        out
    }
}

pub fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

fn fnv1a_update_str(hash: &mut u64, text: &str) {
    let len = text.len() as u64;
    fnv1a_update(hash, &len.to_le_bytes());
    fnv1a_update(hash, text.as_bytes());
}

fn fnv1a_update_f64_quantized(hash: &mut u64, value: f64) {
    let scaled = (normalize_zero(value) * 10_000.0).round() as i64;
    fnv1a_update(hash, &scaled.to_le_bytes());
}

fn validate_finite_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), BatchLoudnessNormError> {
    if !value.is_finite() {
        return Err(BatchLoudnessNormError::NonFiniteMetric {
            field,
            detail: format!("{value}"),
        });
    }
    if value < min || value > max {
        return Err(BatchLoudnessNormError::MetricOutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn db_to_power(db: f64) -> f64 {
    10.0_f64.powf(db / 10.0)
}

fn power_to_db(power: f64) -> f64 {
    if power <= 0.0 || !power.is_finite() {
        MIN_LOUDNESS_LUFS
    } else {
        (10.0 * power.log10()).clamp(MIN_LOUDNESS_LUFS, MAX_LOUDNESS_LUFS)
    }
}

fn compute_album_metrics(
    sorted_tracks: &[AlbumTrackLoudnessInput],
    strategy: AlbumAnchorStrategy,
    balance_trim_limit_db: f64,
) -> AlbumLoudnessMetrics {
    let mut total_duration_ms = 0u64;
    let mut weighted_energy_sum = 0.0_f64;
    let mut loudest_id = sorted_tracks[0].track_id.clone();
    let mut loudest_lufs = sorted_tracks[0].integrated_lufs;
    let mut quietest_id = sorted_tracks[0].track_id.clone();
    let mut quietest_lufs = sorted_tracks[0].integrated_lufs;
    let mut lufs_values = Vec::with_capacity(sorted_tracks.len());

    for track in sorted_tracks {
        total_duration_ms = total_duration_ms.saturating_add(track.duration_ms);
        weighted_energy_sum += (track.duration_ms as f64) * db_to_power(track.integrated_lufs);
        if track.integrated_lufs > loudest_lufs
            || (track.integrated_lufs == loudest_lufs && track.track_id < loudest_id)
        {
            loudest_lufs = track.integrated_lufs;
            loudest_id = track.track_id.clone();
        }
        if track.integrated_lufs < quietest_lufs
            || (track.integrated_lufs == quietest_lufs && track.track_id < quietest_id)
        {
            quietest_lufs = track.integrated_lufs;
            quietest_id = track.track_id.clone();
        }
        lufs_values.push(track.integrated_lufs);
    }

    let duration_weighted_lufs = if total_duration_ms > 0 {
        power_to_db(weighted_energy_sum / (total_duration_ms as f64))
    } else {
        MIN_LOUDNESS_LUFS
    };

    lufs_values.sort_by(f64::total_cmp);
    let mid = lufs_values.len() / 2;
    let median_lufs = if lufs_values.len() % 2 == 1 {
        lufs_values[mid]
    } else {
        (lufs_values[mid - 1] + lufs_values[mid]) / 2.0
    };

    let anchor_lufs = match strategy {
        AlbumAnchorStrategy::DurationWeightedPowerMean => duration_weighted_lufs,
        AlbumAnchorStrategy::PeakEnergyTrack => loudest_lufs,
        AlbumAnchorStrategy::MedianIntegrated => median_lufs,
        AlbumAnchorStrategy::ManualAnchor { lufs } => lufs,
    };

    let mut max_abs_deviation_lu = 0.0_f64;
    let mut sq_error_sum = 0.0_f64;
    let mut per_track_balance = BTreeMap::new();

    for track in sorted_tracks {
        let relative_to_album_lu = normalize_zero(track.integrated_lufs - anchor_lufs);
        let balance_error_lu =
            normalize_zero((track.integrated_lufs - track.intended_offset_lu) - anchor_lufs);
        let abs_err = balance_error_lu.abs();
        if abs_err > max_abs_deviation_lu {
            max_abs_deviation_lu = abs_err;
        }
        sq_error_sum += balance_error_lu * balance_error_lu;
        let suggested_trim_db = normalize_zero(
            (-balance_error_lu).clamp(-balance_trim_limit_db, balance_trim_limit_db),
        );
        per_track_balance.insert(
            track.track_id.clone(),
            TrackRelativeBalance {
                track_index: track.track_index,
                track_id: track.track_id.clone(),
                relative_to_album_lu,
                balance_error_lu,
                suggested_trim_db,
            },
        );
    }

    let rms_deviation_lu = if sorted_tracks.is_empty() {
        0.0
    } else {
        normalize_zero((sq_error_sum / (sorted_tracks.len() as f64)).sqrt())
    };

    AlbumLoudnessMetrics {
        track_count: sorted_tracks.len(),
        total_duration_ms,
        anchor_lufs: normalize_zero(anchor_lufs),
        duration_weighted_lufs: normalize_zero(duration_weighted_lufs),
        loudest_track_id: loudest_id,
        loudest_track_lufs: normalize_zero(loudest_lufs),
        quietest_track_id: quietest_id,
        quietest_track_lufs: normalize_zero(quietest_lufs),
        loudness_spread_lu: normalize_zero((loudest_lufs - quietest_lufs).max(0.0)),
        max_abs_deviation_lu: normalize_zero(max_abs_deviation_lu),
        rms_deviation_lu,
        per_track_balance,
    }
}

fn evaluate_headroom(
    measured_true_peak_dbtp: f64,
    ceiling_dbtp: f64,
    requested_gain_db: f64,
    policy: TruePeakPolicy,
) -> (HeadroomAudit, bool, bool) {
    let max_allowed_gain_db = normalize_zero(ceiling_dbtp - measured_true_peak_dbtp);
    let raw_projected_peak = measured_true_peak_dbtp + requested_gain_db;
    let overshoot_db = (raw_projected_peak - ceiling_dbtp).max(0.0);

    let (
        applied_gain_db,
        peak_limited_reduction_db,
        required_limiter_gr_db,
        peak_clamped,
        peak_failed,
    ) = if overshoot_db <= 1e-9 {
        (normalize_zero(requested_gain_db), 0.0, 0.0, false, false)
    } else {
        match policy {
            TruePeakPolicy::StrictReject => (
                normalize_zero(requested_gain_db),
                0.0,
                normalize_zero(overshoot_db),
                false,
                true,
            ),
            TruePeakPolicy::ClampGain => (
                max_allowed_gain_db,
                normalize_zero(requested_gain_db - max_allowed_gain_db),
                0.0,
                true,
                false,
            ),
            TruePeakPolicy::RequireLimiter {
                max_limiter_gr_tenths_db,
            } => {
                let max_gr = f64::from(max_limiter_gr_tenths_db) / 10.0;
                if overshoot_db <= max_gr + 1e-9 {
                    (
                        normalize_zero(requested_gain_db),
                        0.0,
                        normalize_zero(overshoot_db),
                        false,
                        false,
                    )
                } else {
                    (
                        normalize_zero(requested_gain_db),
                        0.0,
                        normalize_zero(overshoot_db),
                        false,
                        true,
                    )
                }
            }
        }
    };

    let projected_true_peak_dbtp = if matches!(policy, TruePeakPolicy::RequireLimiter { .. })
        && required_limiter_gr_db > 0.0
        && !peak_failed
    {
        normalize_zero(ceiling_dbtp)
    } else {
        normalize_zero(measured_true_peak_dbtp + applied_gain_db)
    };
    let headroom_margin_db = normalize_zero(ceiling_dbtp - projected_true_peak_dbtp);

    (
        HeadroomAudit {
            measured_true_peak_dbtp: normalize_zero(measured_true_peak_dbtp),
            ceiling_dbtp: normalize_zero(ceiling_dbtp),
            max_allowed_gain_db,
            requested_gain_db: normalize_zero(requested_gain_db),
            applied_gain_db,
            peak_limited_reduction_db,
            required_limiter_gr_db,
            projected_true_peak_dbtp,
            headroom_margin_db,
        },
        peak_clamped,
        peak_failed,
    )
}

fn evaluate_platform(
    sorted_tracks: &[AlbumTrackLoudnessInput],
    album_metrics: &AlbumLoudnessMetrics,
    profile: &LoudnessPlatformProfile,
    policy: TruePeakPolicy,
) -> PlatformBatchReport {
    let raw_album_gain = match profile.mode {
        NormalizationMode::Bidirectional | NormalizationMode::AlbumPreserving => {
            profile.target_lufs - album_metrics.anchor_lufs
        }
        NormalizationMode::AttenuateOnly => {
            (profile.target_lufs - album_metrics.anchor_lufs).min(0.0)
        }
    };
    let album_raw_gain_db = normalize_zero(raw_album_gain);

    let mut album_max_true_peak = sorted_tracks[0].true_peak_dbtp;
    for track in sorted_tracks {
        if track.true_peak_dbtp > album_max_true_peak {
            album_max_true_peak = track.true_peak_dbtp;
        }
    }

    let (album_headroom, album_clamped, _album_failed) = evaluate_headroom(
        album_max_true_peak,
        profile.true_peak_ceiling_dbtp,
        album_raw_gain_db,
        policy,
    );
    let album_applied_gain_db =
        if matches!(profile.mode, NormalizationMode::AlbumPreserving) && album_clamped {
            album_headroom.applied_gain_db
        } else {
            album_raw_gain_db
        };

    let mut track_results = BTreeMap::new();
    let mut pass_count = 0usize;
    let mut warning_count = 0usize;
    let mut fail_count = 0usize;
    let mut overall_status = ComplianceStatus::Pass;
    let mut album_min_headroom_db = f64::INFINITY;
    let mut album_projected_true_peak_dbtp = f64::NEG_INFINITY;

    for track in sorted_tracks {
        let balance = album_metrics.per_track_balance.get(&track.track_id);
        let relative_to_album_lu = balance.map_or(0.0, |b| b.relative_to_album_lu);
        let balance_error_lu = balance.map_or(0.0, |b| b.balance_error_lu);

        let requested_gain_db = match profile.mode {
            NormalizationMode::AlbumPreserving => album_applied_gain_db,
            NormalizationMode::Bidirectional => profile.target_lufs - track.integrated_lufs,
            NormalizationMode::AttenuateOnly => {
                (profile.target_lufs - track.integrated_lufs).min(0.0)
            }
        };

        let (mut headroom, mut peak_clamped, peak_failed) = evaluate_headroom(
            track.true_peak_dbtp,
            profile.true_peak_ceiling_dbtp,
            requested_gain_db,
            policy,
        );
        if matches!(profile.mode, NormalizationMode::AlbumPreserving) && album_clamped {
            peak_clamped = true;
            let album_reduction = normalize_zero(album_raw_gain_db - album_applied_gain_db);
            if headroom.peak_limited_reduction_db < album_reduction {
                headroom.peak_limited_reduction_db = album_reduction;
                headroom.requested_gain_db = album_raw_gain_db;
            }
        }
        if headroom.headroom_margin_db < album_min_headroom_db {
            album_min_headroom_db = headroom.headroom_margin_db;
        }
        if headroom.projected_true_peak_dbtp > album_projected_true_peak_dbtp {
            album_projected_true_peak_dbtp = headroom.projected_true_peak_dbtp;
        }

        let projected_integrated_lufs =
            normalize_zero(track.integrated_lufs + headroom.applied_gain_db);
        let projected_short_term_max_lufs =
            normalize_zero(track.short_term_max_lufs + headroom.applied_gain_db);
        let target_error_lu = normalize_zero(projected_integrated_lufs - profile.target_lufs);

        let mut issues_zh = Vec::new();
        let mut status = ComplianceStatus::Pass;

        if peak_failed {
            status = ComplianceStatus::FailTruePeak;
            issues_zh.push(format!(
                "真峰值超出上限 {:.2} dBTP，需额外衰减或限幅 {:.2} dB",
                profile.true_peak_ceiling_dbtp, headroom.required_limiter_gr_db
            ));
        } else if headroom.required_limiter_gr_db > 0.0 {
            if status.severity_rank() < ComplianceStatus::PassWithLimiter.severity_rank() {
                status = ComplianceStatus::PassWithLimiter;
            }
            issues_zh.push(format!(
                "需启用真峰值限幅器，预估最大增益衰减 {:.2} dB",
                headroom.required_limiter_gr_db
            ));
        } else if peak_clamped {
            if status.severity_rank() < ComplianceStatus::PassPeakLimited.severity_rank() {
                status = ComplianceStatus::PassPeakLimited;
            }
            issues_zh.push(format!(
                "受真峰值余量约束，增益已钳制降低 {:.2} dB",
                headroom.peak_limited_reduction_db
            ));
        }

        if !matches!(profile.mode, NormalizationMode::AlbumPreserving)
            && target_error_lu.abs() > profile.tolerance_lu + 1e-9
        {
            if status.severity_rank() < ComplianceStatus::FailLoudnessTarget.severity_rank() {
                status = ComplianceStatus::FailLoudnessTarget;
            }
            issues_zh.push(format!(
                "目标响度偏差 {:.2} LU，超出容差 ±{:.2} LU",
                target_error_lu, profile.tolerance_lu
            ));
        }

        if track.loudness_range_lu > profile.max_lra_lu + 1e-9 {
            if status.severity_rank() < ComplianceStatus::FailLoudnessRange.severity_rank() {
                status = ComplianceStatus::FailLoudnessRange;
            }
            issues_zh.push(format!(
                "响度范围 {:.2} LU 超出平台上限 {:.2} LU",
                track.loudness_range_lu, profile.max_lra_lu
            ));
        }

        if let Some(st_max) = profile.max_short_term_lufs
            && projected_short_term_max_lufs > st_max + 1e-9
        {
            if status.severity_rank() < ComplianceStatus::FailShortTerm.severity_rank() {
                status = ComplianceStatus::FailShortTerm;
            }
            issues_zh.push(format!(
                "短时最大响度 {:.2} {} 超出上限 {:.2} {}",
                projected_short_term_max_lufs,
                profile.unit.as_str(),
                st_max,
                profile.unit.as_str()
            ));
        }

        if status.is_fail() {
            fail_count += 1;
        } else if status.is_warning() {
            warning_count += 1;
        } else {
            pass_count += 1;
        }
        if status.severity_rank() > overall_status.severity_rank() {
            overall_status = status;
        }

        track_results.insert(
            track.track_id.clone(),
            TrackNormResult {
                track_index: track.track_index,
                track_id: track.track_id.clone(),
                title: track.title.clone(),
                measured_integrated_lufs: normalize_zero(track.integrated_lufs),
                measured_short_term_max_lufs: normalize_zero(track.short_term_max_lufs),
                measured_lra_lu: normalize_zero(track.loudness_range_lu),
                relative_to_album_lu,
                balance_error_lu,
                applied_gain_db: headroom.applied_gain_db,
                projected_integrated_lufs,
                projected_short_term_max_lufs,
                target_error_lu,
                headroom,
                status,
                issues_zh,
            },
        );
    }

    let mut report = PlatformBatchReport {
        platform_code: profile.code.clone(),
        platform_label_zh: profile.label_zh.clone(),
        category: profile.category,
        unit: profile.unit,
        mode: profile.mode,
        target_lufs: normalize_zero(profile.target_lufs),
        true_peak_ceiling_dbtp: normalize_zero(profile.true_peak_ceiling_dbtp),
        tolerance_lu: normalize_zero(profile.tolerance_lu),
        max_lra_lu: normalize_zero(profile.max_lra_lu),
        album_raw_gain_db,
        album_applied_gain_db: normalize_zero(album_applied_gain_db),
        album_peak_limited_reduction_db: normalize_zero(album_raw_gain_db - album_applied_gain_db),
        album_projected_lufs: normalize_zero(album_metrics.anchor_lufs + album_applied_gain_db),
        album_projected_true_peak_dbtp: if album_projected_true_peak_dbtp.is_finite() {
            normalize_zero(album_projected_true_peak_dbtp)
        } else {
            MIN_TRUE_PEAK_DBTP
        },
        album_min_headroom_db: if album_min_headroom_db.is_finite() {
            normalize_zero(album_min_headroom_db)
        } else {
            0.0
        },
        track_results,
        pass_count,
        warning_count,
        fail_count,
        overall_status,
        digest_u64: 0,
        digest_hex: String::new(),
    };
    let p_digest = compute_platform_fnv1a64(&report);
    report.digest_u64 = p_digest;
    report.digest_hex = format!("{p_digest:016x}");
    report
}

fn compute_platform_fnv1a64(platform: &PlatformBatchReport) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    fnv1a_update_str(&mut hash, &platform.platform_code);
    fnv1a_update_str(&mut hash, platform.category.code());
    fnv1a_update_str(&mut hash, platform.unit.as_str());
    fnv1a_update_str(&mut hash, platform.mode.code());
    fnv1a_update_f64_quantized(&mut hash, platform.target_lufs);
    fnv1a_update_f64_quantized(&mut hash, platform.true_peak_ceiling_dbtp);
    fnv1a_update_f64_quantized(&mut hash, platform.tolerance_lu);
    fnv1a_update_f64_quantized(&mut hash, platform.max_lra_lu);
    fnv1a_update_f64_quantized(&mut hash, platform.album_raw_gain_db);
    fnv1a_update_f64_quantized(&mut hash, platform.album_applied_gain_db);
    fnv1a_update_f64_quantized(&mut hash, platform.album_projected_true_peak_dbtp);
    fnv1a_update_f64_quantized(&mut hash, platform.album_min_headroom_db);
    fnv1a_update(&mut hash, &(platform.pass_count as u64).to_le_bytes());
    fnv1a_update(&mut hash, &(platform.warning_count as u64).to_le_bytes());
    fnv1a_update(&mut hash, &(platform.fail_count as u64).to_le_bytes());
    fnv1a_update_str(&mut hash, platform.overall_status.code());

    for (track_id, tr) in &platform.track_results {
        fnv1a_update_str(&mut hash, track_id);
        fnv1a_update(&mut hash, &(tr.track_index as u64).to_le_bytes());
        fnv1a_update_f64_quantized(&mut hash, tr.measured_integrated_lufs);
        fnv1a_update_f64_quantized(&mut hash, tr.applied_gain_db);
        fnv1a_update_f64_quantized(&mut hash, tr.projected_integrated_lufs);
        fnv1a_update_f64_quantized(&mut hash, tr.headroom.projected_true_peak_dbtp);
        fnv1a_update_f64_quantized(&mut hash, tr.headroom.headroom_margin_db);
        fnv1a_update_f64_quantized(&mut hash, tr.headroom.peak_limited_reduction_db);
        fnv1a_update_f64_quantized(&mut hash, tr.headroom.required_limiter_gr_db);
        fnv1a_update_str(&mut hash, tr.status.code());
    }
    hash
}

fn compute_report_fnv1a64(report: &BatchLoudnessNormReport) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    fnv1a_update(&mut hash, &report.schema_version.to_le_bytes());
    fnv1a_update_str(&mut hash, &report.album_id);
    fnv1a_update_str(&mut hash, report.anchor_strategy.code());
    fnv1a_update_str(&mut hash, report.true_peak_policy.code());
    fnv1a_update(
        &mut hash,
        &(report.album_metrics.track_count as u64).to_le_bytes(),
    );
    fnv1a_update(
        &mut hash,
        &report.album_metrics.total_duration_ms.to_le_bytes(),
    );
    fnv1a_update_f64_quantized(&mut hash, report.album_metrics.anchor_lufs);
    fnv1a_update_f64_quantized(&mut hash, report.album_metrics.loudness_spread_lu);
    fnv1a_update_f64_quantized(&mut hash, report.album_metrics.max_abs_deviation_lu);
    fnv1a_update_f64_quantized(&mut hash, report.album_metrics.rms_deviation_lu);

    for (code, platform) in &report.platform_reports {
        fnv1a_update_str(&mut hash, code);
        fnv1a_update(&mut hash, &platform.digest_u64.to_le_bytes());
    }
    for (key, value) in &report.summary_counts {
        fnv1a_update_str(&mut hash, key);
        fnv1a_update(&mut hash, &(*value as u64).to_le_bytes());
    }
    hash
}

#[cfg(test)]
mod tests;
