use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const DDP_PACKAGE_SPEC_EXT_KEY: &str = "ddp_package_spec_v1";
pub const DDP_PACKAGE_MANIFEST_EXT_KEY: &str = "ddp_package_manifest_v1";
pub const DDP_VERSION_STRING: &str = "2.00";
pub const CD_FRAMES_PER_SECOND: u32 = 75;
pub const CD_SECTOR_AUDIO_BYTES: usize = 2352;
pub const MIN_CD_TRACK_SECONDS: u32 = 4;
pub const MIN_CD_TRACK_FRAMES: u64 = 300;
pub const MIN_FIRST_TRACK_PREGAP_FRAMES: u32 = 150;
pub const MAX_CD_TRACKS: usize = 99;
pub const MAX_RED_BOOK_MINUTES: u8 = 79;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct RedBookTime {
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
}

impl RedBookTime {
    pub fn format_mm_ss_ff(self) -> String {
        format!("{:02}:{:02}:{:02}", self.minutes, self.seconds, self.frames)
    }

    pub fn parse_mm_ss_ff(raw: &str) -> Result<Self, DdpSpecError> {
        let mut parts = raw.split(':');
        let (Some(m), Some(s), Some(f), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(DdpSpecError::InvalidRedBookTime);
        };
        if m.len() != 2 || s.len() != 2 || f.len() != 2 {
            return Err(DdpSpecError::InvalidRedBookTime);
        }
        let minutes = m
            .parse::<u8>()
            .map_err(|_| DdpSpecError::InvalidRedBookTime)?;
        let seconds = s
            .parse::<u8>()
            .map_err(|_| DdpSpecError::InvalidRedBookTime)?;
        let frames = f
            .parse::<u8>()
            .map_err(|_| DdpSpecError::InvalidRedBookTime)?;
        let time = Self {
            minutes,
            seconds,
            frames,
        };
        let _ = red_book_time_to_frames(time)?;
        Ok(time)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CdTextEntry {
    pub title: String,
    pub performer: String,
    pub songwriter: String,
    pub composer: String,
    pub message: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DdpTrackPqEntry {
    pub track_number: u8,
    pub isrc: Option<String>,
    pub pre_gap_frames: u32,
    pub index0_frame: u64,
    pub index1_frame: u64,
    pub end_frame: u64,
    pub copy_permitted: bool,
    pub pre_emphasis: bool,
    pub cd_text: CdTextEntry,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DdpPackageDescriptor {
    pub ddp_version: String,
    pub catalog_upc_ean: Option<String>,
    pub album_cd_text: CdTextEntry,
    pub total_disc_frames: u64,
    pub image_filename: String,
    pub tracks: Vec<DdpTrackPqEntry>,
    pub file_crc32: BTreeMap<String, u32>,
    pub file_md5_hex: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DdpEncodedArtifacts {
    pub ddpid_bytes: [u8; 128],
    pub ddpms_bytes: Vec<u8>,
    pub ddppq_bytes: Vec<u8>,
    pub cd_text_bytes: Vec<u8>,
    pub checksums_txt: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DdpSpecError {
    InvalidUpcEanCheckDigit(String),
    InvalidIsrcFormat(String),
    DuplicateIsrc(String),
    InvalidVersion(String),
    InvalidTrackOrder(u8),
    EmptyTracks,
    TooManyTracks(usize),
    TrackTooShort { track_number: u8, frames: u64 },
    InvalidFirstTrackPreGap(u32),
    InvalidFrameRange { track_number: u8 },
    DiscCapacityExceeded(u64),
    InvalidImageFilename(String),
    InvalidRedBookTime,
    ChecksumMismatch { filename: String },
    TruncatedRecord(&'static str),
    DecodeFailed(String),
}

impl fmt::Display for DdpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUpcEanCheckDigit(code) => {
                write!(f, "目录码 UPC/EAN 校验位或格式无效：{code}")
            }
            Self::InvalidIsrcFormat(code) => write!(f, "音像国际标准编码格式无效：{code}"),
            Self::DuplicateIsrc(code) => write!(f, "曲目间存在重复的音像国际标准编码：{code}"),
            Self::InvalidVersion(ver) => write!(f, "不支持的发行封装版本：{ver}"),
            Self::InvalidTrackOrder(track) => write!(f, "曲目序号顺序无效：{track}"),
            Self::EmptyTracks => write!(f, "光盘镜像清单至少需要包含一首曲目"),
            Self::TooManyTracks(count) => {
                write!(
                    f,
                    "曲目数量超出红皮书上限：{count}（最多 {MAX_CD_TRACKS} 首）"
                )
            }
            Self::TrackTooShort {
                track_number,
                frames,
            } => write!(
                f,
                "第 {track_number} 首曲目时长不足 {MIN_CD_TRACK_SECONDS} 秒（当前 {frames} 帧）"
            ),
            Self::InvalidFirstTrackPreGap(frames) => write!(
                f,
                "首曲前静音长度不足 {MIN_FIRST_TRACK_PREGAP_FRAMES} 帧（当前 {frames} 帧）"
            ),
            Self::InvalidFrameRange { track_number } => {
                write!(f, "第 {track_number} 首曲目的索引帧区间无效")
            }
            Self::DiscCapacityExceeded(frames) => {
                write!(f, "光盘总帧数超出红皮书容量上限：{frames}")
            }
            Self::InvalidImageFilename(name) => write!(f, "主音频镜像文件名不合法：{name}"),
            Self::InvalidRedBookTime => write!(f, "红皮书时间码格式或数值范围无效"),
            Self::ChecksumMismatch { filename } => {
                write!(f, "文件校验和不匹配：{filename}")
            }
            Self::TruncatedRecord(record) => write!(f, "封装记录长度不足或被截断：{record}"),
            Self::DecodeFailed(reason) => write!(f, "封装清单解码失败：{reason}"),
        }
    }
}

impl Error for DdpSpecError {}

pub fn validate_upc_ean(code: &str) -> Result<(), DdpSpecError> {
    if (code.len() != 12 && code.len() != 13) || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DdpSpecError::InvalidUpcEanCheckDigit(code.to_string()));
    }
    let digits: Vec<u32> = code.bytes().map(|b| u32::from(b - b'0')).collect();
    let payload_len = digits.len() - 1;
    let mut sum = 0u32;
    for (idx, digit) in digits.iter().take(payload_len).rev().enumerate() {
        let weight = if idx % 2 == 0 { 3 } else { 1 };
        sum += digit * weight;
    }
    let expected_check = (10 - (sum % 10)) % 10;
    let actual_check = digits[payload_len];
    if actual_check != expected_check {
        return Err(DdpSpecError::InvalidUpcEanCheckDigit(code.to_string()));
    }
    Ok(())
}

pub fn validate_isrc(code: &str) -> Result<(), DdpSpecError> {
    let bytes = code.as_bytes();
    if bytes.len() != 12 {
        return Err(DdpSpecError::InvalidIsrcFormat(code.to_string()));
    }
    let country_ok = bytes[0].is_ascii_uppercase() && bytes[1].is_ascii_uppercase();
    let registrant_ok = bytes[2..5]
        .iter()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    let year_ok = bytes[5].is_ascii_digit() && bytes[6].is_ascii_digit();
    let designation_ok = bytes[7..12].iter().all(|b| b.is_ascii_digit());
    if !(country_ok && registrant_ok && year_ok && designation_ok) {
        return Err(DdpSpecError::InvalidIsrcFormat(code.to_string()));
    }
    Ok(())
}

pub fn frames_to_red_book_time(frames: u64) -> Result<RedBookTime, DdpSpecError> {
    let fps = u64::from(CD_FRAMES_PER_SECOND);
    let total_seconds = frames / fps;
    let rem_frames = frames % fps;
    let total_minutes = total_seconds / 60;
    let rem_seconds = total_seconds % 60;
    if total_minutes > 99 {
        return Err(DdpSpecError::InvalidRedBookTime);
    }
    Ok(RedBookTime {
        minutes: total_minutes as u8,
        seconds: rem_seconds as u8,
        frames: rem_frames as u8,
    })
}

pub fn red_book_time_to_frames(time: RedBookTime) -> Result<u64, DdpSpecError> {
    if time.minutes > 99 || time.seconds >= 60 || time.frames >= CD_FRAMES_PER_SECOND as u8 {
        return Err(DdpSpecError::InvalidRedBookTime);
    }
    let total_seconds = u64::from(time.minutes) * 60 + u64::from(time.seconds);
    Ok(total_seconds * u64::from(CD_FRAMES_PER_SECOND) + u64::from(time.frames))
}

pub fn validate_image_filename(name: &str) -> Result<(), DdpSpecError> {
    if name.is_empty()
        || name.len() > 64
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || !name.is_ascii()
        || name.bytes().any(|b| b.is_ascii_control())
    {
        return Err(DdpSpecError::InvalidImageFilename(name.to_string()));
    }
    Ok(())
}

pub fn validate_descriptor(desc: &DdpPackageDescriptor) -> Result<(), DdpSpecError> {
    if desc.ddp_version != DDP_VERSION_STRING {
        return Err(DdpSpecError::InvalidVersion(desc.ddp_version.clone()));
    }
    if let Some(upc) = &desc.catalog_upc_ean {
        validate_upc_ean(upc)?;
    }
    validate_image_filename(&desc.image_filename)?;
    if desc.tracks.is_empty() {
        return Err(DdpSpecError::EmptyTracks);
    }
    if desc.tracks.len() > MAX_CD_TRACKS {
        return Err(DdpSpecError::TooManyTracks(desc.tracks.len()));
    }
    let max_frames = red_book_time_to_frames(RedBookTime {
        minutes: MAX_RED_BOOK_MINUTES,
        seconds: 59,
        frames: (CD_FRAMES_PER_SECOND - 1) as u8,
    })?;
    if desc.total_disc_frames > max_frames {
        return Err(DdpSpecError::DiscCapacityExceeded(desc.total_disc_frames));
    }

    let mut seen_isrc = BTreeSet::new();
    let mut prev_end = 0u64;
    for (idx, track) in desc.tracks.iter().enumerate() {
        let expected_number = (idx + 1) as u8;
        if track.track_number != expected_number {
            return Err(DdpSpecError::InvalidTrackOrder(track.track_number));
        }
        if idx == 0 && track.pre_gap_frames < MIN_FIRST_TRACK_PREGAP_FRAMES {
            return Err(DdpSpecError::InvalidFirstTrackPreGap(track.pre_gap_frames));
        }
        if let Some(code) = &track.isrc {
            validate_isrc(code)?;
            if !seen_isrc.insert(code.as_str()) {
                return Err(DdpSpecError::DuplicateIsrc(code.clone()));
            }
        }
        if track.index0_frame < prev_end
            || track.index0_frame > track.index1_frame
            || track.index1_frame >= track.end_frame
            || track.end_frame > desc.total_disc_frames
        {
            return Err(DdpSpecError::InvalidFrameRange {
                track_number: track.track_number,
            });
        }
        let actual_pregap = track.index1_frame - track.index0_frame;
        if actual_pregap != u64::from(track.pre_gap_frames) {
            return Err(DdpSpecError::InvalidFrameRange {
                track_number: track.track_number,
            });
        }
        let playable_frames = track.end_frame - track.index1_frame;
        if playable_frames < MIN_CD_TRACK_FRAMES {
            return Err(DdpSpecError::TrackTooShort {
                track_number: track.track_number,
                frames: playable_frames,
            });
        }
        prev_end = track.end_frame;
    }

    Ok(())
}
