use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const ABSOLUTE_GATE_LUFS: f64 = -70.0;
const RELATIVE_GATE_OFFSET_LU: f64 = -10.0;
const LRA_RELATIVE_GATE_OFFSET_LU: f64 = -20.0;
const DEFAULT_MOMENTARY_WINDOW_MS: u64 = 400;
const DEFAULT_SHORT_TERM_WINDOW_MS: u64 = 3_000;
const DEFAULT_HOP_MS: u64 = 100;
const DEFAULT_OVERSAMPLING_FACTOR: usize = 4;
const MAX_OVERSAMPLING_FACTOR: usize = 8;
const MAX_METER_BLOCKS: usize = 200_000;
const MIN_LINEAR_AMPLITUDE: f64 = 1.0e-12;
const LUFS_OFFSET_DB: f64 = -0.691;
const MIN_LOUDNESS_FLOOR_LUFS: f64 = -120.0;
const DEFAULT_MERGE_GAP_MS: u64 = 250;
const DEFAULT_LRA_LOW_PERCENTILE: f64 = 10.0;
const DEFAULT_LRA_HIGH_PERCENTILE: f64 = 95.0;
const HISTOGRAM_BINS_PER_LU: f64 = 10.0;
const DEFAULT_ISP_GUARD_MARGIN_DB: f64 = 0.1;
const MAX_SINGLE_PASS_LIMITER_GR_DB: f64 = 6.0;
const DEFAULT_TARGET_BIT_DEPTH: u16 = 24;
const SINC_HALF_TAPS: usize = 6;
const CHANNEL_BALANCE_WARN_DB: f64 = 3.0;
const CHANNEL_BALANCE_CRIT_DB: f64 = 6.0;
const DIALNORM_TOLERANCE_DB: f64 = 1.0;
const SCORE_BASE: f64 = 100.0;
const SCORE_PENALTY_CRITICAL: f64 = 22.0;
const SCORE_PENALTY_WARNING: f64 = 8.0;
const SCORE_PENALTY_ADVISORY: f64 = 2.0;

#[derive(Debug, Clone, PartialEq)]
pub enum LoudnessComplianceError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelLayout {
        reason: String,
    },
    EmptyAudioBuffer,
    MismatchedChannelSamples {
        expected: usize,
        actual: usize,
        channel_index: usize,
    },
    InvalidInterleavedLength {
        length: usize,
        channels: usize,
    },
    InvalidTimingParameter {
        name: String,
        value_ms: u64,
    },
    InvalidOversamplingFactor {
        factor: usize,
    },
    InvalidProfileParameter {
        name: String,
        value: f64,
        reason: String,
    },
    InvalidLimiterParameter {
        name: String,
        value: f64,
        reason: String,
    },
    NonFiniteNumericValue {
        context: String,
    },
    UnknownProfilePreset {
        name: String,
    },
    DuplicateProfileName {
        name: String,
    },
    InvalidTimeRange {
        start_ms: u64,
        end_ms: u64,
    },
    BlockBudgetExceeded {
        actual: usize,
        max_allowed: usize,
    },
    EmptyBlockSeries,
    InvalidPercentileRange {
        low: f64,
        high: f64,
    },
    UnsupportedBitDepth {
        bit_depth: u16,
    },
    InvalidGainValue {
        gain_db: f64,
    },
}

impl fmt::Display for LoudnessComplianceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidChannelLayout { reason } => {
                write!(f, "声道布局配置无效：{reason}")
            }
            Self::EmptyAudioBuffer => {
                write!(f, "输入音频缓冲区为空，无法执行响度测量")
            }
            Self::MismatchedChannelSamples {
                expected,
                actual,
                channel_index,
            } => {
                write!(
                    f,
                    "第 {channel_index} 声道采样点数不一致：期望 {expected}，实际 {actual}"
                )
            }
            Self::InvalidInterleavedLength { length, channels } => {
                write!(f, "交错音频长度 {length} 不能被声道数 {channels} 整除")
            }
            Self::InvalidTimingParameter { name, value_ms } => {
                write!(f, "时间窗口参数「{name}」无效：{value_ms} ms")
            }
            Self::InvalidOversamplingFactor { factor } => {
                write!(f, "真峰值过采样倍率无效：{factor}，仅支持 1、2、4、8 倍")
            }
            Self::InvalidProfileParameter {
                name,
                value,
                reason,
            } => {
                write!(f, "合规配置参数「{name}」取值 {value:.3} 无效：{reason}")
            }
            Self::InvalidLimiterParameter {
                name,
                value,
                reason,
            } => {
                write!(f, "导出限幅器参数「{name}」取值 {value:.3} 无效：{reason}")
            }
            Self::NonFiniteNumericValue { context } => {
                write!(f, "检测到非有限数值（NaN 或无穷大），位置：{context}")
            }
            Self::UnknownProfilePreset { name } => {
                write!(f, "未找到指定的响度合规预设：「{name}」")
            }
            Self::DuplicateProfileName { name } => {
                write!(f, "响度合规配置名称重复：「{name}」")
            }
            Self::InvalidTimeRange { start_ms, end_ms } => {
                write!(f, "时间区间无效：起点 {start_ms} ms 大于终点 {end_ms} ms")
            }
            Self::BlockBudgetExceeded {
                actual,
                max_allowed,
            } => {
                write!(f, "测量块数量 {actual} 超出上限 {max_allowed}")
            }
            Self::EmptyBlockSeries => {
                write!(f, "响度测量块序列为空，无法计算综合响度")
            }
            Self::InvalidPercentileRange { low, high } => {
                write!(f, "响度范围百分位区间无效：{low:.2}% 至 {high:.2}%")
            }
            Self::UnsupportedBitDepth { bit_depth } => {
                write!(
                    f,
                    "不支持的导出位深：{bit_depth} bit，仅支持 16、24、32 bit"
                )
            }
            Self::InvalidGainValue { gain_db } => {
                write!(
                    f,
                    "增益调整值无效：{gain_db:.3} dB，超出允许范围 [-60.0, 40.0]"
                )
            }
        }
    }
}

impl std::error::Error for LoudnessComplianceError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LoudnessStandard {
    EbuR128Broadcast,
    EbuR128S1Advertising,
    AtscA85Broadcast,
    AribB32Japan,
    SpotifyStreaming,
    AppleMusicStreaming,
    YouTubeStreaming,
    TidalStreaming,
    NetflixStreaming,
    PodcastStereo,
    PodcastMono,
    CinemaTrailer,
    Custom,
}

impl LoudnessStandard {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::EbuR128Broadcast => "EBU R128 广电节目",
            Self::EbuR128S1Advertising => "EBU R128 s1 广电广告",
            Self::AtscA85Broadcast => "ATSC A/85 北美广电",
            Self::AribB32Japan => "ARIB TR-B32 日本广电",
            Self::SpotifyStreaming => "Spotify 流媒体",
            Self::AppleMusicStreaming => "Apple Music 流媒体",
            Self::YouTubeStreaming => "YouTube 流媒体",
            Self::TidalStreaming => "TIDAL 流媒体",
            Self::NetflixStreaming => "Netflix 剧集对白锚点",
            Self::PodcastStereo => "立体声播客",
            Self::PodcastMono => "单声道播客",
            Self::CinemaTrailer => "影院预告片",
            Self::Custom => "自定义合规标准",
        }
    }

    pub fn code_name(self) -> &'static str {
        match self {
            Self::EbuR128Broadcast => "ebu_r128_broadcast",
            Self::EbuR128S1Advertising => "ebu_r128_s1_advertising",
            Self::AtscA85Broadcast => "atsc_a85_broadcast",
            Self::AribB32Japan => "arib_tr_b32_japan",
            Self::SpotifyStreaming => "spotify_streaming",
            Self::AppleMusicStreaming => "apple_music_streaming",
            Self::YouTubeStreaming => "youtube_streaming",
            Self::TidalStreaming => "tidal_streaming",
            Self::NetflixStreaming => "netflix_streaming",
            Self::PodcastStereo => "podcast_stereo",
            Self::PodcastMono => "podcast_mono",
            Self::CinemaTrailer => "cinema_trailer",
            Self::Custom => "custom",
        }
    }

    pub fn all_builtin() -> Vec<Self> {
        vec![
            Self::EbuR128Broadcast,
            Self::EbuR128S1Advertising,
            Self::AtscA85Broadcast,
            Self::AribB32Japan,
            Self::SpotifyStreaming,
            Self::AppleMusicStreaming,
            Self::YouTubeStreaming,
            Self::TidalStreaming,
            Self::NetflixStreaming,
            Self::PodcastStereo,
            Self::PodcastMono,
            Self::CinemaTrailer,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelRole {
    Mono,
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRear,
    RightRear,
    TopFrontLeft,
    TopFrontRight,
}

impl ChannelRole {
    pub fn bs1770_weight(self) -> f64 {
        match self {
            Self::Mono | Self::Left | Self::Right | Self::Center => 1.0,
            Self::Lfe => 0.0,
            Self::LeftSurround | Self::RightSurround | Self::LeftRear | Self::RightRear => 1.41,
            Self::TopFrontLeft | Self::TopFrontRight => 1.41,
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道(M)",
            Self::Left => "左前(L)",
            Self::Right => "右前(R)",
            Self::Center => "中置(C)",
            Self::Lfe => "超低频(LFE)",
            Self::LeftSurround => "左环绕(Ls)",
            Self::RightSurround => "右环绕(Rs)",
            Self::LeftRear => "左后(Lrs)",
            Self::RightRear => "右后(Rrs)",
            Self::TopFrontLeft => "顶前左(Tfl)",
            Self::TopFrontRight => "顶前右(Tfr)",
        }
    }

    pub fn is_front_pair_member(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Surround51,
    Surround71,
    Atmos512,
    Custom(Vec<ChannelRole>),
}

impl ChannelLayout {
    pub fn roles(&self) -> Vec<ChannelRole> {
        match self {
            Self::Mono => vec![ChannelRole::Mono],
            Self::Stereo => vec![ChannelRole::Left, ChannelRole::Right],
            Self::Surround51 => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
            ],
            Self::Surround71 => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
                ChannelRole::LeftRear,
                ChannelRole::RightRear,
            ],
            Self::Atmos512 => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
                ChannelRole::TopFrontLeft,
                ChannelRole::TopFrontRight,
            ],
            Self::Custom(list) => list.clone(),
        }
    }

    pub fn channel_count(&self) -> usize {
        self.roles().len()
    }

    pub fn validate(&self) -> Result<(), LoudnessComplianceError> {
        let roles = self.roles();
        if roles.is_empty() {
            return Err(LoudnessComplianceError::InvalidChannelLayout {
                reason: "声道列表不能为空".to_string(),
            });
        }
        let non_lfe = roles.iter().filter(|r| **r != ChannelRole::Lfe).count();
        if non_lfe == 0 {
            return Err(LoudnessComplianceError::InvalidChannelLayout {
                reason: "至少需要一个参与计权的非 LFE 声道".to_string(),
            });
        }
        let mut seen = BTreeSet::new();
        for role in roles {
            if !seen.insert(role) {
                return Err(LoudnessComplianceError::InvalidChannelLayout {
                    reason: format!("存在重复声道角色：{}", role.display_name_zh()),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceProfile {
    pub name: String,
    pub standard: LoudnessStandard,
    pub target_integrated_lufs: f64,
    pub integrated_tolerance_lu: f64,
    pub max_true_peak_dbtp: f64,
    pub max_momentary_lufs: Option<f64>,
    pub max_short_term_lufs: Option<f64>,
    pub min_lra_lu: f64,
    pub max_lra_lu: f64,
    pub max_true_peak_overshoots: usize,
    pub require_dialnorm_alignment: bool,
    pub expected_dialnorm_db: Option<f64>,
    pub max_channel_balance_drift_db: f64,
}

impl ComplianceProfile {
    pub fn from_standard(standard: LoudnessStandard) -> Self {
        match standard {
            LoudnessStandard::EbuR128Broadcast => Self {
                name: "EBU R128 广电节目".to_string(),
                standard,
                target_integrated_lufs: -23.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                max_momentary_lufs: Some(-15.0),
                max_short_term_lufs: Some(-18.0),
                min_lra_lu: 4.0,
                max_lra_lu: 20.0,
                max_true_peak_overshoots: 0,
                require_dialnorm_alignment: false,
                expected_dialnorm_db: None,
                max_channel_balance_drift_db: CHANNEL_BALANCE_WARN_DB,
            },
            LoudnessStandard::EbuR128S1Advertising => Self {
                name: "EBU R128 s1 广电广告".to_string(),
                standard,
                target_integrated_lufs: -23.0,
                integrated_tolerance_lu: 0.5,
                max_true_peak_dbtp: -1.0,
                max_momentary_lufs: Some(-18.0),
                max_short_term_lufs: Some(-18.0),
                min_lra_lu: 1.0,
                max_lra_lu: 12.0,
                max_true_peak_overshoots: 0,
                require_dialnorm_alignment: false,
                expected_dialnorm_db: None,
                max_channel_balance_drift_db: CHANNEL_BALANCE_WARN_DB,
            },
            LoudnessStandard::AtscA85Broadcast => Self {
                name: "ATSC A/85 北美广电".to_string(),
                standard,
                target_integrated_lufs: -24.0,
                integrated_tolerance_lu: 2.0,
                max_true_peak_dbtp: -2.0,
                max_momentary_lufs: Some(-16.0),
                max_short_term_lufs: Some(-18.0),
                min_lra_lu: 4.0,
                max_lra_lu: 18.0,
                max_true_peak_overshoots: 0,
                require_dialnorm_alignment: true,
                expected_dialnorm_db: Some(-24.0),
                max_channel_balance_drift_db: CHANNEL_BALANCE_WARN_DB,
            },
            LoudnessStandard::AribB32Japan => Self {
                name: "ARIB TR-B32 日本广电".to_string(),
                standard,
                target_integrated_lufs: -24.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                max_momentary_lufs: Some(-16.0),
                max_short_term_lufs: Some(-18.0),
                min_lra_lu: 3.0,
                max_lra_lu: 18.0,
                max_true_peak_overshoots: 0,
                require_dialnorm_alignment: false,
                expected_dialnorm_db: None,
                max_channel_balance_drift_db: CHANNEL_BALANCE_WARN_DB,
            },
            LoudnessStandard::SpotifyStreaming => Self {
                name: "Spotify 流媒体".to_string(),
                standard,
                target_integrated_lufs: -14.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                max_momentary_lufs: None,
                max_short_term_lufs: Some(-9.0),
                min_lra_lu: 2.0,
                max_lra_lu: 16.0,
                max_true_peak_overshoots: 0,
                require_dialnorm_alignment: false,
                expected_dialnorm_db: None,
                max_channel_balance_drift_db: CHANNEL_BALANCE_WARN_DB,
            },
            LoudnessStandard::AppleMusicStreaming => Self {
                name: "Apple Music 流媒体".to_string(),
                standard,
                target_integrated_lufs: -16.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                max_momentary_lufs: None,
                max_short_term_lufs: Some(-11.0),
                min_lra_lu: 3.0,
                max_lra_lu: 18.0,
                max_true_peak_overshoots: 0,
                require_dialnorm_alignment: false,
                expected_dialnorm_db: None,
                max_channel_balance_drift_db: CHANNEL_BALANCE_WARN_DB,
            },
            LoudnessStandard::YouTubeStreaming => Self {
                name: "YouTube 流媒体".to_string(),
                standard,
                target_integrated_lufs: -14.0,
                integrated_tolerance_lu: 1.5,
                max_true_peak_dbtp: -1.0,
                max_momentary_lufs: None,
                max_short_term_lufs: Some(-9.0),
                min_lra_lu: 2.0,
                max_lra_lu: 18.0,
                max_true_peak_overshoots: 0,
                require_dialnorm_alignment: false,
                expected_dialnorm_db: None,
                max_channel_balance_drift_db: CHANNEL_BALANCE_WARN_DB,
            },
            LoudnessStandard::TidalStreaming => Self {
                name: "TIDAL 流媒体".to_string(),
                standard,
                target_integrated_lufs: -14.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                max_momentary_lufs: None,
                max_short_term_lufs: Some(-9.0),
                min_lra_lu: 2.0,
                max_lra_lu: 16.0,
                max_true_peak_overshoots: 0,
                require_dialnorm_alignment: false,
                expected_dialnorm_db: None,
                max_channel_balance_drift_db: CHANNEL_BALANCE_WARN_DB,
            },
            LoudnessStandard::NetflixStreaming => Self {
                name: "Netflix 剧集对白锚点".to_string(),
                standard,
                target_integrated_lufs: -27.0,
                integrated_tolerance_lu: 2.0,
                max_true_peak_dbtp: -2.0,
                max_momentary_lufs: Some(-17.0),
                max_short_term_lufs: Some(-19.0),
                min_lra_lu: 4.0,
                max_lra_lu: 20.0,
                max_true_peak_overshoots: 0,
                require_dialnorm_alignment: true,
                expected_dialnorm_db: Some(-27.0),
                max_channel_balance_drift_db: CHANNEL_BALANCE_WARN_DB,
            },
            LoudnessStandard::PodcastStereo => Self {
                name: "立体声播客".to_string(),
                standard,
                target_integrated_lufs: -16.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                max_momentary_lufs: None,
                max_short_term_lufs: Some(-11.0),
                min_lra_lu: 2.0,
                max_lra_lu: 10.0,
                max_true_peak_overshoots: 0,
                require_dialnorm_alignment: false,
                expected_dialnorm_db: None,
                max_channel_balance_drift_db: CHANNEL_BALANCE_WARN_DB,
            },
            LoudnessStandard::PodcastMono => Self {
                name: "单声道播客".to_string(),
                standard,
                target_integrated_lufs: -19.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.5,
                max_momentary_lufs: None,
                max_short_term_lufs: Some(-14.0),
                min_lra_lu: 2.0,
                max_lra_lu: 10.0,
                max_true_peak_overshoots: 0,
                require_dialnorm_alignment: false,
                expected_dialnorm_db: None,
                max_channel_balance_drift_db: CHANNEL_BALANCE_WARN_DB,
            },
            LoudnessStandard::CinemaTrailer => Self {
                name: "影院预告片".to_string(),
                standard,
                target_integrated_lufs: -24.0,
                integrated_tolerance_lu: 1.5,
                max_true_peak_dbtp: -2.0,
                max_momentary_lufs: Some(-14.0),
                max_short_term_lufs: Some(-16.0),
                min_lra_lu: 6.0,
                max_lra_lu: 24.0,
                max_true_peak_overshoots: 0,
                require_dialnorm_alignment: false,
                expected_dialnorm_db: None,
                max_channel_balance_drift_db: CHANNEL_BALANCE_WARN_DB,
            },
            LoudnessStandard::Custom => Self {
                name: "自定义合规标准".to_string(),
                standard,
                target_integrated_lufs: -23.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                max_momentary_lufs: Some(-15.0),
                max_short_term_lufs: Some(-18.0),
                min_lra_lu: 4.0,
                max_lra_lu: 20.0,
                max_true_peak_overshoots: 0,
                require_dialnorm_alignment: false,
                expected_dialnorm_db: None,
                max_channel_balance_drift_db: CHANNEL_BALANCE_WARN_DB,
            },
        }
    }

    pub fn validate(&self) -> Result<(), LoudnessComplianceError> {
        ensure_finite(self.target_integrated_lufs, "target_integrated_lufs")?;
        ensure_finite(self.integrated_tolerance_lu, "integrated_tolerance_lu")?;
        ensure_finite(self.max_true_peak_dbtp, "max_true_peak_dbtp")?;
        ensure_finite(self.min_lra_lu, "min_lra_lu")?;
        ensure_finite(self.max_lra_lu, "max_lra_lu")?;
        ensure_finite(
            self.max_channel_balance_drift_db,
            "max_channel_balance_drift_db",
        )?;

        if !(-60.0..=-3.0).contains(&self.target_integrated_lufs) {
            return Err(LoudnessComplianceError::InvalidProfileParameter {
                name: "target_integrated_lufs".to_string(),
                value: self.target_integrated_lufs,
                reason: "目标综合响度必须在 [-60.0, -3.0] LUFS 区间内".to_string(),
            });
        }
        if !(0.0..=6.0).contains(&self.integrated_tolerance_lu) {
            return Err(LoudnessComplianceError::InvalidProfileParameter {
                name: "integrated_tolerance_lu".to_string(),
                value: self.integrated_tolerance_lu,
                reason: "响度容差必须在 [0.0, 6.0] LU 区间内".to_string(),
            });
        }
        if !(-12.0..=0.0).contains(&self.max_true_peak_dbtp) {
            return Err(LoudnessComplianceError::InvalidProfileParameter {
                name: "max_true_peak_dbtp".to_string(),
                value: self.max_true_peak_dbtp,
                reason: "真峰值上限必须在 [-12.0, 0.0] dBTP 区间内".to_string(),
            });
        }
        if self.min_lra_lu < 0.0 || self.max_lra_lu <= self.min_lra_lu || self.max_lra_lu > 40.0 {
            return Err(LoudnessComplianceError::InvalidProfileParameter {
                name: "lra_bounds".to_string(),
                value: self.max_lra_lu,
                reason: "响度范围上下限必须满足 0.0 <= min_lra < max_lra <= 40.0".to_string(),
            });
        }
        if let Some(m) = self.max_momentary_lufs {
            ensure_finite(m, "max_momentary_lufs")?;
            if m < self.target_integrated_lufs {
                return Err(LoudnessComplianceError::InvalidProfileParameter {
                    name: "max_momentary_lufs".to_string(),
                    value: m,
                    reason: "瞬时响度上限不能低于目标综合响度".to_string(),
                });
            }
        }
        if let Some(s) = self.max_short_term_lufs {
            ensure_finite(s, "max_short_term_lufs")?;
            if s < self.target_integrated_lufs {
                return Err(LoudnessComplianceError::InvalidProfileParameter {
                    name: "max_short_term_lufs".to_string(),
                    value: s,
                    reason: "短期响度上限不能低于目标综合响度".to_string(),
                });
            }
        }
        if let Some(dn) = self.expected_dialnorm_db {
            ensure_finite(dn, "expected_dialnorm_db")?;
            if !(-40.0..=-1.0).contains(&dn) {
                return Err(LoudnessComplianceError::InvalidProfileParameter {
                    name: "expected_dialnorm_db".to_string(),
                    value: dn,
                    reason: "Dialnorm 目标值必须在 [-40.0, -1.0] dB 区间内".to_string(),
                });
            }
        }
        if !(0.5..=24.0).contains(&self.max_channel_balance_drift_db) {
            return Err(LoudnessComplianceError::InvalidProfileParameter {
                name: "max_channel_balance_drift_db".to_string(),
                value: self.max_channel_balance_drift_db,
                reason: "声道平衡偏差门限必须在 [0.5, 24.0] dB 区间内".to_string(),
            });
        }
        Ok(())
    }

    pub fn effective_limiter_ceiling_dbtp(&self, guard_margin_db: f64) -> f64 {
        (self.max_true_peak_dbtp - guard_margin_db.max(0.0)).min(0.0)
    }

    pub fn integrated_lower_bound_lufs(&self) -> f64 {
        self.target_integrated_lufs - self.integrated_tolerance_lu
    }

    pub fn integrated_upper_bound_lufs(&self) -> f64 {
        self.target_integrated_lufs + self.integrated_tolerance_lu
    }
}

#[derive(Debug, Clone)]
pub struct ProfileRegistry {
    profiles: BTreeMap<String, ComplianceProfile>,
}

impl Default for ProfileRegistry {
    fn default() -> Self {
        Self::with_builtin_presets()
    }
}

impl ProfileRegistry {
    pub fn with_builtin_presets() -> Self {
        let mut profiles = BTreeMap::new();
        for std_kind in LoudnessStandard::all_builtin() {
            profiles.insert(
                std_kind.code_name().to_string(),
                ComplianceProfile::from_standard(std_kind),
            );
        }
        Self { profiles }
    }

    pub fn register(
        &mut self,
        key: impl Into<String>,
        profile: ComplianceProfile,
    ) -> Result<(), LoudnessComplianceError> {
        let key_str = key.into();
        profile.validate()?;
        if self.profiles.contains_key(&key_str) {
            return Err(LoudnessComplianceError::DuplicateProfileName { name: key_str });
        }
        self.profiles.insert(key_str, profile);
        Ok(())
    }

    pub fn get(&self, key: &str) -> Result<&ComplianceProfile, LoudnessComplianceError> {
        self.profiles
            .get(key)
            .ok_or_else(|| LoudnessComplianceError::UnknownProfilePreset {
                name: key.to_string(),
            })
    }

    pub fn list_keys(&self) -> Vec<String> {
        self.profiles.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.profiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
    }

    pub fn find_strictest_true_peak_ceiling(
        &self,
        keys: &[&str],
    ) -> Result<f64, LoudnessComplianceError> {
        let mut strictest = f64::INFINITY;
        for key in keys {
            let profile = self.get(key)?;
            if profile.max_true_peak_dbtp < strictest {
                strictest = profile.max_true_peak_dbtp;
            }
        }
        if !strictest.is_finite() {
            return Err(LoudnessComplianceError::UnknownProfilePreset {
                name: "空预设列表".to_string(),
            });
        }
        Ok(strictest)
    }
}

pub fn ensure_finite(value: f64, context: &str) -> Result<f64, LoudnessComplianceError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(LoudnessComplianceError::NonFiniteNumericValue {
            context: context.to_string(),
        })
    }
}

pub fn linear_to_dbfs(linear: f64) -> f64 {
    let magnitude = linear.abs();
    if magnitude <= MIN_LINEAR_AMPLITUDE {
        MIN_LOUDNESS_FLOOR_LUFS
    } else {
        20.0 * magnitude.log10()
    }
}

pub fn dbfs_to_linear(db: f64) -> f64 {
    if db <= MIN_LOUDNESS_FLOOR_LUFS {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

pub fn mean_square_to_lufs(mean_square: f64) -> f64 {
    if mean_square <= MIN_LINEAR_AMPLITUDE * MIN_LINEAR_AMPLITUDE {
        MIN_LOUDNESS_FLOOR_LUFS
    } else {
        (LUFS_OFFSET_DB + 10.0 * mean_square.log10()).max(MIN_LOUDNESS_FLOOR_LUFS)
    }
}

pub fn lufs_to_mean_square(lufs: f64) -> f64 {
    if lufs <= MIN_LOUDNESS_FLOOR_LUFS {
        0.0
    } else {
        10.0_f64.powf((lufs - LUFS_OFFSET_DB) / 10.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process_sample(&mut self, coeffs: &BiquadCoeffs, x: f64) -> f64 {
        let y = coeffs.b0 * x + self.z1;
        self.z1 = coeffs.b1 * x - coeffs.a1 * y + self.z2;
        self.z2 = coeffs.b2 * x - coeffs.a2 * y;
        y
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KWeightingFilter {
    sample_rate_hz: u32,
    stage1_shelf: BiquadCoeffs,
    stage2_hp: BiquadCoeffs,
    stage1_states: Vec<BiquadState>,
    stage2_states: Vec<BiquadState>,
}

impl KWeightingFilter {
    pub fn new(sample_rate_hz: u32, channel_count: usize) -> Result<Self, LoudnessComplianceError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(LoudnessComplianceError::InvalidSampleRate { sample_rate_hz });
        }
        if channel_count == 0 {
            return Err(LoudnessComplianceError::InvalidChannelLayout {
                reason: "声道数必须大于 0".to_string(),
            });
        }
        let (stage1_shelf, stage2_hp) = design_k_weighting_coeffs(sample_rate_hz);
        Ok(Self {
            sample_rate_hz,
            stage1_shelf,
            stage2_hp,
            stage1_states: vec![BiquadState::default(); channel_count],
            stage2_states: vec![BiquadState::default(); channel_count],
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn coeffs(&self) -> (BiquadCoeffs, BiquadCoeffs) {
        (self.stage1_shelf, self.stage2_hp)
    }

    pub fn reset(&mut self) {
        for state in &mut self.stage1_states {
            state.reset();
        }
        for state in &mut self.stage2_states {
            state.reset();
        }
    }

    pub fn process_sample(
        &mut self,
        channel_index: usize,
        sample: f64,
    ) -> Result<f64, LoudnessComplianceError> {
        ensure_finite(sample, "K加权输入采样")?;
        if channel_index >= self.stage1_states.len() {
            return Err(LoudnessComplianceError::InvalidChannelLayout {
                reason: format!(
                    "声道索引 {channel_index} 超出滤波器声道数 {}",
                    self.stage1_states.len()
                ),
            });
        }
        let s1 = self.stage1_states[channel_index].process_sample(&self.stage1_shelf, sample);
        let s2 = self.stage2_states[channel_index].process_sample(&self.stage2_hp, s1);
        ensure_finite(s2, "K加权输出采样")
    }
}

fn design_k_weighting_coeffs(sample_rate_hz: u32) -> (BiquadCoeffs, BiquadCoeffs) {
    if sample_rate_hz == DEFAULT_SAMPLE_RATE_HZ {
        let shelf = BiquadCoeffs {
            b0: 1.53512485958697,
            b1: -2.69169618940638,
            b2: 1.19839281085285,
            a1: -1.69065929318241,
            a2: 0.73248077421585,
        };
        let hp = BiquadCoeffs {
            b0: 1.0,
            b1: -2.0,
            b2: 1.0,
            a1: -1.99004745483398,
            a2: 0.99007225036621,
        };
        return (shelf, hp);
    }

    let fs = sample_rate_hz as f64;
    let f0_shelf = 1681.974450955533;
    let gain_db = 3.999843853973347;
    let q_shelf = 0.7071752369554196;
    let k_shelf = (PI * f0_shelf / fs).tan();
    let vh = 10.0_f64.powf(gain_db / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0_s = 1.0 + k_shelf / q_shelf + k_shelf * k_shelf;
    let shelf = BiquadCoeffs {
        b0: (vh + vb * k_shelf / q_shelf + k_shelf * k_shelf) / a0_s,
        b1: 2.0 * (k_shelf * k_shelf - vh) / a0_s,
        b2: (vh - vb * k_shelf / q_shelf + k_shelf * k_shelf) / a0_s,
        a1: 2.0 * (k_shelf * k_shelf - 1.0) / a0_s,
        a2: (1.0 - k_shelf / q_shelf + k_shelf * k_shelf) / a0_s,
    };

    let f0_hp = 38.13547087602444;
    let q_hp = 0.5003270373238773;
    let k_hp = (PI * f0_hp / fs).tan();
    let a0_h = 1.0 + k_hp / q_hp + k_hp * k_hp;
    let hp = BiquadCoeffs {
        b0: 1.0 / a0_h,
        b1: -2.0 / a0_h,
        b2: 1.0 / a0_h,
        a1: 2.0 * (k_hp * k_hp - 1.0) / a0_h,
        a2: (1.0 - k_hp / q_hp + k_hp * k_hp) / a0_h,
    };

    (shelf, hp)
}

#[derive(Debug, Clone)]
pub struct TruePeakEstimator {
    oversampling_factor: usize,
    phases: Vec<Vec<f64>>,
}

impl TruePeakEstimator {
    pub fn new(oversampling_factor: usize) -> Result<Self, LoudnessComplianceError> {
        if !matches!(oversampling_factor, 1 | 2 | 4 | 8) {
            return Err(LoudnessComplianceError::InvalidOversamplingFactor {
                factor: oversampling_factor,
            });
        }
        let mut phases = Vec::with_capacity(oversampling_factor);
        let tap_count = SINC_HALF_TAPS * 2;
        for p in 0..oversampling_factor {
            let frac = p as f64 / oversampling_factor as f64;
            let mut taps = Vec::with_capacity(tap_count);
            let mut sum = 0.0;
            for idx in 0..tap_count {
                let offset = idx as f64 - (SINC_HALF_TAPS - 1) as f64 - frac;
                let sinc = if offset.abs() < 1.0e-12 {
                    1.0
                } else {
                    (PI * offset).sin() / (PI * offset)
                };
                let win_pos = (idx as f64 + 0.5) / tap_count as f64;
                let hann = 0.5 * (1.0 - (2.0 * PI * win_pos).cos());
                let coeff = sinc * hann;
                taps.push(coeff);
                sum += coeff;
            }
            if sum.abs() > 1.0e-12 {
                for coeff in &mut taps {
                    *coeff /= sum;
                }
            }
            phases.push(taps);
        }
        Ok(Self {
            oversampling_factor,
            phases,
        })
    }

    pub fn oversampling_factor(&self) -> usize {
        self.oversampling_factor
    }

    pub fn estimate_peak_linear(&self, samples: &[f64]) -> Result<f64, LoudnessComplianceError> {
        if samples.is_empty() {
            return Ok(0.0);
        }
        let mut max_abs = 0.0_f64;
        for &s in samples {
            ensure_finite(s, "真峰值检测输入采样")?;
            let a = s.abs();
            if a > max_abs {
                max_abs = a;
            }
        }
        if self.oversampling_factor == 1 || samples.len() < 2 {
            return Ok(max_abs);
        }
        let len = samples.len();
        for base in 0..len {
            for taps in self.phases.iter().skip(1) {
                let mut acc = 0.0_f64;
                for (tap_idx, &coeff) in taps.iter().enumerate() {
                    let signed_idx =
                        base as isize + tap_idx as isize - (SINC_HALF_TAPS as isize - 1);
                    if signed_idx >= 0 && (signed_idx as usize) < len {
                        acc += samples[signed_idx as usize] * coeff;
                    }
                }
                let a = acc.abs();
                if a > max_abs {
                    max_abs = a;
                }
            }
        }
        Ok(max_abs)
    }

    pub fn estimate_peak_dbtp(&self, samples: &[f64]) -> Result<f64, LoudnessComplianceError> {
        Ok(linear_to_dbfs(self.estimate_peak_linear(samples)?))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessMeterConfig {
    pub sample_rate_hz: u32,
    pub layout: ChannelLayout,
    pub momentary_window_ms: u64,
    pub short_term_window_ms: u64,
    pub hop_ms: u64,
    pub oversampling_factor: usize,
    pub absolute_gate_lufs: f64,
    pub relative_gate_offset_lu: f64,
    pub lra_low_percentile: f64,
    pub lra_high_percentile: f64,
    pub max_blocks: usize,
}

impl Default for LoudnessMeterConfig {
    fn default() -> Self {
        Self::new_default(DEFAULT_SAMPLE_RATE_HZ, ChannelLayout::Stereo)
    }
}

impl LoudnessMeterConfig {
    pub fn new_default(sample_rate_hz: u32, layout: ChannelLayout) -> Self {
        Self {
            sample_rate_hz,
            layout,
            momentary_window_ms: DEFAULT_MOMENTARY_WINDOW_MS,
            short_term_window_ms: DEFAULT_SHORT_TERM_WINDOW_MS,
            hop_ms: DEFAULT_HOP_MS,
            oversampling_factor: DEFAULT_OVERSAMPLING_FACTOR,
            absolute_gate_lufs: ABSOLUTE_GATE_LUFS,
            relative_gate_offset_lu: RELATIVE_GATE_OFFSET_LU,
            lra_low_percentile: DEFAULT_LRA_LOW_PERCENTILE,
            lra_high_percentile: DEFAULT_LRA_HIGH_PERCENTILE,
            max_blocks: MAX_METER_BLOCKS,
        }
    }

    pub fn validate(&self) -> Result<(), LoudnessComplianceError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(LoudnessComplianceError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        self.layout.validate()?;
        if self.momentary_window_ms == 0 || self.momentary_window_ms > 5_000 {
            return Err(LoudnessComplianceError::InvalidTimingParameter {
                name: "momentary_window_ms".to_string(),
                value_ms: self.momentary_window_ms,
            });
        }
        if self.short_term_window_ms < self.momentary_window_ms
            || self.short_term_window_ms > 30_000
        {
            return Err(LoudnessComplianceError::InvalidTimingParameter {
                name: "short_term_window_ms".to_string(),
                value_ms: self.short_term_window_ms,
            });
        }
        if self.hop_ms == 0 || self.hop_ms > self.momentary_window_ms {
            return Err(LoudnessComplianceError::InvalidTimingParameter {
                name: "hop_ms".to_string(),
                value_ms: self.hop_ms,
            });
        }
        if !matches!(self.oversampling_factor, 1 | 2 | 4 | 8)
            || self.oversampling_factor > MAX_OVERSAMPLING_FACTOR
        {
            return Err(LoudnessComplianceError::InvalidOversamplingFactor {
                factor: self.oversampling_factor,
            });
        }
        ensure_finite(self.absolute_gate_lufs, "absolute_gate_lufs")?;
        ensure_finite(self.relative_gate_offset_lu, "relative_gate_offset_lu")?;
        if !(0.0..100.0).contains(&self.lra_low_percentile)
            || !(0.0..=100.0).contains(&self.lra_high_percentile)
            || self.lra_high_percentile <= self.lra_low_percentile
        {
            return Err(LoudnessComplianceError::InvalidPercentileRange {
                low: self.lra_low_percentile,
                high: self.lra_high_percentile,
            });
        }
        if self.max_blocks == 0 {
            return Err(LoudnessComplianceError::BlockBudgetExceeded {
                actual: 0,
                max_allowed: 0,
            });
        }
        Ok(())
    }

    pub fn ms_to_frames(&self, ms: u64) -> usize {
        ((self.sample_rate_hz as u128 * ms as u128) / 1000) as usize
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessBlock {
    pub timestamp_ms: u64,
    pub duration_ms: u64,
    pub momentary_lufs: f64,
    pub short_term_lufs: f64,
    pub block_energy: f64,
    pub true_peak_dbtp: f64,
    pub sample_peak_dbfs: f64,
    pub is_above_absolute_gate: bool,
    pub channel_energies: BTreeMap<ChannelRole, f64>,
}

#[derive(Debug, Clone, Default)]
pub struct LoudnessHistogram {
    bins: BTreeMap<i32, usize>,
    total_samples: usize,
}

impl LoudnessHistogram {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, lufs: f64) {
        if !lufs.is_finite() || lufs <= MIN_LOUDNESS_FLOOR_LUFS {
            return;
        }
        let bin = (lufs * HISTOGRAM_BINS_PER_LU).round() as i32;
        *self.bins.entry(bin).or_insert(0) += 1;
        self.total_samples += 1;
    }

    pub fn total_samples(&self) -> usize {
        self.total_samples
    }

    pub fn percentile(&self, p: f64) -> Option<f64> {
        if self.total_samples == 0 || !p.is_finite() {
            return None;
        }
        let clamped = p.clamp(0.0, 100.0);
        let target_rank = ((clamped / 100.0) * self.total_samples as f64).ceil() as usize;
        let target = target_rank.max(1).min(self.total_samples);
        let mut cumulative = 0usize;
        for (&bin, &count) in &self.bins {
            cumulative += count;
            if cumulative >= target {
                return Some(bin as f64 / HISTOGRAM_BINS_PER_LU);
            }
        }
        self.bins
            .keys()
            .next_back()
            .map(|&bin| bin as f64 / HISTOGRAM_BINS_PER_LU)
    }

    pub fn bins(&self) -> &BTreeMap<i32, usize> {
        &self.bins
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessMeasurement {
    pub integrated_lufs: f64,
    pub relative_gate_lufs: f64,
    pub momentary_max_lufs: f64,
    pub short_term_max_lufs: f64,
    pub loudness_range_lu: f64,
    pub lra_low_lufs: f64,
    pub lra_high_lufs: f64,
    pub true_peak_max_dbtp: f64,
    pub sample_peak_max_dbfs: f64,
    pub crest_factor_db: f64,
    pub plr_db: f64,
    pub psr_min_db: f64,
    pub total_duration_ms: u64,
    pub total_blocks: usize,
    pub gated_blocks: usize,
    pub channel_contributions_db: BTreeMap<ChannelRole, f64>,
    pub blocks: Vec<LoudnessBlock>,
}

impl LoudnessMeasurement {
    pub fn inter_sample_peak_delta_db(&self) -> f64 {
        (self.true_peak_max_dbtp - self.sample_peak_max_dbfs).max(0.0)
    }

    pub fn front_balance_drift_db(&self) -> Option<f64> {
        let left = self.channel_contributions_db.get(&ChannelRole::Left)?;
        let right = self.channel_contributions_db.get(&ChannelRole::Right)?;
        Some((left - right).abs())
    }
}

#[derive(Debug, Clone)]
pub struct LoudnessMeter {
    config: LoudnessMeterConfig,
    filter: KWeightingFilter,
    true_peak: TruePeakEstimator,
}

impl LoudnessMeter {
    pub fn new(config: LoudnessMeterConfig) -> Result<Self, LoudnessComplianceError> {
        config.validate()?;
        let channels = config.layout.channel_count();
        let filter = KWeightingFilter::new(config.sample_rate_hz, channels)?;
        let true_peak = TruePeakEstimator::new(config.oversampling_factor)?;
        Ok(Self {
            config,
            filter,
            true_peak,
        })
    }

    pub fn config(&self) -> &LoudnessMeterConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.filter.reset();
    }

    pub fn measure_interleaved(
        &mut self,
        samples: &[f64],
    ) -> Result<LoudnessMeasurement, LoudnessComplianceError> {
        if samples.is_empty() {
            return Err(LoudnessComplianceError::EmptyAudioBuffer);
        }
        let channels = self.config.layout.channel_count();
        if !samples.len().is_multiple_of(channels) {
            return Err(LoudnessComplianceError::InvalidInterleavedLength {
                length: samples.len(),
                channels,
            });
        }
        let frames = samples.len() / channels;
        let mut planar = vec![Vec::with_capacity(frames); channels];
        for frame_idx in 0..frames {
            let offset = frame_idx * channels;
            for ch in 0..channels {
                let s = samples[offset + ch];
                ensure_finite(s, "交错音频采样")?;
                planar[ch].push(s);
            }
        }
        self.measure_planar(&planar)
    }

    pub fn measure_planar(
        &mut self,
        channels: &[Vec<f64>],
    ) -> Result<LoudnessMeasurement, LoudnessComplianceError> {
        let roles = self.config.layout.roles();
        if channels.len() != roles.len() {
            return Err(LoudnessComplianceError::InvalidChannelLayout {
                reason: format!(
                    "输入声道数 {} 与布局声道数 {} 不一致",
                    channels.len(),
                    roles.len()
                ),
            });
        }
        let frame_count = channels[0].len();
        if frame_count == 0 {
            return Err(LoudnessComplianceError::EmptyAudioBuffer);
        }
        for (ch_idx, buf) in channels.iter().enumerate() {
            if buf.len() != frame_count {
                return Err(LoudnessComplianceError::MismatchedChannelSamples {
                    expected: frame_count,
                    actual: buf.len(),
                    channel_index: ch_idx,
                });
            }
        }

        self.filter.reset();
        let mut weighted_sq = vec![vec![0.0_f64; frame_count]; roles.len()];
        for (ch_idx, buf) in channels.iter().enumerate() {
            for (frame_idx, &sample) in buf.iter().enumerate() {
                let filtered = self.filter.process_sample(ch_idx, sample)?;
                weighted_sq[ch_idx][frame_idx] = filtered * filtered;
            }
        }

        let hop_frames = self.config.ms_to_frames(self.config.hop_ms).max(1);
        let momentary_frames = self
            .config
            .ms_to_frames(self.config.momentary_window_ms)
            .max(hop_frames);
        let short_term_frames = self
            .config
            .ms_to_frames(self.config.short_term_window_ms)
            .max(momentary_frames);

        let mut blocks = Vec::new();
        let mut start = 0usize;
        while start < frame_count {
            if blocks.len() >= self.config.max_blocks {
                return Err(LoudnessComplianceError::BlockBudgetExceeded {
                    actual: blocks.len() + 1,
                    max_allowed: self.config.max_blocks,
                });
            }
            let block_end = (start + hop_frames).min(frame_count);
            let mom_end = (start + momentary_frames).min(frame_count);
            let st_end = (start + short_term_frames).min(frame_count);

            let mut block_energy = 0.0_f64;
            let mut st_energy = 0.0_f64;
            let mut channel_energies = BTreeMap::new();
            let mut sample_peak = 0.0_f64;
            let mut true_peak_lin = 0.0_f64;

            for (ch_idx, &role) in roles.iter().enumerate() {
                let weight = role.bs1770_weight();
                let mom_len = (mom_end - start).max(1) as f64;
                let st_len = (st_end - start).max(1) as f64;
                let ch_mom_ms: f64 =
                    weighted_sq[ch_idx][start..mom_end].iter().sum::<f64>() / mom_len;
                let ch_st_ms: f64 = weighted_sq[ch_idx][start..st_end].iter().sum::<f64>() / st_len;
                block_energy += weight * ch_mom_ms;
                st_energy += weight * ch_st_ms;

                let ch_hop_len = (block_end - start).max(1) as f64;
                let ch_hop_ms: f64 =
                    weighted_sq[ch_idx][start..block_end].iter().sum::<f64>() / ch_hop_len;
                channel_energies.insert(role, ch_hop_ms);

                let slice = &channels[ch_idx][start..block_end];
                for &s in slice {
                    let a = s.abs();
                    if a > sample_peak {
                        sample_peak = a;
                    }
                }
                let ch_tp = self.true_peak.estimate_peak_linear(slice)?;
                if ch_tp > true_peak_lin {
                    true_peak_lin = ch_tp;
                }
            }

            let momentary_lufs = mean_square_to_lufs(block_energy);
            let short_term_lufs = mean_square_to_lufs(st_energy);
            let timestamp_ms = ((start as u128 * 1000) / self.config.sample_rate_hz as u128) as u64;
            let duration_ms = (((block_end - start) as u128 * 1000)
                / self.config.sample_rate_hz as u128)
                .max(1) as u64;

            blocks.push(LoudnessBlock {
                timestamp_ms,
                duration_ms,
                momentary_lufs,
                short_term_lufs,
                block_energy,
                true_peak_dbtp: linear_to_dbfs(true_peak_lin),
                sample_peak_dbfs: linear_to_dbfs(sample_peak),
                is_above_absolute_gate: momentary_lufs > self.config.absolute_gate_lufs,
                channel_energies,
            });

            start = block_end;
        }

        aggregate_blocks(&self.config, blocks)
    }

    pub fn measure_from_blocks(
        config: &LoudnessMeterConfig,
        blocks: Vec<LoudnessBlock>,
    ) -> Result<LoudnessMeasurement, LoudnessComplianceError> {
        config.validate()?;
        aggregate_blocks(config, blocks)
    }
}

fn aggregate_blocks(
    config: &LoudnessMeterConfig,
    blocks: Vec<LoudnessBlock>,
) -> Result<LoudnessMeasurement, LoudnessComplianceError> {
    if blocks.is_empty() {
        return Err(LoudnessComplianceError::EmptyBlockSeries);
    }

    let mut abs_gated_energies = Vec::new();
    let mut momentary_max_lufs = MIN_LOUDNESS_FLOOR_LUFS;
    let mut short_term_max_lufs = MIN_LOUDNESS_FLOOR_LUFS;
    let mut true_peak_max_dbtp = MIN_LOUDNESS_FLOOR_LUFS;
    let mut sample_peak_max_dbfs = MIN_LOUDNESS_FLOOR_LUFS;
    let mut psr_min_db = f64::INFINITY;
    let mut total_energy_sum = 0.0_f64;
    let mut channel_energy_totals: BTreeMap<ChannelRole, f64> = BTreeMap::new();
    let mut lra_st_lufs = Vec::new();

    for block in &blocks {
        ensure_finite(block.momentary_lufs, "block.momentary_lufs")?;
        ensure_finite(block.short_term_lufs, "block.short_term_lufs")?;
        ensure_finite(block.block_energy, "block.block_energy")?;
        ensure_finite(block.true_peak_dbtp, "block.true_peak_dbtp")?;
        ensure_finite(block.sample_peak_dbfs, "block.sample_peak_dbfs")?;

        if block.momentary_lufs > momentary_max_lufs {
            momentary_max_lufs = block.momentary_lufs;
        }
        if block.short_term_lufs > short_term_max_lufs {
            short_term_max_lufs = block.short_term_lufs;
        }
        if block.true_peak_dbtp > true_peak_max_dbtp {
            true_peak_max_dbtp = block.true_peak_dbtp;
        }
        if block.sample_peak_dbfs > sample_peak_max_dbfs {
            sample_peak_max_dbfs = block.sample_peak_dbfs;
        }
        if block.short_term_lufs > config.absolute_gate_lufs {
            let psr = block.true_peak_dbtp - block.short_term_lufs;
            if psr < psr_min_db {
                psr_min_db = psr;
            }
            lra_st_lufs.push(block.short_term_lufs);
        }
        if block.block_energy > 0.0 && block.momentary_lufs > config.absolute_gate_lufs {
            abs_gated_energies.push(block.block_energy);
        }
        total_energy_sum += block.block_energy.max(0.0);
        for (&role, &energy) in &block.channel_energies {
            *channel_energy_totals.entry(role).or_insert(0.0) += energy.max(0.0);
        }
    }

    let (integrated_lufs, relative_gate_lufs, gated_blocks) = if abs_gated_energies.is_empty() {
        (MIN_LOUDNESS_FLOOR_LUFS, config.absolute_gate_lufs, 0usize)
    } else {
        let abs_mean = abs_gated_energies.iter().sum::<f64>() / abs_gated_energies.len() as f64;
        let abs_mean_lufs = mean_square_to_lufs(abs_mean);
        let rel_gate = abs_mean_lufs + config.relative_gate_offset_lu;
        let rel_energies: Vec<f64> = abs_gated_energies
            .into_iter()
            .filter(|&e| mean_square_to_lufs(e) >= rel_gate)
            .collect();
        if rel_energies.is_empty() {
            (abs_mean_lufs, rel_gate, 0usize)
        } else {
            let rel_mean = rel_energies.iter().sum::<f64>() / rel_energies.len() as f64;
            (mean_square_to_lufs(rel_mean), rel_gate, rel_energies.len())
        }
    };

    let (lra_low_lufs, lra_high_lufs, loudness_range_lu) = if lra_st_lufs.is_empty() {
        (MIN_LOUDNESS_FLOOR_LUFS, MIN_LOUDNESS_FLOOR_LUFS, 0.0)
    } else {
        let st_mean_energy = lra_st_lufs
            .iter()
            .map(|&l| lufs_to_mean_square(l))
            .sum::<f64>()
            / lra_st_lufs.len() as f64;
        let lra_rel_gate = mean_square_to_lufs(st_mean_energy) + LRA_RELATIVE_GATE_OFFSET_LU;
        let mut hist = LoudnessHistogram::new();
        for &l in &lra_st_lufs {
            if l >= lra_rel_gate {
                hist.record(l);
            }
        }
        let low = hist
            .percentile(config.lra_low_percentile)
            .unwrap_or(MIN_LOUDNESS_FLOOR_LUFS);
        let high = hist.percentile(config.lra_high_percentile).unwrap_or(low);
        (low, high, (high - low).max(0.0))
    };

    let rms_db = mean_square_to_lufs(total_energy_sum / blocks.len() as f64);
    let crest_factor_db = (sample_peak_max_dbfs - rms_db).max(0.0);
    let plr_db = (true_peak_max_dbtp - integrated_lufs).max(0.0);
    let final_psr = if psr_min_db.is_finite() {
        psr_min_db
    } else {
        0.0
    };

    let mut channel_contributions_db = BTreeMap::new();
    for (role, total_e) in channel_energy_totals {
        let mean_e = total_e / blocks.len() as f64;
        channel_contributions_db.insert(role, mean_square_to_lufs(mean_e));
    }

    let last = blocks
        .last()
        .map(|b| b.timestamp_ms + b.duration_ms)
        .unwrap_or(0);
    let total_blocks = blocks.len();

    Ok(LoudnessMeasurement {
        integrated_lufs,
        relative_gate_lufs,
        momentary_max_lufs,
        short_term_max_lufs,
        loudness_range_lu,
        lra_low_lufs,
        lra_high_lufs,
        true_peak_max_dbtp,
        sample_peak_max_dbfs,
        crest_factor_db,
        plr_db,
        psr_min_db: final_psr,
        total_duration_ms: last,
        total_blocks,
        gated_blocks,
        channel_contributions_db,
        blocks,
    })
}

#[derive(Debug, Clone)]
pub struct LoudnessStreamMeter {
    config: LoudnessMeterConfig,
    accumulated: Vec<Vec<f64>>,
}

impl LoudnessStreamMeter {
    pub fn new(config: LoudnessMeterConfig) -> Result<Self, LoudnessComplianceError> {
        config.validate()?;
        let channels = config.layout.channel_count();
        Ok(Self {
            config,
            accumulated: vec![Vec::new(); channels],
        })
    }

    pub fn push_frame(&mut self, frame: &[f64]) -> Result<(), LoudnessComplianceError> {
        if frame.len() != self.accumulated.len() {
            return Err(LoudnessComplianceError::InvalidChannelLayout {
                reason: format!(
                    "输入帧声道数 {} 与目标声道数 {} 不符",
                    frame.len(),
                    self.accumulated.len()
                ),
            });
        }
        for (idx, &sample) in frame.iter().enumerate() {
            ensure_finite(sample, "流式采样输入")?;
            self.accumulated[idx].push(sample);
        }
        Ok(())
    }

    pub fn buffered_frames(&self) -> usize {
        self.accumulated.first().map(|c| c.len()).unwrap_or(0)
    }

    pub fn reset(&mut self) {
        for ch in &mut self.accumulated {
            ch.clear();
        }
    }

    pub fn finalize(&self) -> Result<LoudnessMeasurement, LoudnessComplianceError> {
        let mut meter = LoudnessMeter::new(self.config.clone())?;
        meter.measure_planar(&self.accumulated)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ViolationKind {
    IntegratedTooLoud,
    IntegratedTooQuiet,
    TruePeakExceeded,
    MomentaryExceeded,
    ShortTermExceeded,
    LoudnessRangeTooWide,
    LoudnessRangeTooNarrow,
    ChannelBalanceDrift,
    InvalidDialnormOffset,
    ExcessiveInterSamplePeaks,
}

impl ViolationKind {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::IntegratedTooLoud => "综合响度超标(偏响)",
            Self::IntegratedTooQuiet => "综合响度偏低(偏轻)",
            Self::TruePeakExceeded => "真峰值超出上限",
            Self::MomentaryExceeded => "瞬时响度超标",
            Self::ShortTermExceeded => "短期响度超标",
            Self::LoudnessRangeTooWide => "响度范围(LRA)过宽",
            Self::LoudnessRangeTooNarrow => "响度范围(LRA)过窄",
            Self::ChannelBalanceDrift => "左右声道平衡偏移",
            Self::InvalidDialnormOffset => "Dialnorm 锚点偏差",
            Self::ExcessiveInterSamplePeaks => "采样间峰值畸变显著",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ViolationSeverity {
    Advisory,
    Warning,
    Critical,
}

impl ViolationSeverity {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Advisory => "建议",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceViolation {
    pub id: String,
    pub kind: ViolationKind,
    pub severity: ViolationSeverity,
    pub start_ms: u64,
    pub end_ms: u64,
    pub duration_ms: u64,
    pub measured_value: f64,
    pub threshold_value: f64,
    pub delta_value: f64,
    pub affected_channels: BTreeSet<ChannelRole>,
    pub message_zh: String,
    pub remediation_zh: String,
}

#[derive(Debug, Clone)]
struct RawBreach {
    kind: ViolationKind,
    severity: ViolationSeverity,
    start_ms: u64,
    end_ms: u64,
    measured_value: f64,
    threshold_value: f64,
    affected_channels: BTreeSet<ChannelRole>,
    remediation_zh: String,
}

fn merge_breaches(
    mut raw: Vec<RawBreach>,
    merge_gap_ms: u64,
    next_id: &mut usize,
) -> Vec<ComplianceViolation> {
    raw.sort_by_key(|b| (b.kind, b.start_ms, b.end_ms));
    let mut merged: Vec<ComplianceViolation> = Vec::new();
    for item in raw {
        if let Some(last) = merged.last_mut()
            && last.kind == item.kind
            && item.start_ms <= last.end_ms.saturating_add(merge_gap_ms)
        {
            if item.end_ms > last.end_ms {
                last.end_ms = item.end_ms;
            }
            last.duration_ms = last.end_ms.saturating_sub(last.start_ms);
            if item.measured_value > last.measured_value {
                last.measured_value = item.measured_value;
                last.delta_value = last.measured_value - last.threshold_value;
            }
            if item.severity > last.severity {
                last.severity = item.severity;
            }
            for ch in item.affected_channels {
                last.affected_channels.insert(ch);
            }
            last.message_zh = format!(
                "{}：区间 {} 至 {} 峰值 {:.2}（门限 {:.2}，超出 {:+.2}）",
                last.kind.display_name_zh(),
                format_timecode_ms(last.start_ms),
                format_timecode_ms(last.end_ms),
                last.measured_value,
                last.threshold_value,
                last.delta_value
            );
            continue;
        }
        *next_id += 1;
        let id = format!("V{:04}", *next_id);
        let duration_ms = item.end_ms.saturating_sub(item.start_ms);
        let delta_value = item.measured_value - item.threshold_value;
        let message_zh = format!(
            "{}：区间 {} 至 {} 峰值 {:.2}（门限 {:.2}，超出 {:+.2}）",
            item.kind.display_name_zh(),
            format_timecode_ms(item.start_ms),
            format_timecode_ms(item.end_ms),
            item.measured_value,
            item.threshold_value,
            delta_value
        );
        merged.push(ComplianceViolation {
            id,
            kind: item.kind,
            severity: item.severity,
            start_ms: item.start_ms,
            end_ms: item.end_ms,
            duration_ms,
            measured_value: item.measured_value,
            threshold_value: item.threshold_value,
            delta_value,
            affected_channels: item.affected_channels,
            message_zh,
            remediation_zh: item.remediation_zh,
        });
    }
    merged
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComplianceVerdict {
    Compliant,
    CompliantWithWarnings,
    NonCompliant,
}

impl ComplianceVerdict {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Compliant => "合规通过",
            Self::CompliantWithWarnings => "基本合规（含警告）",
            Self::NonCompliant => "不合规（需整改）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GainAdjustmentMode {
    NoAdjustmentRequired,
    LinearGainOnly,
    GainWithTruePeakLimiter,
    TwoPassDynamicNormalize,
}

impl GainAdjustmentMode {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::NoAdjustmentRequired => "无需增益调整",
            Self::LinearGainOnly => "纯线性增益归一",
            Self::GainWithTruePeakLimiter => "线性增益叠加真峰值限幅",
            Self::TwoPassDynamicNormalize => "双遍动态响度归一",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NormalizationAdvice {
    pub mode: GainAdjustmentMode,
    pub recommended_gain_db: f64,
    pub predicted_integrated_lufs: f64,
    pub predicted_true_peak_dbtp: f64,
    pub headroom_after_gain_db: f64,
    pub required_limiter_reduction_db: f64,
    pub estimated_lra_impact_lu: f64,
    pub target_dialnorm_db: Option<f64>,
    pub safe_for_single_pass: bool,
    pub notes_zh: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimiterTopology {
    BrickwallTruePeak,
    LookaheadDualStage,
    SoftClipSafety,
    BroadcastMultibandSafety,
}

impl LimiterTopology {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::BrickwallTruePeak => "砖墙真峰值限幅器",
            Self::LookaheadDualStage => "前瞻双级真峰值限幅器",
            Self::SoftClipSafety => "软削波安全限幅器",
            Self::BroadcastMultibandSafety => "广电多频段安全限幅器",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportLimiterSpec {
    pub topology: LimiterTopology,
    pub ceiling_dbtp: f64,
    pub lookahead_ms: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub hold_ms: f64,
    pub oversampling_factor: usize,
    pub auto_makeup_disabled: bool,
    pub max_allowed_gr_db: f64,
    pub stereo_link_percent: f64,
    pub isp_guard_margin_db: f64,
    pub dither_recommended: bool,
    pub target_bit_depth: u16,
}

impl ExportLimiterSpec {
    pub fn validate(&self) -> Result<(), LoudnessComplianceError> {
        ensure_finite(self.ceiling_dbtp, "ceiling_dbtp")?;
        ensure_finite(self.lookahead_ms, "lookahead_ms")?;
        ensure_finite(self.attack_ms, "attack_ms")?;
        ensure_finite(self.release_ms, "release_ms")?;
        ensure_finite(self.hold_ms, "hold_ms")?;
        ensure_finite(self.max_allowed_gr_db, "max_allowed_gr_db")?;
        ensure_finite(self.stereo_link_percent, "stereo_link_percent")?;
        ensure_finite(self.isp_guard_margin_db, "isp_guard_margin_db")?;

        if !(-12.0..=0.0).contains(&self.ceiling_dbtp) {
            return Err(LoudnessComplianceError::InvalidLimiterParameter {
                name: "ceiling_dbtp".to_string(),
                value: self.ceiling_dbtp,
                reason: "上限门限必须在 [-12.0, 0.0] dBTP 区间内".to_string(),
            });
        }
        if !(0.0..=20.0).contains(&self.lookahead_ms) {
            return Err(LoudnessComplianceError::InvalidLimiterParameter {
                name: "lookahead_ms".to_string(),
                value: self.lookahead_ms,
                reason: "前瞻时间必须在 [0.0, 20.0] ms 区间内".to_string(),
            });
        }
        if !(0.0..=50.0).contains(&self.attack_ms) {
            return Err(LoudnessComplianceError::InvalidLimiterParameter {
                name: "attack_ms".to_string(),
                value: self.attack_ms,
                reason: "启动时间必须在 [0.0, 50.0] ms 区间内".to_string(),
            });
        }
        if !(10.0..=2000.0).contains(&self.release_ms) {
            return Err(LoudnessComplianceError::InvalidLimiterParameter {
                name: "release_ms".to_string(),
                value: self.release_ms,
                reason: "释放时间必须在 [10.0, 2000.0] ms 区间内".to_string(),
            });
        }
        if !(0.0..=200.0).contains(&self.hold_ms) {
            return Err(LoudnessComplianceError::InvalidLimiterParameter {
                name: "hold_ms".to_string(),
                value: self.hold_ms,
                reason: "保持时间必须在 [0.0, 200.0] ms 区间内".to_string(),
            });
        }
        if !matches!(self.oversampling_factor, 1 | 2 | 4 | 8) {
            return Err(LoudnessComplianceError::InvalidOversamplingFactor {
                factor: self.oversampling_factor,
            });
        }
        if !(0.0..=100.0).contains(&self.stereo_link_percent) {
            return Err(LoudnessComplianceError::InvalidLimiterParameter {
                name: "stereo_link_percent".to_string(),
                value: self.stereo_link_percent,
                reason: "立体声联动比例必须在 [0.0, 100.0]% 区间内".to_string(),
            });
        }
        if !matches!(self.target_bit_depth, 16 | 24 | 32) {
            return Err(LoudnessComplianceError::UnsupportedBitDepth {
                bit_depth: self.target_bit_depth,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LimiterComplianceCheck {
    pub is_compliant: bool,
    pub issues_zh: Vec<String>,
}

pub fn validate_limiter_against_profile(
    spec: &ExportLimiterSpec,
    profile: &ComplianceProfile,
    advice: &NormalizationAdvice,
) -> Result<LimiterComplianceCheck, LoudnessComplianceError> {
    spec.validate()?;
    profile.validate()?;
    let mut issues = Vec::new();
    if spec.ceiling_dbtp > profile.max_true_peak_dbtp {
        issues.push(format!(
            "限幅器上限 {:.2} dBTP 高于标准允许的 {:.2} dBTP",
            spec.ceiling_dbtp, profile.max_true_peak_dbtp
        ));
    }
    if !spec.auto_makeup_disabled {
        issues.push("导出限幅阶段必须关闭自动补偿增益（Auto Makeup）".to_string());
    }
    if spec.oversampling_factor < 4 {
        issues.push("广电与流媒体真峰值安全限幅建议至少使用 4 倍过采样".to_string());
    }
    if advice.required_limiter_reduction_db > spec.max_allowed_gr_db {
        issues.push(format!(
            "预计峰值衰减 {:.2} dB 超出限幅器允许上限 {:.2} dB，建议先做动态压缩或分轨控制",
            advice.required_limiter_reduction_db, spec.max_allowed_gr_db
        ));
    }
    Ok(LimiterComplianceCheck {
        is_compliant: issues.is_empty(),
        issues_zh: issues,
    })
}

pub fn build_normalization_advice(
    profile: &ComplianceProfile,
    measurement: &LoudnessMeasurement,
) -> Result<NormalizationAdvice, LoudnessComplianceError> {
    profile.validate()?;
    ensure_finite(measurement.integrated_lufs, "measurement.integrated_lufs")?;
    ensure_finite(
        measurement.true_peak_max_dbtp,
        "measurement.true_peak_max_dbtp",
    )?;

    let mut notes = Vec::new();
    if measurement.integrated_lufs <= MIN_LOUDNESS_FLOOR_LUFS {
        notes.push("输入音频接近静音，不建议执行自动增益提升".to_string());
        return Ok(NormalizationAdvice {
            mode: GainAdjustmentMode::NoAdjustmentRequired,
            recommended_gain_db: 0.0,
            predicted_integrated_lufs: measurement.integrated_lufs,
            predicted_true_peak_dbtp: measurement.true_peak_max_dbtp,
            headroom_after_gain_db: profile.max_true_peak_dbtp - measurement.true_peak_max_dbtp,
            required_limiter_reduction_db: 0.0,
            estimated_lra_impact_lu: 0.0,
            target_dialnorm_db: profile.expected_dialnorm_db,
            safe_for_single_pass: true,
            notes_zh: notes,
        });
    }

    let gain_db = (profile.target_integrated_lufs - measurement.integrated_lufs).clamp(-40.0, 24.0);
    let predicted_tp = measurement.true_peak_max_dbtp + gain_db;
    let safe_ceiling = profile.effective_limiter_ceiling_dbtp(DEFAULT_ISP_GUARD_MARGIN_DB);
    let headroom = safe_ceiling - predicted_tp;
    let required_gr = (predicted_tp - safe_ceiling).max(0.0);

    let (mode, safe_for_single_pass, estimated_lra_impact) =
        if gain_db.abs() <= profile.integrated_tolerance_lu && required_gr <= 0.01 {
            notes.push("当前响度与真峰值已处于目标容差范围内，可直接导出".to_string());
            (GainAdjustmentMode::NoAdjustmentRequired, true, 0.0)
        } else if required_gr <= 0.01 {
            notes.push("线性增益调整后真峰值仍有充足余量，无需启用限幅器".to_string());
            (GainAdjustmentMode::LinearGainOnly, true, 0.0)
        } else if required_gr <= MAX_SINGLE_PASS_LIMITER_GR_DB {
            notes.push(format!(
                "线性增益 {:+.2} dB 后将触发约 {:.2} dB 真峰值限幅衰减，可单遍安全导出",
                gain_db, required_gr
            ));
            (
                GainAdjustmentMode::GainWithTruePeakLimiter,
                true,
                -(required_gr * 0.35),
            )
        } else {
            notes.push(format!(
            "所需真峰值衰减达 {:.2} dB（超过 {:.1} dB 单遍安全阈值），建议采用双遍动态归一或预压缩",
            required_gr, MAX_SINGLE_PASS_LIMITER_GR_DB
        ));
            (
                GainAdjustmentMode::TwoPassDynamicNormalize,
                false,
                -(required_gr * 0.6),
            )
        };

    if let Some(dn) = profile.expected_dialnorm_db {
        notes.push(format!("建议导出元数据 Dialnorm 设为 {dn:.1} dB"));
    }

    Ok(NormalizationAdvice {
        mode,
        recommended_gain_db: gain_db,
        predicted_integrated_lufs: measurement.integrated_lufs + gain_db,
        predicted_true_peak_dbtp: predicted_tp.min(safe_ceiling),
        headroom_after_gain_db: headroom,
        required_limiter_reduction_db: required_gr,
        estimated_lra_impact_lu: estimated_lra_impact,
        target_dialnorm_db: profile.expected_dialnorm_db,
        safe_for_single_pass,
        notes_zh: notes,
    })
}

pub fn build_export_limiter_spec(
    profile: &ComplianceProfile,
    advice: &NormalizationAdvice,
) -> Result<ExportLimiterSpec, LoudnessComplianceError> {
    profile.validate()?;
    let guard_margin = match profile.standard {
        LoudnessStandard::AtscA85Broadcast | LoudnessStandard::NetflixStreaming => 0.2,
        _ => DEFAULT_ISP_GUARD_MARGIN_DB,
    };
    let ceiling_dbtp = profile.effective_limiter_ceiling_dbtp(guard_margin);
    let (topology, lookahead_ms, attack_ms, release_ms, hold_ms, oversampling_factor) =
        match advice.mode {
            GainAdjustmentMode::NoAdjustmentRequired | GainAdjustmentMode::LinearGainOnly => {
                (LimiterTopology::BrickwallTruePeak, 1.5, 0.2, 80.0, 2.0, 4)
            }
            GainAdjustmentMode::GainWithTruePeakLimiter => {
                (LimiterTopology::LookaheadDualStage, 3.0, 0.1, 120.0, 5.0, 4)
            }
            GainAdjustmentMode::TwoPassDynamicNormalize => (
                LimiterTopology::BroadcastMultibandSafety,
                5.0,
                0.1,
                220.0,
                10.0,
                8,
            ),
        };

    let spec = ExportLimiterSpec {
        topology,
        ceiling_dbtp,
        lookahead_ms,
        attack_ms,
        release_ms,
        hold_ms,
        oversampling_factor,
        auto_makeup_disabled: true,
        max_allowed_gr_db: MAX_SINGLE_PASS_LIMITER_GR_DB,
        stereo_link_percent: 100.0,
        isp_guard_margin_db: guard_margin,
        dither_recommended: DEFAULT_TARGET_BIT_DEPTH <= 24,
        target_bit_depth: DEFAULT_TARGET_BIT_DEPTH,
    };
    spec.validate()?;
    Ok(spec)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceAuditReport {
    pub profile_name: String,
    pub standard: LoudnessStandard,
    pub verdict: ComplianceVerdict,
    pub integrated_lufs: f64,
    pub target_integrated_lufs: f64,
    pub integrated_delta_lu: f64,
    pub true_peak_max_dbtp: f64,
    pub max_true_peak_dbtp: f64,
    pub loudness_range_lu: f64,
    pub violations: Vec<ComplianceViolation>,
    pub violation_counts_by_kind: BTreeMap<ViolationKind, usize>,
    pub violation_counts_by_severity: BTreeMap<ViolationSeverity, usize>,
    pub passed_checks: Vec<String>,
    pub failed_checks: Vec<String>,
    pub normalization_advice: NormalizationAdvice,
    pub export_limiter_spec: ExportLimiterSpec,
    pub delivery_score: f64,
    pub summary_zh: String,
}

pub fn audit_measurement(
    profile: &ComplianceProfile,
    measurement: &LoudnessMeasurement,
    merge_gap_ms: u64,
) -> Result<ComplianceAuditReport, LoudnessComplianceError> {
    profile.validate()?;
    let mut violations = Vec::new();
    let mut passed_checks = Vec::new();
    let mut failed_checks = Vec::new();
    let mut next_id = 0usize;
    let total_end = measurement.total_duration_ms;

    let integrated_delta = measurement.integrated_lufs - profile.target_integrated_lufs;
    if integrated_delta.abs() <= profile.integrated_tolerance_lu {
        passed_checks.push(format!(
            "综合响度 {:.2} LUFS 位于目标 {:.2} ± {:.2} LUFS 范围内",
            measurement.integrated_lufs,
            profile.target_integrated_lufs,
            profile.integrated_tolerance_lu
        ));
    } else if integrated_delta > 0.0 {
        next_id += 1;
        let threshold = profile.integrated_upper_bound_lufs();
        failed_checks.push(format!(
            "综合响度 {:.2} LUFS 高于上限 {:.2} LUFS",
            measurement.integrated_lufs, threshold
        ));
        violations.push(ComplianceViolation {
            id: format!("V{next_id:04}"),
            kind: ViolationKind::IntegratedTooLoud,
            severity: ViolationSeverity::Critical,
            start_ms: 0,
            end_ms: total_end,
            duration_ms: total_end,
            measured_value: measurement.integrated_lufs,
            threshold_value: threshold,
            delta_value: measurement.integrated_lufs - threshold,
            affected_channels: BTreeSet::new(),
            message_zh: format!(
                "综合响度偏高：{:.2} LUFS，超出上限 {:.2} LUFS（{:+.2} LU）",
                measurement.integrated_lufs,
                threshold,
                measurement.integrated_lufs - threshold
            ),
            remediation_zh: format!(
                "建议整体衰减 {:.2} dB 后重新进行响度校验",
                measurement.integrated_lufs - profile.target_integrated_lufs
            ),
        });
    } else {
        next_id += 1;
        let threshold = profile.integrated_lower_bound_lufs();
        failed_checks.push(format!(
            "综合响度 {:.2} LUFS 低于下限 {:.2} LUFS",
            measurement.integrated_lufs, threshold
        ));
        violations.push(ComplianceViolation {
            id: format!("V{next_id:04}"),
            kind: ViolationKind::IntegratedTooQuiet,
            severity: ViolationSeverity::Warning,
            start_ms: 0,
            end_ms: total_end,
            duration_ms: total_end,
            measured_value: measurement.integrated_lufs,
            threshold_value: threshold,
            delta_value: measurement.integrated_lufs - threshold,
            affected_channels: BTreeSet::new(),
            message_zh: format!(
                "综合响度偏低：{:.2} LUFS，低于下限 {:.2} LUFS（{:+.2} LU）",
                measurement.integrated_lufs,
                threshold,
                measurement.integrated_lufs - threshold
            ),
            remediation_zh: format!(
                "建议整体提升 {:.2} dB 并搭配真峰值安全限幅器",
                profile.target_integrated_lufs - measurement.integrated_lufs
            ),
        });
    }

    if measurement.loudness_range_lu > profile.max_lra_lu {
        next_id += 1;
        failed_checks.push(format!(
            "响度范围 LRA {:.2} LU 超出上限 {:.2} LU",
            measurement.loudness_range_lu, profile.max_lra_lu
        ));
        violations.push(ComplianceViolation {
            id: format!("V{next_id:04}"),
            kind: ViolationKind::LoudnessRangeTooWide,
            severity: ViolationSeverity::Warning,
            start_ms: 0,
            end_ms: total_end,
            duration_ms: total_end,
            measured_value: measurement.loudness_range_lu,
            threshold_value: profile.max_lra_lu,
            delta_value: measurement.loudness_range_lu - profile.max_lra_lu,
            affected_channels: BTreeSet::new(),
            message_zh: format!(
                "响度范围过宽：{:.2} LU（上限 {:.2} LU）",
                measurement.loudness_range_lu, profile.max_lra_lu
            ),
            remediation_zh: "建议对低电平段落适当推高或引入轻度母带总线压缩".to_string(),
        });
    } else if measurement.loudness_range_lu < profile.min_lra_lu {
        next_id += 1;
        violations.push(ComplianceViolation {
            id: format!("V{next_id:04}"),
            kind: ViolationKind::LoudnessRangeTooNarrow,
            severity: ViolationSeverity::Advisory,
            start_ms: 0,
            end_ms: total_end,
            duration_ms: total_end,
            measured_value: measurement.loudness_range_lu,
            threshold_value: profile.min_lra_lu,
            delta_value: measurement.loudness_range_lu - profile.min_lra_lu,
            affected_channels: BTreeSet::new(),
            message_zh: format!(
                "响度范围偏窄：{:.2} LU（参考下限 {:.2} LU）",
                measurement.loudness_range_lu, profile.min_lra_lu
            ),
            remediation_zh: "如非广告或强压缩题材，建议减少总线压缩以保留动态起伏".to_string(),
        });
    } else {
        passed_checks.push(format!(
            "响度范围 LRA {:.2} LU 位于 [{:.2}, {:.2}] LU 范围内",
            measurement.loudness_range_lu, profile.min_lra_lu, profile.max_lra_lu
        ));
    }

    if let Some(drift) = measurement.front_balance_drift_db() {
        if drift >= CHANNEL_BALANCE_CRIT_DB {
            next_id += 1;
            let mut ch = BTreeSet::new();
            ch.insert(ChannelRole::Left);
            ch.insert(ChannelRole::Right);
            failed_checks.push(format!("左右声道能量偏差 {:.2} dB 过大", drift));
            violations.push(ComplianceViolation {
                id: format!("V{next_id:04}"),
                kind: ViolationKind::ChannelBalanceDrift,
                severity: ViolationSeverity::Critical,
                start_ms: 0,
                end_ms: total_end,
                duration_ms: total_end,
                measured_value: drift,
                threshold_value: profile.max_channel_balance_drift_db,
                delta_value: drift - profile.max_channel_balance_drift_db,
                affected_channels: ch,
                message_zh: format!(
                    "左右声道能量严重失衡：偏差 {:.2} dB（门限 {:.2} dB）",
                    drift, profile.max_channel_balance_drift_db
                ),
                remediation_zh: "请检查声像定位、总线单侧插件增益及立体声平衡设置".to_string(),
            });
        } else if drift >= profile.max_channel_balance_drift_db {
            next_id += 1;
            let mut ch = BTreeSet::new();
            ch.insert(ChannelRole::Left);
            ch.insert(ChannelRole::Right);
            violations.push(ComplianceViolation {
                id: format!("V{next_id:04}"),
                kind: ViolationKind::ChannelBalanceDrift,
                severity: ViolationSeverity::Warning,
                start_ms: 0,
                end_ms: total_end,
                duration_ms: total_end,
                measured_value: drift,
                threshold_value: profile.max_channel_balance_drift_db,
                delta_value: drift - profile.max_channel_balance_drift_db,
                affected_channels: ch,
                message_zh: format!(
                    "左右声道能量轻微失衡：偏差 {:.2} dB（门限 {:.2} dB）",
                    drift, profile.max_channel_balance_drift_db
                ),
                remediation_zh: "建议核对声像对称性与主输出总线左右电平".to_string(),
            });
        } else {
            passed_checks.push(format!("左右声道平衡偏差 {:.2} dB 正常", drift));
        }
    }

    if profile.require_dialnorm_alignment
        && let Some(expected_dn) = profile.expected_dialnorm_db
    {
        let diff = (measurement.integrated_lufs - expected_dn).abs();
        if diff > DIALNORM_TOLERANCE_DB {
            next_id += 1;
            violations.push(ComplianceViolation {
                id: format!("V{next_id:04}"),
                kind: ViolationKind::InvalidDialnormOffset,
                severity: ViolationSeverity::Warning,
                start_ms: 0,
                end_ms: total_end,
                duration_ms: total_end,
                measured_value: measurement.integrated_lufs,
                threshold_value: expected_dn,
                delta_value: measurement.integrated_lufs - expected_dn,
                affected_channels: BTreeSet::new(),
                message_zh: format!(
                    "Dialnorm 对白锚点偏差：{:.2} LUFS 与期望 {:.2} dB 偏差 {:.2} dB",
                    measurement.integrated_lufs, expected_dn, diff
                ),
                remediation_zh: "请校准对白锚点响度或同步更新编码器 Dialnorm 元数据".to_string(),
            });
        } else {
            passed_checks.push(format!("Dialnorm 锚点对齐误差 {:.2} dB 在容差内", diff));
        }
    }

    let isp_delta = measurement.inter_sample_peak_delta_db();
    if isp_delta > 1.5 {
        next_id += 1;
        violations.push(ComplianceViolation {
            id: format!("V{next_id:04}"),
            kind: ViolationKind::ExcessiveInterSamplePeaks,
            severity: ViolationSeverity::Advisory,
            start_ms: 0,
            end_ms: total_end,
            duration_ms: total_end,
            measured_value: isp_delta,
            threshold_value: 1.5,
            delta_value: isp_delta - 1.5,
            affected_channels: BTreeSet::new(),
            message_zh: format!(
                "采样间真峰值高于采样峰值 {:.2} dB，存在重构削波风险",
                isp_delta
            ),
            remediation_zh: "建议使用 4 倍以上过采样真峰值限幅器并将上限预留 0.1~0.2 dB"
                .to_string(),
        });
    }

    let mut raw_breaches = Vec::new();
    let mut tp_overshoot_blocks = 0usize;
    for block in &measurement.blocks {
        let block_end = block.timestamp_ms.saturating_add(block.duration_ms);
        if block.true_peak_dbtp > profile.max_true_peak_dbtp {
            tp_overshoot_blocks += 1;
            raw_breaches.push(RawBreach {
                kind: ViolationKind::TruePeakExceeded,
                severity: ViolationSeverity::Critical,
                start_ms: block.timestamp_ms,
                end_ms: block_end,
                measured_value: block.true_peak_dbtp,
                threshold_value: profile.max_true_peak_dbtp,
                affected_channels: BTreeSet::new(),
                remediation_zh: format!(
                    "启用上限不高于 {:.2} dBTP 的真峰值限幅器",
                    profile.effective_limiter_ceiling_dbtp(DEFAULT_ISP_GUARD_MARGIN_DB)
                ),
            });
        }
        if let Some(max_m) = profile.max_momentary_lufs
            && block.momentary_lufs > max_m
        {
            raw_breaches.push(RawBreach {
                kind: ViolationKind::MomentaryExceeded,
                severity: ViolationSeverity::Warning,
                start_ms: block.timestamp_ms,
                end_ms: block_end,
                measured_value: block.momentary_lufs,
                threshold_value: max_m,
                affected_channels: BTreeSet::new(),
                remediation_zh: "检查瞬态爆发段落并适当增加前瞻限幅或局部包络衰减".to_string(),
            });
        }
        if let Some(max_s) = profile.max_short_term_lufs
            && block.short_term_lufs > max_s
        {
            raw_breaches.push(RawBreach {
                kind: ViolationKind::ShortTermExceeded,
                severity: ViolationSeverity::Warning,
                start_ms: block.timestamp_ms,
                end_ms: block_end,
                measured_value: block.short_term_lufs,
                threshold_value: max_s,
                affected_channels: BTreeSet::new(),
                remediation_zh: "平滑持续高能段落的推子自动化或轻压总线动态".to_string(),
            });
        }
    }

    if tp_overshoot_blocks <= profile.max_true_peak_overshoots
        && measurement.true_peak_max_dbtp <= profile.max_true_peak_dbtp
    {
        passed_checks.push(format!(
            "最大真峰值 {:.2} dBTP 未超过上限 {:.2} dBTP",
            measurement.true_peak_max_dbtp, profile.max_true_peak_dbtp
        ));
    } else {
        failed_checks.push(format!(
            "真峰值超标块数 {}（上限 {}），最大值 {:.2} dBTP",
            tp_overshoot_blocks, profile.max_true_peak_overshoots, measurement.true_peak_max_dbtp
        ));
    }

    let merged_breaches = merge_breaches(raw_breaches, merge_gap_ms, &mut next_id);
    violations.extend(merged_breaches);

    let mut counts_by_kind = BTreeMap::new();
    let mut counts_by_severity = BTreeMap::new();
    let mut penalty = 0.0_f64;
    for v in &violations {
        *counts_by_kind.entry(v.kind).or_insert(0) += 1;
        *counts_by_severity.entry(v.severity).or_insert(0) += 1;
        penalty += match v.severity {
            ViolationSeverity::Critical => SCORE_PENALTY_CRITICAL,
            ViolationSeverity::Warning => SCORE_PENALTY_WARNING,
            ViolationSeverity::Advisory => SCORE_PENALTY_ADVISORY,
        };
    }

    let has_critical = counts_by_severity.contains_key(&ViolationSeverity::Critical);
    let has_warning = counts_by_severity.contains_key(&ViolationSeverity::Warning);
    let verdict = if has_critical {
        ComplianceVerdict::NonCompliant
    } else if has_warning {
        ComplianceVerdict::CompliantWithWarnings
    } else {
        ComplianceVerdict::Compliant
    };

    let delivery_score = (SCORE_BASE - penalty).clamp(0.0, SCORE_BASE);
    let normalization_advice = build_normalization_advice(profile, measurement)?;
    let export_limiter_spec = build_export_limiter_spec(profile, &normalization_advice)?;

    let summary_zh = format!(
        "[{}] {}：综合响度 {:.2} LUFS（目标 {:.2}），最大真峰值 {:.2} dBTP，LRA {:.2} LU，违规项 {} 条，交付评分 {:.1}/100",
        profile.name,
        verdict.display_name_zh(),
        measurement.integrated_lufs,
        profile.target_integrated_lufs,
        measurement.true_peak_max_dbtp,
        measurement.loudness_range_lu,
        violations.len(),
        delivery_score
    );

    Ok(ComplianceAuditReport {
        profile_name: profile.name.clone(),
        standard: profile.standard,
        verdict,
        integrated_lufs: measurement.integrated_lufs,
        target_integrated_lufs: profile.target_integrated_lufs,
        integrated_delta_lu: integrated_delta,
        true_peak_max_dbtp: measurement.true_peak_max_dbtp,
        max_true_peak_dbtp: profile.max_true_peak_dbtp,
        loudness_range_lu: measurement.loudness_range_lu,
        violations,
        violation_counts_by_kind: counts_by_kind,
        violation_counts_by_severity: counts_by_severity,
        passed_checks,
        failed_checks,
        normalization_advice,
        export_limiter_spec,
        delivery_score,
        summary_zh,
    })
}

pub fn batch_audit(
    profiles: &BTreeMap<String, ComplianceProfile>,
    measurement: &LoudnessMeasurement,
    merge_gap_ms: u64,
) -> Result<BTreeMap<String, ComplianceAuditReport>, LoudnessComplianceError> {
    let mut results = BTreeMap::new();
    for (key, profile) in profiles {
        let report = audit_measurement(profile, measurement, merge_gap_ms)?;
        results.insert(key.clone(), report);
    }
    Ok(results)
}

#[derive(Debug, Clone, PartialEq)]
pub struct LimiterApplyStats {
    pub peak_before_dbtp: f64,
    pub peak_after_dbtp: f64,
    pub max_gain_reduction_db: f64,
    pub average_gain_reduction_db: f64,
    pub limited_sample_count: usize,
    pub total_samples: usize,
}

pub fn apply_gain_and_true_peak_limit(
    samples: &[f64],
    channel_count: usize,
    gain_db: f64,
    spec: &ExportLimiterSpec,
) -> Result<(Vec<f64>, LimiterApplyStats), LoudnessComplianceError> {
    if samples.is_empty() {
        return Err(LoudnessComplianceError::EmptyAudioBuffer);
    }
    if channel_count == 0 {
        return Err(LoudnessComplianceError::InvalidChannelLayout {
            reason: "声道数必须大于 0".to_string(),
        });
    }
    if !samples.len().is_multiple_of(channel_count) {
        return Err(LoudnessComplianceError::InvalidInterleavedLength {
            length: samples.len(),
            channels: channel_count,
        });
    }
    ensure_finite(gain_db, "gain_db")?;
    if !(-60.0..=40.0).contains(&gain_db) {
        return Err(LoudnessComplianceError::InvalidGainValue { gain_db });
    }
    spec.validate()?;

    let linear_gain = dbfs_to_linear(gain_db);
    let ceiling_lin = dbfs_to_linear(spec.ceiling_dbtp).max(MIN_LINEAR_AMPLITUDE);
    let frame_count = samples.len() / channel_count;
    let mut out = vec![0.0_f64; samples.len()];

    let mut peak_before_lin = 0.0_f64;
    let mut peak_after_lin = 0.0_f64;
    let mut max_gr_db = 0.0_f64;
    let mut sum_gr_db = 0.0_f64;
    let mut limited_count = 0usize;

    let release_coeff =
        (-1.0 / ((spec.release_ms / 1000.0) * DEFAULT_SAMPLE_RATE_HZ as f64).max(1.0)).exp();
    let mut env_gain = 1.0_f64;

    for frame_idx in 0..frame_count {
        let base = frame_idx * channel_count;
        let mut frame_peak = 0.0_f64;
        for ch in 0..channel_count {
            let s = ensure_finite(samples[base + ch], "限幅器输入采样")?;
            let scaled = s * linear_gain;
            let a = scaled.abs();
            if a > peak_before_lin {
                peak_before_lin = a;
            }
            if a > frame_peak {
                frame_peak = a;
            }
        }

        let target_gain = if frame_peak > ceiling_lin {
            ceiling_lin / frame_peak
        } else {
            1.0
        };

        if target_gain < env_gain {
            env_gain = target_gain;
        } else {
            env_gain = release_coeff * env_gain + (1.0 - release_coeff) * target_gain;
            if env_gain > 1.0 {
                env_gain = 1.0;
            }
        }

        let effective_gain = env_gain.min(target_gain);
        if effective_gain < 0.9999 {
            let gr_db = -linear_to_dbfs(effective_gain);
            if gr_db > max_gr_db {
                max_gr_db = gr_db;
            }
            sum_gr_db += gr_db;
            limited_count += 1;
        }

        for ch in 0..channel_count {
            let y = (samples[base + ch] * linear_gain * effective_gain)
                .clamp(-ceiling_lin, ceiling_lin);
            let a = y.abs();
            if a > peak_after_lin {
                peak_after_lin = a;
            }
            out[base + ch] = y;
        }
    }

    let avg_gr = if limited_count == 0 {
        0.0
    } else {
        sum_gr_db / limited_count as f64
    };

    Ok((
        out,
        LimiterApplyStats {
            peak_before_dbtp: linear_to_dbfs(peak_before_lin),
            peak_after_dbtp: linear_to_dbfs(peak_after_lin),
            max_gain_reduction_db: max_gr_db,
            average_gain_reduction_db: avg_gr,
            limited_sample_count: limited_count * channel_count,
            total_samples: samples.len(),
        },
    ))
}

#[derive(Debug, Clone, PartialEq)]
pub struct PipelineResult {
    pub pre_audit: ComplianceAuditReport,
    pub post_audit: ComplianceAuditReport,
    pub limiter_stats: LimiterApplyStats,
    pub is_delivery_ready: bool,
}

#[derive(Debug, Clone)]
pub struct ExportCompliancePipeline {
    pub meter_config: LoudnessMeterConfig,
    pub profile: ComplianceProfile,
    pub merge_gap_ms: u64,
}

impl ExportCompliancePipeline {
    pub fn new(
        meter_config: LoudnessMeterConfig,
        profile: ComplianceProfile,
    ) -> Result<Self, LoudnessComplianceError> {
        meter_config.validate()?;
        profile.validate()?;
        Ok(Self {
            meter_config,
            profile,
            merge_gap_ms: DEFAULT_MERGE_GAP_MS,
        })
    }

    pub fn with_merge_gap_ms(mut self, merge_gap_ms: u64) -> Self {
        self.merge_gap_ms = merge_gap_ms;
        self
    }

    pub fn run_interleaved(
        &self,
        samples: &[f64],
    ) -> Result<(Vec<f64>, PipelineResult), LoudnessComplianceError> {
        let mut meter = LoudnessMeter::new(self.meter_config.clone())?;
        let pre_measurement = meter.measure_interleaved(samples)?;
        let pre_audit = audit_measurement(&self.profile, &pre_measurement, self.merge_gap_ms)?;

        let channels = self.meter_config.layout.channel_count();
        let (processed, limiter_stats) = apply_gain_and_true_peak_limit(
            samples,
            channels,
            pre_audit.normalization_advice.recommended_gain_db,
            &pre_audit.export_limiter_spec,
        )?;

        meter.reset();
        let post_measurement = meter.measure_interleaved(&processed)?;
        let post_audit = audit_measurement(&self.profile, &post_measurement, self.merge_gap_ms)?;
        let is_delivery_ready = post_audit.verdict != ComplianceVerdict::NonCompliant;

        Ok((
            processed,
            PipelineResult {
                pre_audit,
                post_audit,
                limiter_stats,
                is_delivery_ready,
            },
        ))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceDelta {
    pub lufs_delta_lu: f64,
    pub true_peak_delta_db: f64,
    pub lra_delta_lu: f64,
    pub resolved_violations: usize,
    pub remaining_violations: usize,
    pub new_violations: usize,
    pub score_delta: f64,
}

pub fn compare_audit_reports(
    before: &ComplianceAuditReport,
    after: &ComplianceAuditReport,
) -> ComplianceDelta {
    let mut resolved = 0usize;
    let mut remaining = 0usize;
    let mut new_v = 0usize;

    let mut all_kinds = BTreeSet::new();
    for k in before.violation_counts_by_kind.keys() {
        all_kinds.insert(*k);
    }
    for k in after.violation_counts_by_kind.keys() {
        all_kinds.insert(*k);
    }
    for kind in all_kinds {
        let b = *before.violation_counts_by_kind.get(&kind).unwrap_or(&0);
        let a = *after.violation_counts_by_kind.get(&kind).unwrap_or(&0);
        if b > a {
            resolved += b - a;
            remaining += a;
        } else {
            new_v += a - b;
            remaining += b;
        }
    }

    ComplianceDelta {
        lufs_delta_lu: after.integrated_lufs - before.integrated_lufs,
        true_peak_delta_db: after.true_peak_max_dbtp - before.true_peak_max_dbtp,
        lra_delta_lu: after.loudness_range_lu - before.loudness_range_lu,
        resolved_violations: resolved,
        remaining_violations: remaining,
        new_violations: new_v,
        score_delta: after.delivery_score - before.delivery_score,
    }
}

pub fn format_timecode_ms(ms: u64) -> String {
    let hours = ms / 3_600_000;
    let minutes = (ms % 3_600_000) / 60_000;
    let seconds = (ms % 60_000) / 1_000;
    let millis = ms % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02}.{millis:03}")
}

pub fn filter_violations_in_range(
    report: &ComplianceAuditReport,
    start_ms: u64,
    end_ms: u64,
) -> Result<Vec<&ComplianceViolation>, LoudnessComplianceError> {
    if start_ms > end_ms {
        return Err(LoudnessComplianceError::InvalidTimeRange { start_ms, end_ms });
    }
    Ok(report
        .violations
        .iter()
        .filter(|v| v.end_ms >= start_ms && v.start_ms <= end_ms)
        .collect())
}

pub fn format_audit_report_text(report: &ComplianceAuditReport) -> String {
    let mut lines = Vec::new();
    lines.push(report.summary_zh.clone());
    lines.push(format!(
        "标准：{} | 目标：{:.2} LUFS | 实测：{:.2} LUFS（偏差 {:+.2} LU）",
        report.standard.display_name_zh(),
        report.target_integrated_lufs,
        report.integrated_lufs,
        report.integrated_delta_lu
    ));
    lines.push(format!(
        "真峰值：{:.2} dBTP（上限 {:.2} dBTP）| LRA：{:.2} LU",
        report.true_peak_max_dbtp, report.max_true_peak_dbtp, report.loudness_range_lu
    ));
    lines.push(format!(
        "自动归一建议：{} | 推荐增益 {:+.2} dB | 预计限幅衰减 {:.2} dB",
        report.normalization_advice.mode.display_name_zh(),
        report.normalization_advice.recommended_gain_db,
        report.normalization_advice.required_limiter_reduction_db
    ));
    lines.push(format!(
        "导出限幅配置：{} | 上限 {:.2} dBTP | 前瞻 {:.1} ms | 释放 {:.0} ms | {}x 过采样",
        report.export_limiter_spec.topology.display_name_zh(),
        report.export_limiter_spec.ceiling_dbtp,
        report.export_limiter_spec.lookahead_ms,
        report.export_limiter_spec.release_ms,
        report.export_limiter_spec.oversampling_factor
    ));
    for v in &report.violations {
        lines.push(format!(
            "[{}][{}] {} -> {}",
            v.id,
            v.severity.display_name_zh(),
            v.message_zh,
            v.remediation_zh
        ));
    }
    lines.join("\n")
}

pub fn format_compliance_csv_rows(report: &ComplianceAuditReport) -> String {
    let mut out =
        String::from("id,severity,kind,start_tc,end_tc,duration_ms,measured,threshold,delta\n");
    for v in &report.violations {
        out.push_str(&format!(
            "{},{},{},{},{},{},{:.3},{:.3},{:.3}\n",
            v.id,
            v.severity.display_name_zh(),
            v.kind.display_name_zh(),
            format_timecode_ms(v.start_ms),
            format_timecode_ms(v.end_ms),
            v.duration_ms,
            v.measured_value,
            v.threshold_value,
            v.delta_value
        ));
    }
    out
}

#[cfg(test)]
mod tests;
