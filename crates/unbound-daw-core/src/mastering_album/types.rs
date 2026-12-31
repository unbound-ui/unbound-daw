use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::AudioAssetId;

use super::qc_report::AlbumComplianceReport;

pub const MASTERING_ALBUM_EXTENSION_KEY: &str = "mastering_album_v1";
pub const MASTERING_ALBUM_SCHEMA_VERSION: u32 = 1;
pub const MAX_ALBUM_TRACKS: usize = 99;
pub const RED_BOOK_FPS: u32 = 75;
pub const RED_BOOK_FIRST_TRACK_MIN_PRE_GAP_CD_FRAMES: u64 = 150;
pub const RED_BOOK_MIN_TRACK_DURATION_CD_FRAMES: u64 = 300;
pub const RED_BOOK_MAX_ALBUM_DURATION_CD_FRAMES: u64 = 79 * 60 * 75 + 59 * 75 + 74;
pub const DEFAULT_PRE_GAP_MS: u64 = 2_000;
pub const MAX_PRE_GAP_MS: u64 = 60_000;
pub const MIN_TRACK_TRIM_GAIN_DB: f64 = -24.0;
pub const MAX_TRACK_TRIM_GAIN_DB: f64 = 12.0;
pub const DEFAULT_ALBUM_SAMPLE_RATE_HZ: u32 = 44_100;
pub const MIN_ALBUM_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_ALBUM_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct MsfTimecode {
    pub minutes: u16,
    pub seconds: u8,
    pub frames: u8,
}

impl MsfTimecode {
    pub fn new(minutes: u16, seconds: u8, frames: u8) -> Result<Self, MasteringAlbumError> {
        if seconds >= 60 || frames >= RED_BOOK_FPS as u8 {
            return Err(MasteringAlbumError::InvalidTimecode {
                minutes,
                seconds,
                frames,
            });
        }
        Ok(Self {
            minutes,
            seconds,
            frames,
        })
    }

    pub fn from_cd_frames(total_cd_frames: u64) -> Result<Self, MasteringAlbumError> {
        let frames_per_second = u64::from(RED_BOOK_FPS);
        let frames_per_minute = frames_per_second * 60;
        let minutes_u64 = total_cd_frames / frames_per_minute;
        let minutes =
            u16::try_from(minutes_u64).map_err(|_| MasteringAlbumError::InvalidTimecode {
                minutes: u16::MAX,
                seconds: 59,
                frames: 74,
            })?;
        let rem_after_min = total_cd_frames % frames_per_minute;
        let seconds = (rem_after_min / frames_per_second) as u8;
        let frames = (rem_after_min % frames_per_second) as u8;
        Ok(Self {
            minutes,
            seconds,
            frames,
        })
    }

    #[must_use]
    pub fn to_cd_frames(self) -> u64 {
        let fps = u64::from(RED_BOOK_FPS);
        u64::from(self.minutes) * 60 * fps + u64::from(self.seconds) * fps + u64::from(self.frames)
    }

    pub fn from_sample_frames(
        sample_frames: u64,
        sample_rate_hz: u32,
    ) -> Result<Self, MasteringAlbumError> {
        let cd_frames = sample_frames_to_cd_frames(sample_frames, sample_rate_hz)?;
        Self::from_cd_frames(cd_frames)
    }

    pub fn to_sample_frames(self, sample_rate_hz: u32) -> Result<u64, MasteringAlbumError> {
        cd_frames_to_sample_frames(self.to_cd_frames(), sample_rate_hz)
    }

    #[must_use]
    pub fn format_mm_ss_ff(self) -> String {
        format!("{:02}:{:02}:{:02}", self.minutes, self.seconds, self.frames)
    }
}

impl fmt::Display for MsfTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:02}:{:02}:{:02}",
            self.minutes, self.seconds, self.frames
        )
    }
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), MasteringAlbumError> {
    if !(MIN_ALBUM_SAMPLE_RATE_HZ..=MAX_ALBUM_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(MasteringAlbumError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

pub fn sample_frames_to_cd_frames(
    sample_frames: u64,
    sample_rate_hz: u32,
) -> Result<u64, MasteringAlbumError> {
    validate_sample_rate(sample_rate_hz)?;
    let sr = u128::from(sample_rate_hz);
    let num = u128::from(sample_frames)
        .saturating_mul(u128::from(RED_BOOK_FPS))
        .saturating_add(sr / 2);
    let cd_frames = num / sr;
    u64::try_from(cd_frames).map_err(|_| MasteringAlbumError::InvalidSampleRate { sample_rate_hz })
}

pub fn cd_frames_to_sample_frames(
    cd_frames: u64,
    sample_rate_hz: u32,
) -> Result<u64, MasteringAlbumError> {
    validate_sample_rate(sample_rate_hz)?;
    let fps = u128::from(RED_BOOK_FPS);
    let num = u128::from(cd_frames)
        .saturating_mul(u128::from(sample_rate_hz))
        .saturating_add(fps / 2);
    let samples = num / fps;
    u64::try_from(samples).map_err(|_| MasteringAlbumError::InvalidSampleRate { sample_rate_hz })
}

pub fn ms_to_sample_frames(ms: u64, sample_rate_hz: u32) -> Result<u64, MasteringAlbumError> {
    validate_sample_rate(sample_rate_hz)?;
    let num = u128::from(ms)
        .saturating_mul(u128::from(sample_rate_hz))
        .saturating_add(500);
    let samples = num / 1_000;
    u64::try_from(samples).map_err(|_| MasteringAlbumError::InvalidSampleRate { sample_rate_hz })
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum DeliveryMedium {
    #[default]
    RedBookCd,
    DigitalAlbum,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum CrossfadeCurveKind {
    #[default]
    EqualPowerCosine,
    Linear,
    SCurve,
    Logarithmic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PqMarkerKind {
    AlbumStart,
    TrackPreGapStart,
    TrackStart,
    SubIndex(u8),
    TrackEnd,
    AlbumEnd,
    HiddenTrackSplit,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PqMarker {
    pub sample_frame: u64,
    pub timecode: MsfTimecode,
    pub track_number: u8,
    pub index_number: u8,
    pub kind: PqMarkerKind,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlbumTrackEntry {
    pub slot_id: u64,
    pub track_number: u8,
    pub title: String,
    pub performer: String,
    pub songwriter: String,
    pub composer: String,
    pub arranger: String,
    #[serde(default)]
    pub message: String,
    pub isrc: Option<String>,
    pub audio_asset_id: Option<AudioAssetId>,
    pub trim_start_frames: u64,
    pub trim_end_frames: u64,
    pub trim_gain_db: f64,
    pub pre_gap_frames: u64,
    pub crossfade_overlap_frames: u64,
    pub crossfade_curve: CrossfadeCurveKind,
}

impl AlbumTrackEntry {
    #[must_use]
    pub fn duration_frames(&self) -> u64 {
        self.trim_end_frames.saturating_sub(self.trim_start_frames)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AlbumMetadata {
    pub album_title: String,
    pub album_artist: String,
    pub upc_ean: Option<String>,
    pub catalog_number: String,
    pub genre_code: u16,
    pub language_code: u8,
    pub copyright_notice: String,
}

impl Default for AlbumMetadata {
    fn default() -> Self {
        Self {
            album_title: String::new(),
            album_artist: String::new(),
            upc_ean: None,
            catalog_number: String::new(),
            genre_code: 0,
            language_code: 0x09,
            copyright_notice: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MasteringAlbumProjectState {
    pub medium: DeliveryMedium,
    pub sample_rate_hz: u32,
    pub metadata: AlbumMetadata,
    pub tracks: Vec<AlbumTrackEntry>,
    pub custom_pq_markers: Vec<PqMarker>,
    pub last_qc_report: Option<AlbumComplianceReport>,
}

impl Default for MasteringAlbumProjectState {
    fn default() -> Self {
        Self {
            medium: DeliveryMedium::RedBookCd,
            sample_rate_hz: DEFAULT_ALBUM_SAMPLE_RATE_HZ,
            metadata: AlbumMetadata::default(),
            tracks: Vec::new(),
            custom_pq_markers: Vec::new(),
            last_qc_report: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MasteringAlbumError {
    #[error("采样率无效：{sample_rate_hz} Hz，允许范围为 8000 至 384000 Hz")]
    InvalidSampleRate { sample_rate_hz: u32 },
    #[error("时间码无效：{minutes:02}:{seconds:02}:{frames:02}")]
    InvalidTimecode {
        minutes: u16,
        seconds: u8,
        frames: u8,
    },
    #[error("专辑曲目数量超出上限：{count} 首，最多支持 {max} 首")]
    TooManyTracks { count: usize, max: usize },
    #[error("专辑至少需要包含一首曲目")]
    EmptyAlbum,
    #[error("曲目槽位编号重复：{slot_id}")]
    DuplicateSlotId { slot_id: u64 },
    #[error("未找到指定曲目槽位：{slot_id}")]
    TrackNotFound { slot_id: u64 },
    #[error("曲目索引越界：{index}，当前共有 {len} 首曲目")]
    InvalidTrackIndex { index: usize, len: usize },
    #[error("曲目编号无效：{track_number}，允许范围为 1 至 99")]
    InvalidTrackNumber { track_number: u8 },
    #[error("第 {track_number} 首曲目裁剪区间无效：起始 {start_frames} 必须小于结束 {end_frames}")]
    InvalidTrimRange {
        track_number: u8,
        start_frames: u64,
        end_frames: u64,
    },
    #[error("第 {track_number} 首曲目增益微调超出范围：{gain_db}")]
    InvalidTrimGainDb { track_number: u8, gain_db: String },
    #[error(
        "第 {track_number} 首曲目前静音间隔超出上限：{pre_gap_frames} 采样帧，上限为 {max_frames}"
    )]
    PreGapExceedsLimit {
        track_number: u8,
        pre_gap_frames: u64,
        max_frames: u64,
    },
    #[error("第 {track_number} 首曲目不能同时启用曲间静音与交叉淡化")]
    PreGapCrossfadeConflict { track_number: u8 },
    #[error("首曲目不允许设置交叉淡化重叠")]
    FirstTrackCannotCrossfade,
    #[error(
        "第 {track_number} 首曲目交叉淡化长度 {overlap_frames} 超出相邻曲目允许上限 {max_overlap_frames}"
    )]
    CrossfadeExceedsTrackDuration {
        track_number: u8,
        overlap_frames: u64,
        max_overlap_frames: u64,
    },
    #[error("国际标准录音编码格式无效（{raw}）：{reason}")]
    InvalidIsrc { raw: String, reason: String },
    #[error("专辑内存在重复的国际标准录音编码：{isrc}")]
    DuplicateIsrc { isrc: String },
    #[error("媒体目录条码格式无效（{raw}）：{reason}")]
    InvalidUpcEan { raw: String, reason: String },
    #[error("首曲前静音时长不足：当前 {actual_cd_frames} 帧，标准要求至少 {required_cd_frames} 帧")]
    FirstTrackPreGapTooShort {
        actual_cd_frames: u64,
        required_cd_frames: u64,
    },
    #[error(
        "第 {track_number} 首曲目时长不足：当前 {actual_cd_frames} 帧，标准要求至少 {required_cd_frames} 帧"
    )]
    TrackDurationTooShort {
        track_number: u8,
        actual_cd_frames: u64,
        required_cd_frames: u64,
    },
    #[error("实体光盘总时长超出上限：当前 {actual}，上限为 {max}")]
    RedBookDurationExceeded {
        actual: MsfTimecode,
        max: MsfTimecode,
    },
    #[error("音轨标记时间顺序非单调递增：前一帧 {prev_frame}，后一帧 {next_frame}")]
    PqMarkersNotMonotonic { prev_frame: u64, next_frame: u64 },
    #[error("第 {track_number} 首曲目的子索引编号无效：{index_number}，允许范围为 2 至 99")]
    InvalidSubIndex { track_number: u8, index_number: u8 },
    #[error("音频镜像校验摘要无效：{reason}")]
    InvalidAudioImageDigest { reason: String },
    #[error("光盘文本数据包数量超出上限：{pack_count}，最多支持 {max_packs}")]
    CdTextOverflow { pack_count: usize, max_packs: usize },
    #[error("光盘文本校验失败：{reason}")]
    CdTextVerificationFailed { reason: String },
    #[error("母带镜像清单验签失败：{reason}")]
    DdpVerificationFailed { reason: String },
    #[error("不支持的专辑母带数据结构版本：{found}，当前支持最高版本 {supported}")]
    UnsupportedSchemaVersion { found: u32, supported: u32 },
    #[error("序列化专辑母带状态失败：{reason}")]
    SerializationError { reason: String },
    #[error("反序列化专辑母带状态失败：{reason}")]
    DeserializationError { reason: String },
}
