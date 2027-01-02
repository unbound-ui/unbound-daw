use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const EPSILON: f64 = 1e-9;
const MIN_FLOOR_DB: f64 = -144.0;
const ABSOLUTE_GATE_LUFS: f64 = -70.0;
const RELATIVE_GATE_OFFSET_LU: f64 = -10.0;
const LRA_RELATIVE_GATE_OFFSET_LU: f64 = -20.0;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_STEM_ID_LEN: usize = 128;
const MAX_PROFILE_ID_LEN: usize = 96;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoudnessGuardError {
    InvalidProfileId(String),
    InvalidDisplayName(String),
    InvalidStemId(String),
    InvalidSampleRate(u32),
    InvalidDurationMs(u64),
    NonFiniteMetric(String),
    MetricOutOfRange {
        field: String,
        value: String,
        min_desc: String,
        max_desc: String,
    },
    EmptyChannelReadings,
    InvalidChannelLabel(String),
    DuplicateChannelLabel(String),
    InvalidPeakRelationship {
        channel: String,
        true_peak_dbtp: String,
        sample_peak_dbfs: String,
    },
    EmptyPcmBuffer,
    InsufficientLoudnessBlocks(usize),
    ProfileAlreadyExists(String),
    ProfileNotFound(String),
    BuiltInProfileProtected(String),
    DuplicateStemId(String),
    EmptyBatch,
    StrictModeBlocked(String),
    CompensationOutOfBounds {
        required_db: String,
        min_db: String,
        max_db: String,
    },
}

impl fmt::Display for LoudnessGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidProfileId(id) => write!(f, "目标规范标识非法：\"{id}\""),
            Self::InvalidDisplayName(name) => write!(f, "目标规范显示名称非法：\"{name}\""),
            Self::InvalidStemId(id) => write!(f, "导出分轨标识非法：\"{id}\""),
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率 {rate} Hz 超出合法范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}）"
                )
            }
            Self::InvalidDurationMs(ms) => write!(f, "导出时长无效：{ms} 毫秒"),
            Self::NonFiniteMetric(field) => write!(f, "指标 \"{field}\" 包含非有限数值"),
            Self::MetricOutOfRange {
                field,
                value,
                min_desc,
                max_desc,
            } => write!(
                f,
                "指标 \"{field}\" 数值 {value} 超出合法区间 [{min_desc}, {max_desc}]"
            ),
            Self::EmptyChannelReadings => write!(f, "声道峰值读数列表不能为空"),
            Self::InvalidChannelLabel(label) => write!(f, "声道标签非法：\"{label}\""),
            Self::DuplicateChannelLabel(label) => write!(f, "存在重复的声道标签：\"{label}\""),
            Self::InvalidPeakRelationship {
                channel,
                true_peak_dbtp,
                sample_peak_dbfs,
            } => write!(
                f,
                "声道 \"{channel}\" 的真峰值 {true_peak_dbtp} dBTP 不能显著低于采样峰值 {sample_peak_dbfs} dBFS"
            ),
            Self::EmptyPcmBuffer => write!(f, "采样缓冲区不能为空"),
            Self::InsufficientLoudnessBlocks(count) => {
                write!(f, "响度统计窗口数量不足：当前为 {count}，无法计算")
            }
            Self::ProfileAlreadyExists(id) => write!(f, "目标规范 \"{id}\" 已存在"),
            Self::ProfileNotFound(id) => write!(f, "未找到目标规范 \"{id}\""),
            Self::BuiltInProfileProtected(id) => {
                write!(f, "内置目标规范 \"{id}\" 受保护，禁止删除或覆盖")
            }
            Self::DuplicateStemId(id) => write!(f, "批次中存在重复的导出分轨标识：\"{id}\""),
            Self::EmptyBatch => write!(f, "批量并轨导出审计清单不能为空"),
            Self::StrictModeBlocked(reason) => write!(f, "严格合规守卫已拦截导出：{reason}"),
            Self::CompensationOutOfBounds {
                required_db,
                min_db,
                max_db,
            } => write!(
                f,
                "所需响度增益补偿 {required_db} dB 超出允许边界 [{min_db} dB, {max_db} dB]"
            ),
        }
    }
}

impl std::error::Error for LoudnessGuardError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeliveryStandard {
    SpotifyStreaming,
    AppleMusicSoundCheck,
    YouTubeStreaming,
    TidalStreaming,
    AmazonMusicStreaming,
    EbuR128Broadcast,
    EbuR128S1Streaming,
    AtscA85Broadcast,
    AesTd1008Podcast,
    PodcastMono,
    CdMastering,
    FilmTheatrical,
    Custom(String),
}

impl DeliveryStandard {
    pub fn as_code(&self) -> &str {
        match self {
            Self::SpotifyStreaming => "spotify_streaming",
            Self::AppleMusicSoundCheck => "apple_music_sound_check",
            Self::YouTubeStreaming => "youtube_streaming",
            Self::TidalStreaming => "tidal_streaming",
            Self::AmazonMusicStreaming => "amazon_music_streaming",
            Self::EbuR128Broadcast => "ebu_r128_broadcast",
            Self::EbuR128S1Streaming => "ebu_r128_s1_streaming",
            Self::AtscA85Broadcast => "atsc_a85_broadcast",
            Self::AesTd1008Podcast => "aes_td1008_podcast",
            Self::PodcastMono => "podcast_mono",
            Self::CdMastering => "cd_mastering",
            Self::FilmTheatrical => "film_theatrical",
            Self::Custom(code) => code.as_str(),
        }
    }

    pub fn display_name_zh(&self) -> String {
        match self {
            Self::SpotifyStreaming => String::from("Spotify 流媒体"),
            Self::AppleMusicSoundCheck => String::from("Apple Music 音量均衡"),
            Self::YouTubeStreaming => String::from("YouTube 流媒体"),
            Self::TidalStreaming => String::from("Tidal 流媒体"),
            Self::AmazonMusicStreaming => String::from("Amazon Music 流媒体"),
            Self::EbuR128Broadcast => String::from("EBU R128 广播标准"),
            Self::EbuR128S1Streaming => String::from("EBU R128 s1 网络流媒体"),
            Self::AtscA85Broadcast => String::from("ATSC A/85 电视广播"),
            Self::AesTd1008Podcast => String::from("AES TD1008 播客标准"),
            Self::PodcastMono => String::from("单声道播客发布"),
            Self::CdMastering => String::from("CD 母带交付"),
            Self::FilmTheatrical => String::from("影院电影混音"),
            Self::Custom(code) => format!("自定义规范（{code}）"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExportFormatKind {
    WavPcm16,
    WavPcm24,
    WavFloat32,
    Flac16,
    Flac24,
    Aiff24,
    Mp3Cbr320,
    AacLc256,
    OggVorbisQ8,
    Opus192,
}

impl ExportFormatKind {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::WavPcm16 => "wav_pcm16",
            Self::WavPcm24 => "wav_pcm24",
            Self::WavFloat32 => "wav_float32",
            Self::Flac16 => "flac16",
            Self::Flac24 => "flac24",
            Self::Aiff24 => "aiff24",
            Self::Mp3Cbr320 => "mp3_cbr320",
            Self::AacLc256 => "aac_lc256",
            Self::OggVorbisQ8 => "ogg_vorbis_q8",
            Self::Opus192 => "opus192",
        }
    }

    pub fn is_lossy(&self) -> bool {
        matches!(
            self,
            Self::Mp3Cbr320 | Self::AacLc256 | Self::OggVorbisQ8 | Self::Opus192
        )
    }

    pub fn default_codec_headroom_db(&self) -> f64 {
        match self {
            Self::WavPcm16
            | Self::WavPcm24
            | Self::WavFloat32
            | Self::Flac16
            | Self::Flac24
            | Self::Aiff24 => 0.0,
            Self::Mp3Cbr320 => 1.0,
            Self::AacLc256 => 0.8,
            Self::OggVorbisQ8 => 0.8,
            Self::Opus192 => 0.6,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessTargetProfile {
    pub profile_id: String,
    pub display_name: String,
    pub standard: DeliveryStandard,
    pub target_integrated_lufs: f64,
    pub integrated_tolerance_lu: f64,
    pub max_true_peak_dbtp: f64,
    pub recommended_true_peak_dbtp: f64,
    pub min_lra_lu: f64,
    pub max_lra_lu: f64,
    pub max_short_term_lufs: Option<f64>,
    pub max_momentary_lufs: Option<f64>,
    pub max_sample_peak_dbfs: Option<f64>,
    pub max_dc_offset_abs: f64,
    pub min_phase_correlation: f64,
    pub max_silent_ratio: f64,
    pub max_channel_peak_imbalance_db: f64,
    pub min_gain_compensation_db: f64,
    pub max_gain_compensation_db: f64,
    pub enforce_codec_headroom: bool,
    pub strict_mode: bool,
}

impl LoudnessTargetProfile {
    pub fn validate(&self) -> Result<(), LoudnessGuardError> {
        validate_identifier(&self.profile_id, MAX_PROFILE_ID_LEN, true)?;
        if self.display_name.trim().is_empty() {
            return Err(LoudnessGuardError::InvalidDisplayName(
                self.display_name.clone(),
            ));
        }
        ensure_in_range(
            "target_integrated_lufs",
            self.target_integrated_lufs,
            -60.0,
            0.0,
        )?;
        ensure_in_range(
            "integrated_tolerance_lu",
            self.integrated_tolerance_lu,
            0.0,
            12.0,
        )?;
        ensure_in_range("max_true_peak_dbtp", self.max_true_peak_dbtp, -24.0, 3.0)?;
        ensure_in_range(
            "recommended_true_peak_dbtp",
            self.recommended_true_peak_dbtp,
            -24.0,
            self.max_true_peak_dbtp,
        )?;
        ensure_in_range("min_lra_lu", self.min_lra_lu, 0.0, 40.0)?;
        ensure_in_range("max_lra_lu", self.max_lra_lu, self.min_lra_lu, 60.0)?;
        if let Some(st) = self.max_short_term_lufs {
            ensure_in_range("max_short_term_lufs", st, -60.0, 3.0)?;
        }
        if let Some(mom) = self.max_momentary_lufs {
            ensure_in_range("max_momentary_lufs", mom, -60.0, 6.0)?;
        }
        if let Some(sp) = self.max_sample_peak_dbfs {
            ensure_in_range("max_sample_peak_dbfs", sp, -24.0, 0.0)?;
        }
        ensure_in_range("max_dc_offset_abs", self.max_dc_offset_abs, 0.0, 0.1)?;
        ensure_in_range(
            "min_phase_correlation",
            self.min_phase_correlation,
            -1.0,
            1.0,
        )?;
        ensure_in_range("max_silent_ratio", self.max_silent_ratio, 0.0, 1.0)?;
        ensure_in_range(
            "max_channel_peak_imbalance_db",
            self.max_channel_peak_imbalance_db,
            0.0,
            24.0,
        )?;
        ensure_in_range(
            "min_gain_compensation_db",
            self.min_gain_compensation_db,
            -48.0,
            0.0,
        )?;
        ensure_in_range(
            "max_gain_compensation_db",
            self.max_gain_compensation_db,
            0.0,
            48.0,
        )?;
        Ok(())
    }

    pub fn effective_true_peak_ceiling_dbtp(&self, format: ExportFormatKind) -> f64 {
        if self.enforce_codec_headroom && format.is_lossy() {
            (self.max_true_peak_dbtp - format.default_codec_headroom_db())
                .min(self.max_true_peak_dbtp)
        } else {
            self.max_true_peak_dbtp
        }
    }

    pub fn min_integrated_lufs(&self) -> f64 {
        self.target_integrated_lufs - self.integrated_tolerance_lu
    }

    pub fn max_integrated_lufs(&self) -> f64 {
        self.target_integrated_lufs + self.integrated_tolerance_lu
    }

    pub fn preset(standard: DeliveryStandard) -> LoudnessTargetProfile {
        match standard {
            DeliveryStandard::SpotifyStreaming => LoudnessTargetProfile {
                profile_id: String::from("spotify_streaming"),
                display_name: String::from("Spotify 流媒体（-14 LUFS / -1 dBTP）"),
                standard: DeliveryStandard::SpotifyStreaming,
                target_integrated_lufs: -14.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                recommended_true_peak_dbtp: -2.0,
                min_lra_lu: 3.0,
                max_lra_lu: 18.0,
                max_short_term_lufs: Some(-9.0),
                max_momentary_lufs: None,
                max_sample_peak_dbfs: Some(-0.1),
                max_dc_offset_abs: 0.005,
                min_phase_correlation: -0.2,
                max_silent_ratio: 0.35,
                max_channel_peak_imbalance_db: 6.0,
                min_gain_compensation_db: -24.0,
                max_gain_compensation_db: 18.0,
                enforce_codec_headroom: true,
                strict_mode: false,
            },
            DeliveryStandard::AppleMusicSoundCheck => LoudnessTargetProfile {
                profile_id: String::from("apple_music_sound_check"),
                display_name: String::from("Apple Music 音量均衡（-16 LUFS / -1 dBTP）"),
                standard: DeliveryStandard::AppleMusicSoundCheck,
                target_integrated_lufs: -16.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                recommended_true_peak_dbtp: -1.5,
                min_lra_lu: 4.0,
                max_lra_lu: 20.0,
                max_short_term_lufs: Some(-10.0),
                max_momentary_lufs: None,
                max_sample_peak_dbfs: Some(-0.1),
                max_dc_offset_abs: 0.005,
                min_phase_correlation: -0.2,
                max_silent_ratio: 0.35,
                max_channel_peak_imbalance_db: 6.0,
                min_gain_compensation_db: -24.0,
                max_gain_compensation_db: 18.0,
                enforce_codec_headroom: true,
                strict_mode: false,
            },
            DeliveryStandard::YouTubeStreaming => LoudnessTargetProfile {
                profile_id: String::from("youtube_streaming"),
                display_name: String::from("YouTube 流媒体（-14 LUFS / -1 dBTP）"),
                standard: DeliveryStandard::YouTubeStreaming,
                target_integrated_lufs: -14.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                recommended_true_peak_dbtp: -1.5,
                min_lra_lu: 3.0,
                max_lra_lu: 18.0,
                max_short_term_lufs: Some(-9.0),
                max_momentary_lufs: None,
                max_sample_peak_dbfs: Some(-0.1),
                max_dc_offset_abs: 0.005,
                min_phase_correlation: -0.2,
                max_silent_ratio: 0.4,
                max_channel_peak_imbalance_db: 6.0,
                min_gain_compensation_db: -24.0,
                max_gain_compensation_db: 18.0,
                enforce_codec_headroom: true,
                strict_mode: false,
            },
            DeliveryStandard::TidalStreaming => LoudnessTargetProfile {
                profile_id: String::from("tidal_streaming"),
                display_name: String::from("Tidal 流媒体（-14 LUFS / -1 dBTP）"),
                standard: DeliveryStandard::TidalStreaming,
                target_integrated_lufs: -14.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                recommended_true_peak_dbtp: -1.5,
                min_lra_lu: 3.0,
                max_lra_lu: 18.0,
                max_short_term_lufs: Some(-9.0),
                max_momentary_lufs: None,
                max_sample_peak_dbfs: Some(-0.1),
                max_dc_offset_abs: 0.005,
                min_phase_correlation: -0.2,
                max_silent_ratio: 0.35,
                max_channel_peak_imbalance_db: 6.0,
                min_gain_compensation_db: -24.0,
                max_gain_compensation_db: 18.0,
                enforce_codec_headroom: true,
                strict_mode: false,
            },
            DeliveryStandard::AmazonMusicStreaming => LoudnessTargetProfile {
                profile_id: String::from("amazon_music_streaming"),
                display_name: String::from("Amazon Music 流媒体（-14 LUFS / -2 dBTP）"),
                standard: DeliveryStandard::AmazonMusicStreaming,
                target_integrated_lufs: -14.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -2.0,
                recommended_true_peak_dbtp: -2.0,
                min_lra_lu: 3.0,
                max_lra_lu: 18.0,
                max_short_term_lufs: Some(-9.0),
                max_momentary_lufs: None,
                max_sample_peak_dbfs: Some(-0.5),
                max_dc_offset_abs: 0.005,
                min_phase_correlation: -0.2,
                max_silent_ratio: 0.35,
                max_channel_peak_imbalance_db: 6.0,
                min_gain_compensation_db: -24.0,
                max_gain_compensation_db: 18.0,
                enforce_codec_headroom: true,
                strict_mode: false,
            },
            DeliveryStandard::EbuR128Broadcast => LoudnessTargetProfile {
                profile_id: String::from("ebu_r128_broadcast"),
                display_name: String::from("EBU R128 广播标准（-23 LUFS / -1 dBTP）"),
                standard: DeliveryStandard::EbuR128Broadcast,
                target_integrated_lufs: -23.0,
                integrated_tolerance_lu: 0.5,
                max_true_peak_dbtp: -1.0,
                recommended_true_peak_dbtp: -1.5,
                min_lra_lu: 4.0,
                max_lra_lu: 18.0,
                max_short_term_lufs: Some(-18.0),
                max_momentary_lufs: Some(-15.0),
                max_sample_peak_dbfs: Some(-1.0),
                max_dc_offset_abs: 0.002,
                min_phase_correlation: 0.0,
                max_silent_ratio: 0.25,
                max_channel_peak_imbalance_db: 4.0,
                min_gain_compensation_db: -24.0,
                max_gain_compensation_db: 18.0,
                enforce_codec_headroom: false,
                strict_mode: true,
            },
            DeliveryStandard::EbuR128S1Streaming => LoudnessTargetProfile {
                profile_id: String::from("ebu_r128_s1_streaming"),
                display_name: String::from("EBU R128 s1 网络流媒体（-18 LUFS / -1 dBTP）"),
                standard: DeliveryStandard::EbuR128S1Streaming,
                target_integrated_lufs: -18.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                recommended_true_peak_dbtp: -1.5,
                min_lra_lu: 3.0,
                max_lra_lu: 18.0,
                max_short_term_lufs: Some(-13.0),
                max_momentary_lufs: None,
                max_sample_peak_dbfs: Some(-0.5),
                max_dc_offset_abs: 0.003,
                min_phase_correlation: -0.1,
                max_silent_ratio: 0.3,
                max_channel_peak_imbalance_db: 5.0,
                min_gain_compensation_db: -24.0,
                max_gain_compensation_db: 18.0,
                enforce_codec_headroom: true,
                strict_mode: false,
            },
            DeliveryStandard::AtscA85Broadcast => LoudnessTargetProfile {
                profile_id: String::from("atsc_a85_broadcast"),
                display_name: String::from("ATSC A/85 电视广播（-24 LKFS / -2 dBTP）"),
                standard: DeliveryStandard::AtscA85Broadcast,
                target_integrated_lufs: -24.0,
                integrated_tolerance_lu: 2.0,
                max_true_peak_dbtp: -2.0,
                recommended_true_peak_dbtp: -2.0,
                min_lra_lu: 4.0,
                max_lra_lu: 20.0,
                max_short_term_lufs: Some(-18.0),
                max_momentary_lufs: Some(-14.0),
                max_sample_peak_dbfs: Some(-2.0),
                max_dc_offset_abs: 0.002,
                min_phase_correlation: 0.0,
                max_silent_ratio: 0.25,
                max_channel_peak_imbalance_db: 4.0,
                min_gain_compensation_db: -24.0,
                max_gain_compensation_db: 18.0,
                enforce_codec_headroom: false,
                strict_mode: true,
            },
            DeliveryStandard::AesTd1008Podcast => LoudnessTargetProfile {
                profile_id: String::from("aes_td1008_podcast"),
                display_name: String::from("AES TD1008 立体声播客（-16 LUFS / -1 dBTP）"),
                standard: DeliveryStandard::AesTd1008Podcast,
                target_integrated_lufs: -16.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                recommended_true_peak_dbtp: -1.5,
                min_lra_lu: 2.0,
                max_lra_lu: 14.0,
                max_short_term_lufs: Some(-11.0),
                max_momentary_lufs: None,
                max_sample_peak_dbfs: Some(-0.5),
                max_dc_offset_abs: 0.005,
                min_phase_correlation: 0.0,
                max_silent_ratio: 0.45,
                max_channel_peak_imbalance_db: 4.0,
                min_gain_compensation_db: -24.0,
                max_gain_compensation_db: 24.0,
                enforce_codec_headroom: true,
                strict_mode: false,
            },
            DeliveryStandard::PodcastMono => LoudnessTargetProfile {
                profile_id: String::from("podcast_mono"),
                display_name: String::from("单声道播客发布（-19 LUFS / -1 dBTP）"),
                standard: DeliveryStandard::PodcastMono,
                target_integrated_lufs: -19.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                recommended_true_peak_dbtp: -1.5,
                min_lra_lu: 2.0,
                max_lra_lu: 14.0,
                max_short_term_lufs: Some(-13.0),
                max_momentary_lufs: None,
                max_sample_peak_dbfs: Some(-0.5),
                max_dc_offset_abs: 0.005,
                min_phase_correlation: 0.0,
                max_silent_ratio: 0.45,
                max_channel_peak_imbalance_db: 3.0,
                min_gain_compensation_db: -24.0,
                max_gain_compensation_db: 24.0,
                enforce_codec_headroom: true,
                strict_mode: false,
            },
            DeliveryStandard::CdMastering => LoudnessTargetProfile {
                profile_id: String::from("cd_mastering"),
                display_name: String::from("CD 母带交付（-9 LUFS / -0.3 dBTP）"),
                standard: DeliveryStandard::CdMastering,
                target_integrated_lufs: -9.0,
                integrated_tolerance_lu: 2.0,
                max_true_peak_dbtp: -0.3,
                recommended_true_peak_dbtp: -0.5,
                min_lra_lu: 2.0,
                max_lra_lu: 12.0,
                max_short_term_lufs: None,
                max_momentary_lufs: None,
                max_sample_peak_dbfs: Some(-0.1),
                max_dc_offset_abs: 0.005,
                min_phase_correlation: -0.3,
                max_silent_ratio: 0.3,
                max_channel_peak_imbalance_db: 6.0,
                min_gain_compensation_db: -18.0,
                max_gain_compensation_db: 12.0,
                enforce_codec_headroom: false,
                strict_mode: false,
            },
            DeliveryStandard::FilmTheatrical => LoudnessTargetProfile {
                profile_id: String::from("film_theatrical"),
                display_name: String::from("影院电影混音（-24 LUFS / -2 dBTP）"),
                standard: DeliveryStandard::FilmTheatrical,
                target_integrated_lufs: -24.0,
                integrated_tolerance_lu: 2.0,
                max_true_peak_dbtp: -2.0,
                recommended_true_peak_dbtp: -2.0,
                min_lra_lu: 6.0,
                max_lra_lu: 24.0,
                max_short_term_lufs: None,
                max_momentary_lufs: None,
                max_sample_peak_dbfs: Some(-2.0),
                max_dc_offset_abs: 0.002,
                min_phase_correlation: -0.2,
                max_silent_ratio: 0.5,
                max_channel_peak_imbalance_db: 8.0,
                min_gain_compensation_db: -24.0,
                max_gain_compensation_db: 18.0,
                enforce_codec_headroom: false,
                strict_mode: true,
            },
            DeliveryStandard::Custom(code) => LoudnessTargetProfile {
                profile_id: code.clone(),
                display_name: format!("自定义规范（{code}）"),
                standard: DeliveryStandard::Custom(code),
                target_integrated_lufs: -14.0,
                integrated_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                recommended_true_peak_dbtp: -1.5,
                min_lra_lu: 3.0,
                max_lra_lu: 18.0,
                max_short_term_lufs: None,
                max_momentary_lufs: None,
                max_sample_peak_dbfs: Some(-0.1),
                max_dc_offset_abs: 0.005,
                min_phase_correlation: -0.2,
                max_silent_ratio: 0.35,
                max_channel_peak_imbalance_db: 6.0,
                min_gain_compensation_db: -24.0,
                max_gain_compensation_db: 18.0,
                enforce_codec_headroom: false,
                strict_mode: false,
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct StandardPresetRegistry {
    profiles: BTreeMap<String, LoudnessTargetProfile>,
    built_in_ids: BTreeSet<String>,
}

impl Default for StandardPresetRegistry {
    fn default() -> Self {
        Self::with_built_in_presets()
    }
}

impl StandardPresetRegistry {
    pub fn with_built_in_presets() -> Self {
        let mut profiles = BTreeMap::new();
        let mut built_in_ids = BTreeSet::new();
        let standards = [
            DeliveryStandard::SpotifyStreaming,
            DeliveryStandard::AppleMusicSoundCheck,
            DeliveryStandard::YouTubeStreaming,
            DeliveryStandard::TidalStreaming,
            DeliveryStandard::AmazonMusicStreaming,
            DeliveryStandard::EbuR128Broadcast,
            DeliveryStandard::EbuR128S1Streaming,
            DeliveryStandard::AtscA85Broadcast,
            DeliveryStandard::AesTd1008Podcast,
            DeliveryStandard::PodcastMono,
            DeliveryStandard::CdMastering,
            DeliveryStandard::FilmTheatrical,
        ];
        for standard in standards {
            let profile = LoudnessTargetProfile::preset(standard);
            let id = profile.profile_id.clone();
            built_in_ids.insert(id.clone());
            profiles.insert(id, profile);
        }
        Self {
            profiles,
            built_in_ids,
        }
    }

    pub fn register_custom(
        &mut self,
        profile: LoudnessTargetProfile,
    ) -> Result<(), LoudnessGuardError> {
        profile.validate()?;
        if self.built_in_ids.contains(&profile.profile_id) {
            return Err(LoudnessGuardError::BuiltInProfileProtected(
                profile.profile_id,
            ));
        }
        if self.profiles.contains_key(&profile.profile_id) {
            return Err(LoudnessGuardError::ProfileAlreadyExists(profile.profile_id));
        }
        self.profiles.insert(profile.profile_id.clone(), profile);
        Ok(())
    }

    pub fn remove_custom(
        &mut self,
        profile_id: &str,
    ) -> Result<LoudnessTargetProfile, LoudnessGuardError> {
        if self.built_in_ids.contains(profile_id) {
            return Err(LoudnessGuardError::BuiltInProfileProtected(String::from(
                profile_id,
            )));
        }
        self.profiles
            .remove(profile_id)
            .ok_or_else(|| LoudnessGuardError::ProfileNotFound(String::from(profile_id)))
    }

    pub fn get(&self, profile_id: &str) -> Option<&LoudnessTargetProfile> {
        self.profiles.get(profile_id)
    }

    pub fn list_ids(&self) -> Vec<String> {
        self.profiles.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.profiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelPeakReading {
    pub channel_label: String,
    pub sample_peak_dbfs: f64,
    pub true_peak_dbtp: f64,
    pub rms_dbfs: f64,
    pub dc_offset: f64,
    pub clipped_samples: u64,
    pub inter_sample_overs: u64,
}

impl ChannelPeakReading {
    pub fn validate(&self) -> Result<(), LoudnessGuardError> {
        if self.channel_label.trim().is_empty() {
            return Err(LoudnessGuardError::InvalidChannelLabel(
                self.channel_label.clone(),
            ));
        }
        ensure_in_range(
            "sample_peak_dbfs",
            self.sample_peak_dbfs,
            MIN_FLOOR_DB,
            24.0,
        )?;
        ensure_in_range("true_peak_dbtp", self.true_peak_dbtp, MIN_FLOOR_DB, 24.0)?;
        ensure_in_range("rms_dbfs", self.rms_dbfs, MIN_FLOOR_DB, 24.0)?;
        ensure_in_range("dc_offset", self.dc_offset, -1.0, 1.0)?;
        if self.true_peak_dbtp + 0.05 < self.sample_peak_dbfs {
            return Err(LoudnessGuardError::InvalidPeakRelationship {
                channel: self.channel_label.clone(),
                true_peak_dbtp: format!("{:.2}", self.true_peak_dbtp),
                sample_peak_dbfs: format!("{:.2}", self.sample_peak_dbfs),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportLoudnessMeasurement {
    pub stem_id: String,
    pub sample_rate_hz: u32,
    pub duration_ms: u64,
    pub format: ExportFormatKind,
    pub integrated_lufs: f64,
    pub short_term_max_lufs: f64,
    pub momentary_max_lufs: f64,
    pub loudness_range_lu: f64,
    pub true_peak_dbtp: f64,
    pub sample_peak_dbfs: f64,
    pub dc_offset_abs: f64,
    pub silent_ratio: f64,
    pub phase_correlation: f64,
    pub channel_readings: Vec<ChannelPeakReading>,
    pub metadata: BTreeMap<String, String>,
}

impl ExportLoudnessMeasurement {
    pub fn validate(&self) -> Result<(), LoudnessGuardError> {
        validate_identifier(&self.stem_id, MAX_STEM_ID_LEN, false)?;
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(LoudnessGuardError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.duration_ms == 0 {
            return Err(LoudnessGuardError::InvalidDurationMs(self.duration_ms));
        }
        ensure_in_range("integrated_lufs", self.integrated_lufs, MIN_FLOOR_DB, 12.0)?;
        ensure_in_range(
            "short_term_max_lufs",
            self.short_term_max_lufs,
            MIN_FLOOR_DB,
            18.0,
        )?;
        ensure_in_range(
            "momentary_max_lufs",
            self.momentary_max_lufs,
            MIN_FLOOR_DB,
            24.0,
        )?;
        ensure_in_range("loudness_range_lu", self.loudness_range_lu, 0.0, 80.0)?;
        ensure_in_range("true_peak_dbtp", self.true_peak_dbtp, MIN_FLOOR_DB, 24.0)?;
        ensure_in_range(
            "sample_peak_dbfs",
            self.sample_peak_dbfs,
            MIN_FLOOR_DB,
            24.0,
        )?;
        ensure_in_range("dc_offset_abs", self.dc_offset_abs, 0.0, 1.0)?;
        ensure_in_range("silent_ratio", self.silent_ratio, 0.0, 1.0)?;
        ensure_in_range("phase_correlation", self.phase_correlation, -1.0, 1.0)?;
        if self.channel_readings.is_empty() {
            return Err(LoudnessGuardError::EmptyChannelReadings);
        }
        let mut seen = BTreeSet::new();
        for reading in &self.channel_readings {
            reading.validate()?;
            if !seen.insert(reading.channel_label.clone()) {
                return Err(LoudnessGuardError::DuplicateChannelLabel(
                    reading.channel_label.clone(),
                ));
            }
        }
        Ok(())
    }

    pub fn total_clipped_samples(&self) -> u64 {
        self.channel_readings
            .iter()
            .fold(0u64, |acc, r| acc.saturating_add(r.clipped_samples))
    }

    pub fn total_inter_sample_overs(&self) -> u64 {
        self.channel_readings
            .iter()
            .fold(0u64, |acc, r| acc.saturating_add(r.inter_sample_overs))
    }

    pub fn channel_peak_imbalance_db(&self) -> f64 {
        if self.channel_readings.len() < 2 {
            return 0.0;
        }
        let mut min_peak = self.channel_readings[0].sample_peak_dbfs;
        let mut max_peak = self.channel_readings[0].sample_peak_dbfs;
        for reading in &self.channel_readings[1..] {
            if reading.sample_peak_dbfs < min_peak {
                min_peak = reading.sample_peak_dbfs;
            }
            if reading.sample_peak_dbfs > max_peak {
                max_peak = reading.sample_peak_dbfs;
            }
        }
        (max_peak - min_peak).max(0.0)
    }

    pub fn crest_factor_db(&self) -> f64 {
        (self.true_peak_dbtp - self.integrated_lufs).max(0.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComplianceSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ViolationKind {
    IntegratedLoudnessAboveMax,
    IntegratedLoudnessBelowMin,
    TruePeakExceeded,
    TruePeakAboveRecommended,
    CodecHeadroomInsufficient,
    SamplePeakExceeded,
    ShortTermMaxExceeded,
    MomentaryMaxExceeded,
    LoudnessRangeTooNarrow,
    LoudnessRangeTooWide,
    DcOffsetExceeded,
    ClippedSamplesDetected,
    InterSampleOversDetected,
    ExcessiveSilenceDetected,
    NegativePhaseCorrelation,
    ChannelPeakImbalance,
    ChannelTruePeakExceeded,
}

impl ViolationKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::IntegratedLoudnessAboveMax => "综合响度高于门限上限",
            Self::IntegratedLoudnessBelowMin => "综合响度低于门限下限",
            Self::TruePeakExceeded => "真峰值超出硬上限",
            Self::TruePeakAboveRecommended => "真峰值高于推荐安全值",
            Self::CodecHeadroomInsufficient => "有损编码余量不足",
            Self::SamplePeakExceeded => "采样峰值超出门限",
            Self::ShortTermMaxExceeded => "短期最大响度超限",
            Self::MomentaryMaxExceeded => "瞬时最大响度超限",
            Self::LoudnessRangeTooNarrow => "响度动态范围过窄",
            Self::LoudnessRangeTooWide => "响度动态范围过宽",
            Self::DcOffsetExceeded => "直流偏移超限",
            Self::ClippedSamplesDetected => "检测到数字削波采样",
            Self::InterSampleOversDetected => "检测到采样间真峰值溢出",
            Self::ExcessiveSilenceDetected => "静音占比过高",
            Self::NegativePhaseCorrelation => "相位相关性偏低",
            Self::ChannelPeakImbalance => "声道峰值失衡",
            Self::ChannelTruePeakExceeded => "单声道真峰值超限",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceFinding {
    pub kind: ViolationKind,
    pub severity: ComplianceSeverity,
    pub measured_value: String,
    pub threshold_value: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComplianceVerdict {
    Pass,
    PassWithWarnings,
    BlockExport,
}

impl ComplianceVerdict {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Pass => "合规通过",
            Self::PassWithWarnings => "告警放行",
            Self::BlockExport => "阻断导出",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuardEvaluationReport {
    pub stem_id: String,
    pub profile_id: String,
    pub standard_code: String,
    pub verdict: ComplianceVerdict,
    pub compliance_score_bps: u32,
    pub effective_true_peak_ceiling_dbtp: f64,
    pub integrated_delta_lu: f64,
    pub true_peak_headroom_db: f64,
    pub recommended_gain_adjustment_db: f64,
    pub requires_limiter: bool,
    pub safe_linear_gain_ceiling: f64,
    pub finding_counts: BTreeMap<ViolationKind, usize>,
    pub findings: Vec<ComplianceFinding>,
    pub fingerprint_hex: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalizationAction {
    NoChangeNeeded,
    ApplyPureGain,
    ApplyGainWithTruePeakLimiter,
    AttenuateToPeakCeilingOnly,
    RejectExceedsCompensationBounds,
}

impl NormalizationAction {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::NoChangeNeeded => "无需调整",
            Self::ApplyPureGain => "执行纯增益归一化",
            Self::ApplyGainWithTruePeakLimiter => "执行增益补偿并启用真峰值限幅器",
            Self::AttenuateToPeakCeilingOnly => "仅衰减至真峰值安全天花板",
            Self::RejectExceedsCompensationBounds => "超出增益补偿边界，拒绝自动修复",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NormalizationPlan {
    pub stem_id: String,
    pub profile_id: String,
    pub action: NormalizationAction,
    pub required_gain_db: f64,
    pub applied_gain_db: f64,
    pub predicted_integrated_lufs: f64,
    pub predicted_true_peak_dbtp: f64,
    pub predicted_limiter_reduction_db: f64,
    pub headroom_after_db: f64,
    pub steps_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BounceBatchEntry {
    pub measurement: ExportLoudnessMeasurement,
    pub profile_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BounceBatchAuditReport {
    pub total_entries: usize,
    pub passed_count: usize,
    pub warning_count: usize,
    pub blocked_count: usize,
    pub total_clipped_samples: u64,
    pub total_inter_sample_overs: u64,
    pub overall_verdict: ComplianceVerdict,
    pub average_score_bps: u32,
    pub worst_stem_id: Option<String>,
    pub violation_totals: BTreeMap<ViolationKind, usize>,
    pub entry_reports: BTreeMap<String, GuardEvaluationReport>,
    pub fingerprint_hex: String,
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_FLOOR_DB {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    let abs_val = linear.abs();
    if !abs_val.is_finite() || abs_val <= 1e-12 {
        return MIN_FLOOR_DB;
    }
    (20.0 * abs_val.log10()).max(MIN_FLOOR_DB)
}

pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

pub fn estimate_true_peak_4x_linear(samples: &[f64]) -> Result<f64, LoudnessGuardError> {
    if samples.is_empty() {
        return Err(LoudnessGuardError::EmptyPcmBuffer);
    }
    let mut max_peak = 0.0_f64;
    for (idx, sample) in samples.iter().enumerate() {
        if !sample.is_finite() {
            return Err(LoudnessGuardError::NonFiniteMetric(format!(
                "samples[{idx}]"
            )));
        }
        let abs_s = sample.abs();
        if abs_s > max_peak {
            max_peak = abs_s;
        }
    }
    if samples.len() < 4 {
        return Ok(max_peak);
    }
    for i in 1..(samples.len() - 2) {
        let p0 = samples[i - 1];
        let p1 = samples[i];
        let p2 = samples[i + 1];
        let p3 = samples[i + 2];
        for step in 1..4 {
            let t = f64::from(step) * 0.25;
            let interpolated = cubic_hermite(p0, p1, p2, p3, t).abs();
            if interpolated > max_peak {
                max_peak = interpolated;
            }
        }
    }
    Ok(max_peak)
}

pub fn compute_channel_metrics_from_pcm(
    channel_label: &str,
    samples: &[f64],
) -> Result<ChannelPeakReading, LoudnessGuardError> {
    if channel_label.trim().is_empty() {
        return Err(LoudnessGuardError::InvalidChannelLabel(String::from(
            channel_label,
        )));
    }
    if samples.is_empty() {
        return Err(LoudnessGuardError::EmptyPcmBuffer);
    }
    let mut sum = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut sample_peak = 0.0_f64;
    let mut clipped_samples = 0u64;
    for (idx, sample) in samples.iter().enumerate() {
        if !sample.is_finite() {
            return Err(LoudnessGuardError::NonFiniteMetric(format!("pcm[{idx}]")));
        }
        sum += *sample;
        sum_sq += (*sample) * (*sample);
        let abs_s = sample.abs();
        if abs_s > sample_peak {
            sample_peak = abs_s;
        }
        if abs_s >= 1.0 - EPSILON {
            clipped_samples = clipped_samples.saturating_add(1);
        }
    }
    let len_f64 = samples.len() as f64;
    let dc_offset = sum / len_f64;
    let rms = (sum_sq / len_f64).sqrt();
    let true_peak = estimate_true_peak_4x_linear(samples)?;
    let mut inter_sample_overs = 0u64;
    if samples.len() >= 4 {
        for i in 1..(samples.len() - 2) {
            let p0 = samples[i - 1];
            let p1 = samples[i];
            let p2 = samples[i + 1];
            let p3 = samples[i + 2];
            for step in 1..4 {
                let t = f64::from(step) * 0.25;
                if cubic_hermite(p0, p1, p2, p3, t).abs() > 1.0 + EPSILON {
                    inter_sample_overs = inter_sample_overs.saturating_add(1);
                }
            }
        }
    }
    let reading = ChannelPeakReading {
        channel_label: String::from(channel_label),
        sample_peak_dbfs: linear_to_db(sample_peak),
        true_peak_dbtp: linear_to_db(true_peak),
        rms_dbfs: linear_to_db(rms),
        dc_offset,
        clipped_samples,
        inter_sample_overs,
    };
    reading.validate()?;
    Ok(reading)
}

pub fn compute_integrated_lufs_from_blocks(
    momentary_blocks_lufs: &[f64],
) -> Result<f64, LoudnessGuardError> {
    if momentary_blocks_lufs.is_empty() {
        return Err(LoudnessGuardError::InsufficientLoudnessBlocks(0));
    }
    let mut abs_gated_energy = Vec::new();
    for (idx, block) in momentary_blocks_lufs.iter().enumerate() {
        if !block.is_finite() {
            return Err(LoudnessGuardError::NonFiniteMetric(format!(
                "momentary_blocks_lufs[{idx}]"
            )));
        }
        if *block >= ABSOLUTE_GATE_LUFS {
            abs_gated_energy.push(10.0_f64.powf((*block + 0.691) / 10.0));
        }
    }
    if abs_gated_energy.is_empty() {
        return Ok(MIN_FLOOR_DB);
    }
    let mean_abs_energy =
        abs_gated_energy.iter().copied().sum::<f64>() / (abs_gated_energy.len() as f64);
    let abs_mean_lufs = -0.691 + 10.0 * mean_abs_energy.log10();
    let rel_threshold = abs_mean_lufs + RELATIVE_GATE_OFFSET_LU;
    let mut rel_gated_energy = Vec::new();
    for block in momentary_blocks_lufs {
        if *block >= ABSOLUTE_GATE_LUFS && *block >= rel_threshold {
            rel_gated_energy.push(10.0_f64.powf((*block + 0.691) / 10.0));
        }
    }
    if rel_gated_energy.is_empty() {
        return Ok(abs_mean_lufs.max(MIN_FLOOR_DB));
    }
    let mean_rel_energy =
        rel_gated_energy.iter().copied().sum::<f64>() / (rel_gated_energy.len() as f64);
    Ok((-0.691 + 10.0 * mean_rel_energy.log10()).max(MIN_FLOOR_DB))
}

pub fn compute_simple_lra_lu(short_term_values: &[f64]) -> Result<f64, LoudnessGuardError> {
    if short_term_values.len() < 2 {
        return Err(LoudnessGuardError::InsufficientLoudnessBlocks(
            short_term_values.len(),
        ));
    }
    let mut abs_gated = Vec::new();
    for (idx, value) in short_term_values.iter().enumerate() {
        if !value.is_finite() {
            return Err(LoudnessGuardError::NonFiniteMetric(format!(
                "short_term_values[{idx}]"
            )));
        }
        if *value >= ABSOLUTE_GATE_LUFS {
            abs_gated.push(*value);
        }
    }
    if abs_gated.len() < 2 {
        return Ok(0.0);
    }
    let energy_sum: f64 = abs_gated
        .iter()
        .map(|v| 10.0_f64.powf((*v + 0.691) / 10.0))
        .sum();
    let mean_lufs = -0.691 + 10.0 * (energy_sum / (abs_gated.len() as f64)).log10();
    let rel_threshold = mean_lufs + LRA_RELATIVE_GATE_OFFSET_LU;
    let mut filtered: Vec<f64> = abs_gated
        .into_iter()
        .filter(|v| *v >= rel_threshold)
        .collect();
    if filtered.len() < 2 {
        return Ok(0.0);
    }
    filtered.sort_by(f64::total_cmp);
    let low_idx = ((filtered.len() - 1) as f64 * 0.10).round() as usize;
    let high_idx = ((filtered.len() - 1) as f64 * 0.95).round() as usize;
    Ok((filtered[high_idx] - filtered[low_idx]).max(0.0))
}

pub fn evaluate_export_compliance(
    measurement: &ExportLoudnessMeasurement,
    profile: &LoudnessTargetProfile,
) -> Result<GuardEvaluationReport, LoudnessGuardError> {
    profile.validate()?;
    measurement.validate()?;

    let effective_tp_ceiling = profile.effective_true_peak_ceiling_dbtp(measurement.format);
    let integrated_delta_lu = measurement.integrated_lufs - profile.target_integrated_lufs;
    let true_peak_headroom_db = effective_tp_ceiling - measurement.true_peak_dbtp;
    let recommended_gain_adjustment_db =
        profile.target_integrated_lufs - measurement.integrated_lufs;
    let predicted_tp_after_gain = measurement.true_peak_dbtp + recommended_gain_adjustment_db;
    let requires_limiter = predicted_tp_after_gain > effective_tp_ceiling + EPSILON;
    let safe_linear_gain_ceiling = db_to_linear(true_peak_headroom_db);

    let mut findings = Vec::new();
    let mut finding_counts: BTreeMap<ViolationKind, usize> = BTreeMap::new();
    let mut record = |finding: ComplianceFinding| {
        let count = finding_counts.entry(finding.kind).or_insert(0);
        *count = count.saturating_add(1);
        findings.push(finding);
    };

    let min_lufs = profile.min_integrated_lufs();
    let max_lufs = profile.max_integrated_lufs();
    if measurement.integrated_lufs > max_lufs + EPSILON {
        record(ComplianceFinding {
            kind: ViolationKind::IntegratedLoudnessAboveMax,
            severity: ComplianceSeverity::Error,
            measured_value: format!("{:.2} LUFS", measurement.integrated_lufs),
            threshold_value: format!("<= {:.2} LUFS", max_lufs),
            message_zh: format!(
                "综合响度 {:.2} LUFS 高于目标上限 {:.2} LUFS（超出 {:.2} LU）",
                measurement.integrated_lufs,
                max_lufs,
                measurement.integrated_lufs - max_lufs
            ),
        });
    } else if measurement.integrated_lufs < min_lufs - EPSILON {
        record(ComplianceFinding {
            kind: ViolationKind::IntegratedLoudnessBelowMin,
            severity: if profile.strict_mode {
                ComplianceSeverity::Error
            } else {
                ComplianceSeverity::Warning
            },
            measured_value: format!("{:.2} LUFS", measurement.integrated_lufs),
            threshold_value: format!(">= {:.2} LUFS", min_lufs),
            message_zh: format!(
                "综合响度 {:.2} LUFS 低于目标下限 {:.2} LUFS（不足 {:.2} LU）",
                measurement.integrated_lufs,
                min_lufs,
                min_lufs - measurement.integrated_lufs
            ),
        });
    }

    if measurement.true_peak_dbtp > profile.max_true_peak_dbtp + EPSILON {
        record(ComplianceFinding {
            kind: ViolationKind::TruePeakExceeded,
            severity: ComplianceSeverity::Error,
            measured_value: format!("{:.2} dBTP", measurement.true_peak_dbtp),
            threshold_value: format!("<= {:.2} dBTP", profile.max_true_peak_dbtp),
            message_zh: format!(
                "真峰值 {:.2} dBTP 超出硬上限 {:.2} dBTP",
                measurement.true_peak_dbtp, profile.max_true_peak_dbtp
            ),
        });
    } else if measurement.true_peak_dbtp > effective_tp_ceiling + EPSILON {
        record(ComplianceFinding {
            kind: ViolationKind::CodecHeadroomInsufficient,
            severity: if profile.strict_mode {
                ComplianceSeverity::Error
            } else {
                ComplianceSeverity::Warning
            },
            measured_value: format!("{:.2} dBTP", measurement.true_peak_dbtp),
            threshold_value: format!("<= {:.2} dBTP", effective_tp_ceiling),
            message_zh: format!(
                "导出格式 {} 为有损编码，建议真峰值不高于 {:.2} dBTP，当前为 {:.2} dBTP",
                measurement.format.as_code(),
                effective_tp_ceiling,
                measurement.true_peak_dbtp
            ),
        });
    } else if measurement.true_peak_dbtp > profile.recommended_true_peak_dbtp + EPSILON {
        record(ComplianceFinding {
            kind: ViolationKind::TruePeakAboveRecommended,
            severity: ComplianceSeverity::Info,
            measured_value: format!("{:.2} dBTP", measurement.true_peak_dbtp),
            threshold_value: format!("<= {:.2} dBTP", profile.recommended_true_peak_dbtp),
            message_zh: format!(
                "真峰值 {:.2} dBTP 高于推荐安全值 {:.2} dBTP，建议预留额外余量",
                measurement.true_peak_dbtp, profile.recommended_true_peak_dbtp
            ),
        });
    }

    if let Some(max_sp) = profile.max_sample_peak_dbfs
        && measurement.sample_peak_dbfs > max_sp + EPSILON
    {
        record(ComplianceFinding {
            kind: ViolationKind::SamplePeakExceeded,
            severity: ComplianceSeverity::Error,
            measured_value: format!("{:.2} dBFS", measurement.sample_peak_dbfs),
            threshold_value: format!("<= {:.2} dBFS", max_sp),
            message_zh: format!(
                "采样峰值 {:.2} dBFS 超出上限 {:.2} dBFS",
                measurement.sample_peak_dbfs, max_sp
            ),
        });
    }

    if let Some(max_st) = profile.max_short_term_lufs
        && measurement.short_term_max_lufs > max_st + EPSILON
    {
        record(ComplianceFinding {
            kind: ViolationKind::ShortTermMaxExceeded,
            severity: ComplianceSeverity::Warning,
            measured_value: format!("{:.2} LUFS", measurement.short_term_max_lufs),
            threshold_value: format!("<= {:.2} LUFS", max_st),
            message_zh: format!(
                "短期最大响度 {:.2} LUFS 超出参考上限 {:.2} LUFS",
                measurement.short_term_max_lufs, max_st
            ),
        });
    }

    if let Some(max_mom) = profile.max_momentary_lufs
        && measurement.momentary_max_lufs > max_mom + EPSILON
    {
        record(ComplianceFinding {
            kind: ViolationKind::MomentaryMaxExceeded,
            severity: ComplianceSeverity::Warning,
            measured_value: format!("{:.2} LUFS", measurement.momentary_max_lufs),
            threshold_value: format!("<= {:.2} LUFS", max_mom),
            message_zh: format!(
                "瞬时最大响度 {:.2} LUFS 超出参考上限 {:.2} LUFS",
                measurement.momentary_max_lufs, max_mom
            ),
        });
    }

    if measurement.loudness_range_lu < profile.min_lra_lu - EPSILON {
        record(ComplianceFinding {
            kind: ViolationKind::LoudnessRangeTooNarrow,
            severity: ComplianceSeverity::Warning,
            measured_value: format!("{:.2} LU", measurement.loudness_range_lu),
            threshold_value: format!(">= {:.2} LU", profile.min_lra_lu),
            message_zh: format!(
                "响度动态范围 {:.2} LU 过窄，存在过度压缩风险",
                measurement.loudness_range_lu
            ),
        });
    } else if measurement.loudness_range_lu > profile.max_lra_lu + EPSILON {
        record(ComplianceFinding {
            kind: ViolationKind::LoudnessRangeTooWide,
            severity: ComplianceSeverity::Warning,
            measured_value: format!("{:.2} LU", measurement.loudness_range_lu),
            threshold_value: format!("<= {:.2} LU", profile.max_lra_lu),
            message_zh: format!(
                "响度动态范围 {:.2} LU 过宽，建议核查弱段可读性",
                measurement.loudness_range_lu
            ),
        });
    }

    if measurement.dc_offset_abs > profile.max_dc_offset_abs + EPSILON {
        record(ComplianceFinding {
            kind: ViolationKind::DcOffsetExceeded,
            severity: ComplianceSeverity::Warning,
            measured_value: format!("{:.5}", measurement.dc_offset_abs),
            threshold_value: format!("<= {:.5}", profile.max_dc_offset_abs),
            message_zh: format!(
                "直流偏移量 {:.5} 超出允许上限 {:.5}",
                measurement.dc_offset_abs, profile.max_dc_offset_abs
            ),
        });
    }

    let total_clipped = measurement.total_clipped_samples();
    if total_clipped > 0 {
        record(ComplianceFinding {
            kind: ViolationKind::ClippedSamplesDetected,
            severity: ComplianceSeverity::Error,
            measured_value: format!("{total_clipped} 采样"),
            threshold_value: String::from("0 采样"),
            message_zh: format!("检测到 {total_clipped} 个数字削波采样点"),
        });
    }

    let total_overs = measurement.total_inter_sample_overs();
    if total_overs > 0 {
        record(ComplianceFinding {
            kind: ViolationKind::InterSampleOversDetected,
            severity: if profile.strict_mode {
                ComplianceSeverity::Error
            } else {
                ComplianceSeverity::Warning
            },
            measured_value: format!("{total_overs} 采样"),
            threshold_value: String::from("0 采样"),
            message_zh: format!("检测到 {total_overs} 处采样间真峰值溢出"),
        });
    }

    if measurement.silent_ratio > profile.max_silent_ratio + EPSILON {
        record(ComplianceFinding {
            kind: ViolationKind::ExcessiveSilenceDetected,
            severity: ComplianceSeverity::Warning,
            measured_value: format!("{:.1}%", measurement.silent_ratio * 100.0),
            threshold_value: format!("<= {:.1}%", profile.max_silent_ratio * 100.0),
            message_zh: format!(
                "静音时长占比 {:.1}% 超出阈值 {:.1}%",
                measurement.silent_ratio * 100.0,
                profile.max_silent_ratio * 100.0
            ),
        });
    }

    if measurement.phase_correlation < profile.min_phase_correlation - EPSILON {
        record(ComplianceFinding {
            kind: ViolationKind::NegativePhaseCorrelation,
            severity: ComplianceSeverity::Warning,
            measured_value: format!("{:.3}", measurement.phase_correlation),
            threshold_value: format!(">= {:.3}", profile.min_phase_correlation),
            message_zh: format!(
                "立体声相位相关性 {:.3} 低于安全下限 {:.3}，单声道合并可能出现抵消",
                measurement.phase_correlation, profile.min_phase_correlation
            ),
        });
    }

    let imbalance_db = measurement.channel_peak_imbalance_db();
    if imbalance_db > profile.max_channel_peak_imbalance_db + EPSILON {
        record(ComplianceFinding {
            kind: ViolationKind::ChannelPeakImbalance,
            severity: ComplianceSeverity::Warning,
            measured_value: format!("{imbalance_db:.2} dB"),
            threshold_value: format!("<= {:.2} dB", profile.max_channel_peak_imbalance_db),
            message_zh: format!(
                "声道间峰值差 {imbalance_db:.2} dB 超出平衡上限 {:.2} dB",
                profile.max_channel_peak_imbalance_db
            ),
        });
    }

    for reading in &measurement.channel_readings {
        if reading.true_peak_dbtp > effective_tp_ceiling + EPSILON {
            record(ComplianceFinding {
                kind: ViolationKind::ChannelTruePeakExceeded,
                severity: if profile.strict_mode {
                    ComplianceSeverity::Error
                } else {
                    ComplianceSeverity::Warning
                },
                measured_value: format!("{:.2} dBTP", reading.true_peak_dbtp),
                threshold_value: format!("<= {:.2} dBTP", effective_tp_ceiling),
                message_zh: format!(
                    "声道 \"{}\" 真峰值 {:.2} dBTP 超出当前格式有效天花板 {:.2} dBTP",
                    reading.channel_label, reading.true_peak_dbtp, effective_tp_ceiling
                ),
            });
        }
    }

    let mut error_count = 0u32;
    let mut warning_count = 0u32;
    let mut info_count = 0u32;
    for finding in &findings {
        match finding.severity {
            ComplianceSeverity::Error => error_count = error_count.saturating_add(1),
            ComplianceSeverity::Warning => warning_count = warning_count.saturating_add(1),
            ComplianceSeverity::Info => info_count = info_count.saturating_add(1),
        }
    }

    let verdict = if error_count > 0 {
        ComplianceVerdict::BlockExport
    } else if warning_count > 0 {
        ComplianceVerdict::PassWithWarnings
    } else {
        ComplianceVerdict::Pass
    };

    let penalty = error_count
        .saturating_mul(2500)
        .saturating_add(warning_count.saturating_mul(600))
        .saturating_add(info_count.saturating_mul(150));
    let compliance_score_bps = 10_000u32.saturating_sub(penalty);

    let fp_payload = format!(
        "{}|{}|{}|{}|{}|{:.3}|{:.3}|{:.3}",
        measurement.stem_id,
        profile.profile_id,
        profile.standard.as_code(),
        verdict.label_zh(),
        compliance_score_bps,
        measurement.integrated_lufs,
        measurement.true_peak_dbtp,
        effective_tp_ceiling
    );
    let fingerprint_hex = format!("{:016x}", compute_fnv1a_64(fp_payload.as_bytes()));

    Ok(GuardEvaluationReport {
        stem_id: measurement.stem_id.clone(),
        profile_id: profile.profile_id.clone(),
        standard_code: String::from(profile.standard.as_code()),
        verdict,
        compliance_score_bps,
        effective_true_peak_ceiling_dbtp: effective_tp_ceiling,
        integrated_delta_lu,
        true_peak_headroom_db,
        recommended_gain_adjustment_db,
        requires_limiter,
        safe_linear_gain_ceiling,
        finding_counts,
        findings,
        fingerprint_hex,
    })
}

pub fn build_normalization_plan(
    measurement: &ExportLoudnessMeasurement,
    profile: &LoudnessTargetProfile,
) -> Result<NormalizationPlan, LoudnessGuardError> {
    profile.validate()?;
    measurement.validate()?;

    let ceiling_dbtp = profile.effective_true_peak_ceiling_dbtp(measurement.format);
    let required_gain_db = profile.target_integrated_lufs - measurement.integrated_lufs;
    let mut steps_zh = Vec::new();

    if required_gain_db.abs() <= profile.integrated_tolerance_lu
        && measurement.true_peak_dbtp <= ceiling_dbtp + EPSILON
    {
        steps_zh.push(String::from(
            "当前综合响度与真峰值均在允许范围内，无需执行自动调整",
        ));
        return Ok(NormalizationPlan {
            stem_id: measurement.stem_id.clone(),
            profile_id: profile.profile_id.clone(),
            action: NormalizationAction::NoChangeNeeded,
            required_gain_db,
            applied_gain_db: 0.0,
            predicted_integrated_lufs: measurement.integrated_lufs,
            predicted_true_peak_dbtp: measurement.true_peak_dbtp,
            predicted_limiter_reduction_db: 0.0,
            headroom_after_db: ceiling_dbtp - measurement.true_peak_dbtp,
            steps_zh,
        });
    }

    if required_gain_db < profile.min_gain_compensation_db
        || required_gain_db > profile.max_gain_compensation_db
    {
        steps_zh.push(format!(
            "所需增益补偿 {:.2} dB 超出允许区间 [{:.2} dB, {:.2} dB]，请人工复核混音电平",
            required_gain_db, profile.min_gain_compensation_db, profile.max_gain_compensation_db
        ));
        return Ok(NormalizationPlan {
            stem_id: measurement.stem_id.clone(),
            profile_id: profile.profile_id.clone(),
            action: NormalizationAction::RejectExceedsCompensationBounds,
            required_gain_db,
            applied_gain_db: 0.0,
            predicted_integrated_lufs: measurement.integrated_lufs,
            predicted_true_peak_dbtp: measurement.true_peak_dbtp,
            predicted_limiter_reduction_db: 0.0,
            headroom_after_db: ceiling_dbtp - measurement.true_peak_dbtp,
            steps_zh,
        });
    }

    let predicted_tp = measurement.true_peak_dbtp + required_gain_db;
    if predicted_tp <= ceiling_dbtp + EPSILON {
        steps_zh.push(format!(
            "施加纯增益 {:.2} dB（线性倍率 {:.4}）",
            required_gain_db,
            db_to_linear(required_gain_db)
        ));
        steps_zh.push(format!(
            "复核导出真峰值 {:.2} dBTP 低于天花板 {:.2} dBTP",
            predicted_tp, ceiling_dbtp
        ));
        return Ok(NormalizationPlan {
            stem_id: measurement.stem_id.clone(),
            profile_id: profile.profile_id.clone(),
            action: NormalizationAction::ApplyPureGain,
            required_gain_db,
            applied_gain_db: required_gain_db,
            predicted_integrated_lufs: measurement.integrated_lufs + required_gain_db,
            predicted_true_peak_dbtp: predicted_tp,
            predicted_limiter_reduction_db: 0.0,
            headroom_after_db: ceiling_dbtp - predicted_tp,
            steps_zh,
        });
    }

    let overshoot_db = predicted_tp - ceiling_dbtp;
    if profile.strict_mode && overshoot_db > 3.0 {
        let safe_gain_db = ceiling_dbtp - measurement.true_peak_dbtp;
        let predicted_lufs = measurement.integrated_lufs + safe_gain_db;
        steps_zh.push(format!(
            "严格模式下所需限幅量 {:.2} dB 超过 3.00 dB，降级为峰值对齐增益 {:.2} dB",
            overshoot_db, safe_gain_db
        ));
        steps_zh.push(format!(
            "调整后预计综合响度 {:.2} LUFS，建议人工微调总线压缩后重新导出",
            predicted_lufs
        ));
        return Ok(NormalizationPlan {
            stem_id: measurement.stem_id.clone(),
            profile_id: profile.profile_id.clone(),
            action: NormalizationAction::AttenuateToPeakCeilingOnly,
            required_gain_db,
            applied_gain_db: safe_gain_db,
            predicted_integrated_lufs: predicted_lufs,
            predicted_true_peak_dbtp: ceiling_dbtp,
            predicted_limiter_reduction_db: 0.0,
            headroom_after_db: 0.0,
            steps_zh,
        });
    }

    steps_zh.push(format!(
        "先施加 {:.2} dB 响度对齐增益（线性倍率 {:.4}）",
        required_gain_db,
        db_to_linear(required_gain_db)
    ));
    steps_zh.push(format!(
        "再串联真峰值限幅器，天花板设为 {:.2} dBTP（预计压限 {:.2} dB）",
        ceiling_dbtp, overshoot_db
    ));
    Ok(NormalizationPlan {
        stem_id: measurement.stem_id.clone(),
        profile_id: profile.profile_id.clone(),
        action: NormalizationAction::ApplyGainWithTruePeakLimiter,
        required_gain_db,
        applied_gain_db: required_gain_db,
        predicted_integrated_lufs: measurement.integrated_lufs + required_gain_db,
        predicted_true_peak_dbtp: ceiling_dbtp,
        predicted_limiter_reduction_db: overshoot_db,
        headroom_after_db: 0.0,
        steps_zh,
    })
}

pub fn enforce_strict_guard(
    measurement: &ExportLoudnessMeasurement,
    profile: &LoudnessTargetProfile,
) -> Result<GuardEvaluationReport, LoudnessGuardError> {
    let report = evaluate_export_compliance(measurement, profile)?;
    if report.verdict == ComplianceVerdict::BlockExport {
        let reasons: Vec<String> = report
            .findings
            .iter()
            .filter(|f| f.severity == ComplianceSeverity::Error)
            .map(|f| f.message_zh.clone())
            .collect();
        return Err(LoudnessGuardError::StrictModeBlocked(reasons.join("；")));
    }
    Ok(report)
}

pub fn audit_bounce_batch(
    entries: &[BounceBatchEntry],
    registry: &StandardPresetRegistry,
) -> Result<BounceBatchAuditReport, LoudnessGuardError> {
    if entries.is_empty() {
        return Err(LoudnessGuardError::EmptyBatch);
    }
    let mut entry_reports = BTreeMap::new();
    let mut violation_totals: BTreeMap<ViolationKind, usize> = BTreeMap::new();
    let mut passed_count = 0usize;
    let mut warning_count = 0usize;
    let mut blocked_count = 0usize;
    let mut total_clipped_samples = 0u64;
    let mut total_inter_sample_overs = 0u64;
    let mut score_sum = 0u64;
    let mut worst_score = u32::MAX;
    let mut worst_stem_id = None;

    for entry in entries {
        if entry_reports.contains_key(&entry.measurement.stem_id) {
            return Err(LoudnessGuardError::DuplicateStemId(
                entry.measurement.stem_id.clone(),
            ));
        }
        let profile = registry
            .get(&entry.profile_id)
            .ok_or_else(|| LoudnessGuardError::ProfileNotFound(entry.profile_id.clone()))?;
        let report = evaluate_export_compliance(&entry.measurement, profile)?;
        match report.verdict {
            ComplianceVerdict::Pass => passed_count = passed_count.saturating_add(1),
            ComplianceVerdict::PassWithWarnings => warning_count = warning_count.saturating_add(1),
            ComplianceVerdict::BlockExport => blocked_count = blocked_count.saturating_add(1),
        }
        total_clipped_samples =
            total_clipped_samples.saturating_add(entry.measurement.total_clipped_samples());
        total_inter_sample_overs =
            total_inter_sample_overs.saturating_add(entry.measurement.total_inter_sample_overs());
        score_sum = score_sum.saturating_add(u64::from(report.compliance_score_bps));
        if report.compliance_score_bps < worst_score {
            worst_score = report.compliance_score_bps;
            worst_stem_id = Some(report.stem_id.clone());
        }
        for (kind, count) in &report.finding_counts {
            let total = violation_totals.entry(*kind).or_insert(0);
            *total = total.saturating_add(*count);
        }
        entry_reports.insert(report.stem_id.clone(), report);
    }

    let overall_verdict = if blocked_count > 0 {
        ComplianceVerdict::BlockExport
    } else if warning_count > 0 {
        ComplianceVerdict::PassWithWarnings
    } else {
        ComplianceVerdict::Pass
    };
    let total_entries = entries.len();
    let average_score_bps = (score_sum / (total_entries as u64)) as u32;

    let mut fp_parts = Vec::new();
    for (stem_id, report) in &entry_reports {
        fp_parts.push(format!("{stem_id}:{}", report.fingerprint_hex));
    }
    let fingerprint_hex = format!("{:016x}", compute_fnv1a_64(fp_parts.join(";").as_bytes()));

    Ok(BounceBatchAuditReport {
        total_entries,
        passed_count,
        warning_count,
        blocked_count,
        total_clipped_samples,
        total_inter_sample_overs,
        overall_verdict,
        average_score_bps,
        worst_stem_id,
        violation_totals,
        entry_reports,
        fingerprint_hex,
    })
}

pub fn render_batch_summary_zh(report: &BounceBatchAuditReport) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "并轨导出响度合规总览：结论={}，分轨数={}，通过={}，告警={}，阻断={}，平均分={} bps，指纹={}",
        report.overall_verdict.label_zh(),
        report.total_entries,
        report.passed_count,
        report.warning_count,
        report.blocked_count,
        report.average_score_bps,
        report.fingerprint_hex
    ));
    for (stem_id, entry) in &report.entry_reports {
        lines.push(format!(
            "- {stem_id} [{}]: 结论={}，评分={} bps，响度偏差={:+.2} LU，峰值余量={:+.2} dB，建议增益={:+.2} dB",
            entry.profile_id,
            entry.verdict.label_zh(),
            entry.compliance_score_bps,
            entry.integrated_delta_lu,
            entry.true_peak_headroom_db,
            entry.recommended_gain_adjustment_db
        ));
    }
    lines.join("\n")
}

fn cubic_hermite(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let a = -0.5 * p0 + 1.5 * p1 - 1.5 * p2 + 0.5 * p3;
    let b = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
    let c = -0.5 * p0 + 0.5 * p2;
    let d = p1;
    ((a * t + b) * t + c) * t + d
}

fn validate_identifier(
    value: &str,
    max_len: usize,
    is_profile: bool,
) -> Result<(), LoudnessGuardError> {
    let trimmed = value.trim();
    let invalid = trimmed.is_empty()
        || trimmed.len() != value.len()
        || trimmed.len() > max_len
        || !trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '.');
    if invalid {
        if is_profile {
            return Err(LoudnessGuardError::InvalidProfileId(String::from(value)));
        }
        return Err(LoudnessGuardError::InvalidStemId(String::from(value)));
    }
    Ok(())
}

fn ensure_in_range(field: &str, value: f64, min: f64, max: f64) -> Result<(), LoudnessGuardError> {
    if !value.is_finite() {
        return Err(LoudnessGuardError::NonFiniteMetric(String::from(field)));
    }
    if value < min - EPSILON || value > max + EPSILON {
        return Err(LoudnessGuardError::MetricOutOfRange {
            field: String::from(field),
            value: format!("{value:.4}"),
            min_desc: format!("{min:.4}"),
            max_desc: format!("{max:.4}"),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
