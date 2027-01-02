use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FRAMES_PER_SECOND: u32 = 75;
const SECONDS_PER_MINUTE: u32 = 60;
const CD_SAMPLE_RATE_HZ: u32 = 44_100;
const SAMPLES_PER_FRAME: u64 = 588;
const MIN_TRACK_NUMBER: u8 = 1;
const MAX_TRACK_NUMBER: u8 = 99;
const MAX_INDEX_NUMBER: u8 = 99;
const MIN_TRACK_LENGTH_FRAMES: u64 = 300;
const DEFAULT_PREGAP_FRAMES: u64 = 150;
const MAX_CATALOG_LEN: usize = 13;
const MAX_ISRC_LEN: usize = 12;
const MAX_DISC_FRAMES: u64 = 99 * 60 * 75 + 59 * 75 + 74;

pub fn frames_per_second() -> u32 {
    FRAMES_PER_SECOND
}

pub fn samples_per_frame() -> u64 {
    SAMPLES_PER_FRAME
}

pub fn cd_sample_rate_hz() -> u32 {
    CD_SAMPLE_RATE_HZ
}

pub fn min_track_length_frames() -> u64 {
    MIN_TRACK_LENGTH_FRAMES
}

pub fn default_pregap_frames() -> u64 {
    DEFAULT_PREGAP_FRAMES
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueSheetError {
    InvalidTimecodeFormat(String),
    MinuteOutOfRange(u32),
    SecondOutOfRange(u32),
    FrameOutOfRange(u32),
    FrameOverflow,
    InvalidTrackNumber(u8),
    TrackNumberSequenceMismatch {
        expected: u8,
        actual: u8,
    },
    DuplicateTrackNumber(u8),
    InvalidIndexNumber(u8),
    DuplicateIndex {
        track: u8,
        index: u8,
    },
    MissingPrimaryIndex {
        track: u8,
    },
    NonMonotonicIndexTime {
        track: u8,
        index: u8,
        previous: CueTimecode,
        current: CueTimecode,
    },
    CrossTrackOverlap {
        previous_track: u8,
        current_track: u8,
        previous_start: CueTimecode,
        current_start: CueTimecode,
    },
    TrackTooShort {
        track: u8,
        frames: u64,
        min_frames: u64,
    },
    FirstTrackPregapTooShort {
        frames: u64,
        min_frames: u64,
    },
    EmptyTrackList,
    TooManyTracks {
        count: usize,
        max: usize,
    },
    EmptyField {
        field: &'static str,
    },
    InvalidCatalog(String),
    InvalidIsrc {
        track: u8,
        value: String,
    },
    SampleRateMismatch {
        expected: u32,
        actual: u32,
    },
    InvalidFileType(String),
    InvalidTrackMode(String),
    ParseError {
        line: usize,
        reason: String,
    },
    MismatchedInputLengths {
        durations: usize,
        pregaps: usize,
    },
}

impl fmt::Display for CueSheetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimecodeFormat(raw) => {
                write!(f, "时间码格式非法，应为 MM:SS:FF：{raw}")
            }
            Self::MinuteOutOfRange(value) => {
                write!(f, "分钟值超出范围（允许 0..=99）：{value}")
            }
            Self::SecondOutOfRange(value) => {
                write!(f, "秒值超出范围（允许 0..=59）：{value}")
            }
            Self::FrameOutOfRange(value) => {
                write!(f, "帧值超出范围（允许 0..=74）：{value}")
            }
            Self::FrameOverflow => write!(f, "帧计数溢出或超出最大可表示时间码 99:59:74"),
            Self::InvalidTrackNumber(num) => {
                write!(f, "曲目编号非法（允许 1..=99）：{num}")
            }
            Self::TrackNumberSequenceMismatch { expected, actual } => {
                write!(f, "曲目编号不连续：期望 {expected:02}，实际 {actual:02}")
            }
            Self::DuplicateTrackNumber(num) => write!(f, "曲目编号重复：{num:02}"),
            Self::InvalidIndexNumber(num) => {
                write!(f, "索引编号非法（允许 0..=99）：{num}")
            }
            Self::DuplicateIndex { track, index } => {
                write!(f, "曲目 {track:02} 的索引 {index:02} 重复")
            }
            Self::MissingPrimaryIndex { track } => {
                write!(f, "曲目 {track:02} 缺少必需的主索引 INDEX 01")
            }
            Self::NonMonotonicIndexTime {
                track,
                index,
                previous,
                current,
            } => write!(
                f,
                "曲目 {track:02} 的索引 {index:02} 时间码未单调递增：前一时间码 {previous}，当前 {current}"
            ),
            Self::CrossTrackOverlap {
                previous_track,
                current_track,
                previous_start,
                current_start,
            } => write!(
                f,
                "曲目 {previous_track:02}（起始 {previous_start}）与曲目 {current_track:02}（起始 {current_start}）时间轴重叠"
            ),
            Self::TrackTooShort {
                track,
                frames,
                min_frames,
            } => write!(
                f,
                "曲目 {track:02} 时长过短：{frames} 帧，低于最小规范 {min_frames} 帧"
            ),
            Self::FirstTrackPregapTooShort { frames, min_frames } => write!(
                f,
                "首曲目间隙过短：{frames} 帧，低于最小规范 {min_frames} 帧"
            ),
            Self::EmptyTrackList => write!(f, "Cue Sheet 至少需要包含一首曲目"),
            Self::TooManyTracks { count, max } => {
                write!(f, "曲目总数超出上限：当前 {count}，最大允许 {max}")
            }
            Self::EmptyField { field } => write!(f, "必填字段不能为空：{field}"),
            Self::InvalidCatalog(val) => {
                write!(f, "CATALOG 必须为 13 位数字：{val}")
            }
            Self::InvalidIsrc { track, value } => {
                write!(
                    f,
                    "曲目 {track:02} 的 ISRC 非法（应为 2 位国家码 + 3 位注册码 + 2 位年份 + 5 位编号）：{value}"
                )
            }
            Self::SampleRateMismatch { expected, actual } => write!(
                f,
                "采样率与 CD-DA 规范不符：期望 {expected} Hz，实际 {actual} Hz"
            ),
            Self::InvalidFileType(token) => write!(f, "不支持的文件类型标记：{token}"),
            Self::InvalidTrackMode(token) => write!(f, "不支持的曲目模式标记：{token}"),
            Self::ParseError { line, reason } => write!(f, "第 {line} 行解析失败：{reason}"),
            Self::MismatchedInputLengths { durations, pregaps } => write!(
                f,
                "时长列表与间隙列表长度不一致：时长 {durations} 项，间隙 {pregaps} 项"
            ),
        }
    }
}

impl std::error::Error for CueSheetError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CueTimecode {
    minutes: u8,
    seconds: u8,
    frames: u8,
}

impl CueTimecode {
    pub fn new(minutes: u8, seconds: u8, frames: u8) -> Result<Self, CueSheetError> {
        if u32::from(minutes) > u32::from(MAX_TRACK_NUMBER) {
            return Err(CueSheetError::MinuteOutOfRange(u32::from(minutes)));
        }
        if u32::from(seconds) >= SECONDS_PER_MINUTE {
            return Err(CueSheetError::SecondOutOfRange(u32::from(seconds)));
        }
        if u32::from(frames) >= FRAMES_PER_SECOND {
            return Err(CueSheetError::FrameOutOfRange(u32::from(frames)));
        }
        Ok(Self {
            minutes,
            seconds,
            frames,
        })
    }

    pub fn minutes(self) -> u8 {
        self.minutes
    }

    pub fn seconds(self) -> u8 {
        self.seconds
    }

    pub fn frames(self) -> u8 {
        self.frames
    }

    pub fn from_total_frames(total_frames: u64) -> Result<Self, CueSheetError> {
        if total_frames > MAX_DISC_FRAMES {
            return Err(CueSheetError::FrameOverflow);
        }
        let fps = u64::from(FRAMES_PER_SECOND);
        let spm = u64::from(SECONDS_PER_MINUTE);
        let frames = (total_frames % fps) as u8;
        let total_seconds = total_frames / fps;
        let seconds = (total_seconds % spm) as u8;
        let minutes = (total_seconds / spm) as u8;
        Self::new(minutes, seconds, frames)
    }

    pub fn total_frames(self) -> u64 {
        let fps = u64::from(FRAMES_PER_SECOND);
        let spm = u64::from(SECONDS_PER_MINUTE);
        u64::from(self.minutes) * spm * fps + u64::from(self.seconds) * fps + u64::from(self.frames)
    }

    pub fn to_sample_offset(self, sample_rate_hz: u32) -> Result<u64, CueSheetError> {
        if sample_rate_hz != CD_SAMPLE_RATE_HZ {
            return Err(CueSheetError::SampleRateMismatch {
                expected: CD_SAMPLE_RATE_HZ,
                actual: sample_rate_hz,
            });
        }
        self.total_frames()
            .checked_mul(SAMPLES_PER_FRAME)
            .ok_or(CueSheetError::FrameOverflow)
    }

    pub fn from_sample_offset(
        sample_offset: u64,
        sample_rate_hz: u32,
        mode: FrameAlignmentMode,
    ) -> Result<Self, CueSheetError> {
        let aligned = align_samples_to_frame(sample_offset, sample_rate_hz, mode)?;
        let total_frames = aligned / SAMPLES_PER_FRAME;
        Self::from_total_frames(total_frames)
    }

    pub fn checked_add_frames(self, delta: u64) -> Result<Self, CueSheetError> {
        let sum = self
            .total_frames()
            .checked_add(delta)
            .ok_or(CueSheetError::FrameOverflow)?;
        Self::from_total_frames(sum)
    }

    pub fn checked_sub_frames(self, delta: u64) -> Result<Self, CueSheetError> {
        let diff = self
            .total_frames()
            .checked_sub(delta)
            .ok_or(CueSheetError::FrameOverflow)?;
        Self::from_total_frames(diff)
    }

    pub fn frame_diff(self, earlier: Self) -> Result<u64, CueSheetError> {
        self.total_frames()
            .checked_sub(earlier.total_frames())
            .ok_or(CueSheetError::FrameOverflow)
    }

    pub fn parse(text: &str) -> Result<Self, CueSheetError> {
        let trimmed = text.trim();
        let mut parts = trimmed.split(':');
        let mm = parts
            .next()
            .ok_or_else(|| CueSheetError::InvalidTimecodeFormat(trimmed.to_string()))?;
        let ss = parts
            .next()
            .ok_or_else(|| CueSheetError::InvalidTimecodeFormat(trimmed.to_string()))?;
        let ff = parts
            .next()
            .ok_or_else(|| CueSheetError::InvalidTimecodeFormat(trimmed.to_string()))?;
        if parts.next().is_some() {
            return Err(CueSheetError::InvalidTimecodeFormat(trimmed.to_string()));
        }
        if mm.len() != 2 || ss.len() != 2 || ff.len() != 2 {
            return Err(CueSheetError::InvalidTimecodeFormat(trimmed.to_string()));
        }
        if !mm.bytes().all(|b| b.is_ascii_digit())
            || !ss.bytes().all(|b| b.is_ascii_digit())
            || !ff.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(CueSheetError::InvalidTimecodeFormat(trimmed.to_string()));
        }
        let minutes = mm
            .parse::<u32>()
            .map_err(|_| CueSheetError::InvalidTimecodeFormat(trimmed.to_string()))?;
        let seconds = ss
            .parse::<u32>()
            .map_err(|_| CueSheetError::InvalidTimecodeFormat(trimmed.to_string()))?;
        let frames = ff
            .parse::<u32>()
            .map_err(|_| CueSheetError::InvalidTimecodeFormat(trimmed.to_string()))?;
        if minutes > u32::from(MAX_TRACK_NUMBER) {
            return Err(CueSheetError::MinuteOutOfRange(minutes));
        }
        if seconds >= SECONDS_PER_MINUTE {
            return Err(CueSheetError::SecondOutOfRange(seconds));
        }
        if frames >= FRAMES_PER_SECOND {
            return Err(CueSheetError::FrameOutOfRange(frames));
        }
        Ok(Self {
            minutes: minutes as u8,
            seconds: seconds as u8,
            frames: frames as u8,
        })
    }

    pub fn format_mmssff(self) -> String {
        format!("{:02}:{:02}:{:02}", self.minutes, self.seconds, self.frames)
    }
}

impl fmt::Display for CueTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:02}:{:02}:{:02}",
            self.minutes, self.seconds, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FrameAlignmentMode {
    Floor,
    Ceil,
    Nearest,
}

pub fn align_samples_to_frame(
    sample_offset: u64,
    sample_rate_hz: u32,
    mode: FrameAlignmentMode,
) -> Result<u64, CueSheetError> {
    if sample_rate_hz != CD_SAMPLE_RATE_HZ {
        return Err(CueSheetError::SampleRateMismatch {
            expected: CD_SAMPLE_RATE_HZ,
            actual: sample_rate_hz,
        });
    }
    let remainder = sample_offset % SAMPLES_PER_FRAME;
    let base = sample_offset - remainder;
    match mode {
        FrameAlignmentMode::Floor => Ok(base),
        FrameAlignmentMode::Ceil => {
            if remainder == 0 {
                Ok(base)
            } else {
                base.checked_add(SAMPLES_PER_FRAME)
                    .ok_or(CueSheetError::FrameOverflow)
            }
        }
        FrameAlignmentMode::Nearest => {
            if remainder * 2 >= SAMPLES_PER_FRAME {
                base.checked_add(SAMPLES_PER_FRAME)
                    .ok_or(CueSheetError::FrameOverflow)
            } else {
                Ok(base)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CueFileType {
    Wave,
    Mp3,
    Aiff,
    Binary,
    Motorola,
}

impl CueFileType {
    pub fn as_cue_token(self) -> &'static str {
        match self {
            Self::Wave => "WAVE",
            Self::Mp3 => "MP3",
            Self::Aiff => "AIFF",
            Self::Binary => "BINARY",
            Self::Motorola => "MOTOROLA",
        }
    }

    pub fn parse(token: &str) -> Result<Self, CueSheetError> {
        match token.trim().to_ascii_uppercase().as_str() {
            "WAVE" => Ok(Self::Wave),
            "MP3" => Ok(Self::Mp3),
            "AIFF" => Ok(Self::Aiff),
            "BINARY" => Ok(Self::Binary),
            "MOTOROLA" => Ok(Self::Motorola),
            other => Err(CueSheetError::InvalidFileType(other.to_string())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CueTrackMode {
    Audio,
    Mode1_2048,
    Mode1_2352,
    Mode2_2336,
    Mode2_2352,
    Cdg,
}

impl CueTrackMode {
    pub fn as_cue_token(self) -> &'static str {
        match self {
            Self::Audio => "AUDIO",
            Self::Mode1_2048 => "MODE1/2048",
            Self::Mode1_2352 => "MODE1/2352",
            Self::Mode2_2336 => "MODE2/2336",
            Self::Mode2_2352 => "MODE2/2352",
            Self::Cdg => "CDG",
        }
    }

    pub fn parse(token: &str) -> Result<Self, CueSheetError> {
        match token.trim().to_ascii_uppercase().as_str() {
            "AUDIO" => Ok(Self::Audio),
            "MODE1/2048" => Ok(Self::Mode1_2048),
            "MODE1/2352" => Ok(Self::Mode1_2352),
            "MODE2/2336" => Ok(Self::Mode2_2336),
            "MODE2/2352" => Ok(Self::Mode2_2352),
            "CDG" => Ok(Self::Cdg),
            other => Err(CueSheetError::InvalidTrackMode(other.to_string())),
        }
    }
}

pub fn validate_catalog(catalog: &str) -> Result<(), CueSheetError> {
    let trimmed = catalog.trim();
    if trimmed.len() != MAX_CATALOG_LEN || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CueSheetError::InvalidCatalog(trimmed.to_string()));
    }
    Ok(())
}

pub fn validate_isrc(track: u8, isrc: &str) -> Result<(), CueSheetError> {
    let trimmed = isrc.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != MAX_ISRC_LEN {
        return Err(CueSheetError::InvalidIsrc {
            track,
            value: trimmed.to_string(),
        });
    }
    let country_ok = bytes[0].is_ascii_alphabetic() && bytes[1].is_ascii_alphabetic();
    let registrant_ok = bytes[2..5].iter().all(|b| b.is_ascii_alphanumeric());
    let year_ok = bytes[5..7].iter().all(|b| b.is_ascii_digit());
    let designation_ok = bytes[7..12].iter().all(|b| b.is_ascii_digit());
    if !(country_ok && registrant_ok && year_ok && designation_ok) {
        return Err(CueSheetError::InvalidIsrc {
            track,
            value: trimmed.to_string(),
        });
    }
    Ok(())
}

pub fn validate_track_numbering(numbers: &[u8]) -> Result<(), CueSheetError> {
    if numbers.is_empty() {
        return Err(CueSheetError::EmptyTrackList);
    }
    if numbers.len() > usize::from(MAX_TRACK_NUMBER) {
        return Err(CueSheetError::TooManyTracks {
            count: numbers.len(),
            max: usize::from(MAX_TRACK_NUMBER),
        });
    }
    let mut seen = BTreeSet::new();
    for (idx, &num) in numbers.iter().enumerate() {
        if num < MIN_TRACK_NUMBER || num > MAX_TRACK_NUMBER {
            return Err(CueSheetError::InvalidTrackNumber(num));
        }
        if !seen.insert(num) {
            return Err(CueSheetError::DuplicateTrackNumber(num));
        }
        let expected = (idx as u8) + 1;
        if num != expected {
            return Err(CueSheetError::TrackNumberSequenceMismatch {
                expected,
                actual: num,
            });
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueTrackSpec {
    pub number: u8,
    pub mode: CueTrackMode,
    pub title: Option<String>,
    pub performer: Option<String>,
    pub isrc: Option<String>,
    pub pregap: Option<CueTimecode>,
    pub postgap: Option<CueTimecode>,
    pub indexes: BTreeMap<u8, CueTimecode>,
}

impl CueTrackSpec {
    pub fn new(number: u8, mode: CueTrackMode) -> Result<Self, CueSheetError> {
        if number < MIN_TRACK_NUMBER || number > MAX_TRACK_NUMBER {
            return Err(CueSheetError::InvalidTrackNumber(number));
        }
        Ok(Self {
            number,
            mode,
            title: None,
            performer: None,
            isrc: None,
            pregap: None,
            postgap: None,
            indexes: BTreeMap::new(),
        })
    }

    pub fn with_index(mut self, index: u8, position: CueTimecode) -> Result<Self, CueSheetError> {
        if index > MAX_INDEX_NUMBER {
            return Err(CueSheetError::InvalidIndexNumber(index));
        }
        if self.indexes.contains_key(&index) {
            return Err(CueSheetError::DuplicateIndex {
                track: self.number,
                index,
            });
        }
        self.indexes.insert(index, position);
        Ok(self)
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Result<Self, CueSheetError> {
        let value = title.into();
        if value.trim().is_empty() {
            return Err(CueSheetError::EmptyField { field: "TITLE" });
        }
        self.title = Some(value);
        Ok(self)
    }

    pub fn with_performer(mut self, performer: impl Into<String>) -> Result<Self, CueSheetError> {
        let value = performer.into();
        if value.trim().is_empty() {
            return Err(CueSheetError::EmptyField { field: "PERFORMER" });
        }
        self.performer = Some(value);
        Ok(self)
    }

    pub fn with_isrc(mut self, isrc: impl Into<String>) -> Result<Self, CueSheetError> {
        let value = isrc.into();
        validate_isrc(self.number, &value)?;
        self.isrc = Some(value.trim().to_ascii_uppercase());
        Ok(self)
    }

    pub fn with_pregap(mut self, pregap: CueTimecode) -> Self {
        self.pregap = Some(pregap);
        self
    }

    pub fn with_postgap(mut self, postgap: CueTimecode) -> Self {
        self.postgap = Some(postgap);
        self
    }

    pub fn index_00(&self) -> Option<CueTimecode> {
        self.indexes.get(&0).copied()
    }

    pub fn index_01(&self) -> Option<CueTimecode> {
        self.indexes.get(&1).copied()
    }

    pub fn start_position(&self) -> Option<CueTimecode> {
        self.index_00().or_else(|| self.index_01())
    }

    pub fn index_00_01_gap_frames(&self) -> Result<u64, CueSheetError> {
        let idx01 = self
            .index_01()
            .ok_or(CueSheetError::MissingPrimaryIndex { track: self.number })?;
        match self.index_00() {
            Some(idx00) => {
                idx01
                    .frame_diff(idx00)
                    .map_err(|_| CueSheetError::NonMonotonicIndexTime {
                        track: self.number,
                        index: 1,
                        previous: idx00,
                        current: idx01,
                    })
            }
            None => Ok(0),
        }
    }

    pub fn total_pregap_frames(&self) -> Result<u64, CueSheetError> {
        let index_gap = self.index_00_01_gap_frames()?;
        let declared = self.pregap.map_or(0, CueTimecode::total_frames);
        index_gap
            .checked_add(declared)
            .ok_or(CueSheetError::FrameOverflow)
    }

    pub fn validate_indexes(&self) -> Result<(), CueSheetError> {
        if !self.indexes.contains_key(&1) {
            return Err(CueSheetError::MissingPrimaryIndex { track: self.number });
        }
        let mut previous: Option<(u8, CueTimecode)> = None;
        for (&index, &position) in &self.indexes {
            if index > MAX_INDEX_NUMBER {
                return Err(CueSheetError::InvalidIndexNumber(index));
            }
            if let Some((_prev_idx, prev_pos)) = previous {
                if position < prev_pos || (index == 1 && position == prev_pos) {
                    return Err(CueSheetError::NonMonotonicIndexTime {
                        track: self.number,
                        index,
                        previous: prev_pos,
                        current: position,
                    });
                }
            }
            previous = Some((index, position));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSheetFile {
    pub filename: String,
    pub file_type: CueFileType,
    pub tracks: Vec<CueTrackSpec>,
}

impl CueSheetFile {
    pub fn new(filename: impl Into<String>, file_type: CueFileType) -> Result<Self, CueSheetError> {
        let value = filename.into();
        if value.trim().is_empty() {
            return Err(CueSheetError::EmptyField { field: "FILE" });
        }
        Ok(Self {
            filename: value,
            file_type,
            tracks: Vec::new(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueTrackSpan {
    pub track_number: u8,
    pub index_00: Option<CueTimecode>,
    pub index_01: CueTimecode,
    pub end_position: Option<CueTimecode>,
    pub pregap_frames: u64,
    pub audio_frames: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueValidationSummary {
    pub track_count: usize,
    pub file_count: usize,
    pub total_gap_frames: u64,
    pub tracks_with_index_00: BTreeSet<u8>,
    pub track_spans: BTreeMap<u8, CueTrackSpan>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CueSheetSpec {
    pub catalog: Option<String>,
    pub title: Option<String>,
    pub performer: Option<String>,
    pub songwriter: Option<String>,
    pub remarks: BTreeMap<String, String>,
    pub files: Vec<CueSheetFile>,
}

impl CueSheetSpec {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn validate(
        &self,
        total_media_frames: Option<u64>,
    ) -> Result<CueValidationSummary, CueSheetError> {
        if let Some(catalog) = &self.catalog {
            validate_catalog(catalog)?;
        }

        let mut track_numbers = Vec::new();
        for file in &self.files {
            if file.filename.trim().is_empty() {
                return Err(CueSheetError::EmptyField { field: "FILE" });
            }
            for track in &file.tracks {
                track_numbers.push(track.number);
            }
        }
        validate_track_numbering(&track_numbers)?;

        let mut total_gap_frames = 0u64;
        let mut tracks_with_index_00 = BTreeSet::new();
        let mut track_spans = BTreeMap::new();

        for file in &self.files {
            let count = file.tracks.len();
            for i in 0..count {
                let track = &file.tracks[i];
                if let Some(isrc) = &track.isrc {
                    validate_isrc(track.number, isrc)?;
                }
                track.validate_indexes()?;

                let idx00 = track.index_00();
                let idx01 = track.index_01().ok_or(CueSheetError::MissingPrimaryIndex {
                    track: track.number,
                })?;
                if idx00.is_some() {
                    tracks_with_index_00.insert(track.number);
                }

                let pregap_frames = track.total_pregap_frames()?;
                if track.number == 1 && (idx00.is_some() || track.pregap.is_some()) {
                    if pregap_frames < DEFAULT_PREGAP_FRAMES {
                        return Err(CueSheetError::FirstTrackPregapTooShort {
                            frames: pregap_frames,
                            min_frames: DEFAULT_PREGAP_FRAMES,
                        });
                    }
                }
                total_gap_frames = total_gap_frames
                    .checked_add(pregap_frames)
                    .ok_or(CueSheetError::FrameOverflow)?;

                let end_position = if i + 1 < count {
                    let next_track = &file.tracks[i + 1];
                    let next_start =
                        next_track
                            .start_position()
                            .ok_or(CueSheetError::MissingPrimaryIndex {
                                track: next_track.number,
                            })?;
                    if next_start <= idx01 {
                        return Err(CueSheetError::CrossTrackOverlap {
                            previous_track: track.number,
                            current_track: next_track.number,
                            previous_start: idx01,
                            current_start: next_start,
                        });
                    }
                    Some(next_start)
                } else if self.files.len() == 1 {
                    match total_media_frames {
                        Some(total) => {
                            let end_tc = CueTimecode::from_total_frames(total)?;
                            if end_tc <= idx01 {
                                return Err(CueSheetError::TrackTooShort {
                                    track: track.number,
                                    frames: 0,
                                    min_frames: MIN_TRACK_LENGTH_FRAMES,
                                });
                            }
                            Some(end_tc)
                        }
                        None => None,
                    }
                } else {
                    None
                };

                let audio_frames = match end_position {
                    Some(end_tc) => {
                        let span = end_tc.frame_diff(idx01)?;
                        if span < MIN_TRACK_LENGTH_FRAMES {
                            return Err(CueSheetError::TrackTooShort {
                                track: track.number,
                                frames: span,
                                min_frames: MIN_TRACK_LENGTH_FRAMES,
                            });
                        }
                        Some(span)
                    }
                    None => None,
                };

                track_spans.insert(
                    track.number,
                    CueTrackSpan {
                        track_number: track.number,
                        index_00: idx00,
                        index_01: idx01,
                        end_position,
                        pregap_frames,
                        audio_frames,
                    },
                );
            }
        }

        Ok(CueValidationSummary {
            track_count: track_numbers.len(),
            file_count: self.files.len(),
            total_gap_frames,
            tracks_with_index_00,
            track_spans,
        })
    }

    pub fn render(&self) -> Result<String, CueSheetError> {
        let _summary = self.validate(None)?;
        let mut out = String::new();
        for (key, val) in &self.remarks {
            out.push_str(&format!("REM {key} {val}\n"));
        }
        if let Some(catalog) = &self.catalog {
            out.push_str(&format!("CATALOG {catalog}\n"));
        }
        if let Some(performer) = &self.performer {
            out.push_str(&format!("PERFORMER \"{}\"\n", escape_cue_string(performer)));
        }
        if let Some(title) = &self.title {
            out.push_str(&format!("TITLE \"{}\"\n", escape_cue_string(title)));
        }
        if let Some(songwriter) = &self.songwriter {
            out.push_str(&format!(
                "SONGWRITER \"{}\"\n",
                escape_cue_string(songwriter)
            ));
        }
        for file in &self.files {
            out.push_str(&format!(
                "FILE \"{}\" {}\n",
                escape_cue_string(&file.filename),
                file.file_type.as_cue_token()
            ));
            for track in &file.tracks {
                out.push_str(&format!(
                    "  TRACK {:02} {}\n",
                    track.number,
                    track.mode.as_cue_token()
                ));
                if let Some(title) = &track.title {
                    out.push_str(&format!("    TITLE \"{}\"\n", escape_cue_string(title)));
                }
                if let Some(performer) = &track.performer {
                    out.push_str(&format!(
                        "    PERFORMER \"{}\"\n",
                        escape_cue_string(performer)
                    ));
                }
                if let Some(isrc) = &track.isrc {
                    out.push_str(&format!("    ISRC {isrc}\n"));
                }
                if let Some(pregap) = track.pregap {
                    out.push_str(&format!("    PREGAP {pregap}\n"));
                }
                for (&index, &pos) in &track.indexes {
                    out.push_str(&format!("    INDEX {:02} {pos}\n", index));
                }
                if let Some(postgap) = track.postgap {
                    out.push_str(&format!("    POSTGAP {postgap}\n"));
                }
            }
        }
        Ok(out)
    }

    pub fn parse(input: &str) -> Result<Self, CueSheetError> {
        let mut sheet = Self::new();
        let mut current_file: Option<CueSheetFile> = None;
        let mut current_track: Option<CueTrackSpec> = None;

        for (idx, raw_line) in input.lines().enumerate() {
            let line_no = idx + 1;
            let trimmed = raw_line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let (keyword, rest) = split_first_token(trimmed);
            let upper = keyword.to_ascii_uppercase();
            match upper.as_str() {
                "REM" => {
                    let (rem_key, rem_val) = split_first_token(rest);
                    if rem_key.is_empty() {
                        return Err(CueSheetError::ParseError {
                            line: line_no,
                            reason: "REM 缺少键名".to_string(),
                        });
                    }
                    sheet
                        .remarks
                        .insert(rem_key.to_ascii_uppercase(), rem_val.trim().to_string());
                }
                "CATALOG" => {
                    let val = unquote_optional(rest);
                    validate_catalog(&val)?;
                    sheet.catalog = Some(val);
                }
                "TITLE" => {
                    let val = unquote_optional(rest);
                    if let Some(track) = current_track.as_mut() {
                        track.title = Some(val);
                    } else {
                        sheet.title = Some(val);
                    }
                }
                "PERFORMER" => {
                    let val = unquote_optional(rest);
                    if let Some(track) = current_track.as_mut() {
                        track.performer = Some(val);
                    } else {
                        sheet.performer = Some(val);
                    }
                }
                "SONGWRITER" => {
                    sheet.songwriter = Some(unquote_optional(rest));
                }
                "FILE" => {
                    if let Some(track) = current_track.take() {
                        if let Some(file) = current_file.as_mut() {
                            file.tracks.push(track);
                        }
                    }
                    if let Some(file) = current_file.take() {
                        sheet.files.push(file);
                    }
                    let (filename, file_type_token) = parse_file_directive(rest, line_no)?;
                    let file_type = CueFileType::parse(&file_type_token)?;
                    current_file = Some(CueSheetFile::new(filename, file_type)?);
                }
                "TRACK" => {
                    if current_file.is_none() {
                        return Err(CueSheetError::ParseError {
                            line: line_no,
                            reason: "TRACK 指令出现在 FILE 指令之前".to_string(),
                        });
                    }
                    if let Some(track) = current_track.take() {
                        if let Some(file) = current_file.as_mut() {
                            file.tracks.push(track);
                        }
                    }
                    let (num_str, mode_str) = split_first_token(rest);
                    let num = num_str
                        .parse::<u8>()
                        .map_err(|_| CueSheetError::ParseError {
                            line: line_no,
                            reason: format!("曲目编号无法解析：{num_str}"),
                        })?;
                    let mode = CueTrackMode::parse(mode_str)?;
                    current_track = Some(CueTrackSpec::new(num, mode)?);
                }
                "ISRC" => {
                    let track =
                        current_track
                            .as_mut()
                            .ok_or_else(|| CueSheetError::ParseError {
                                line: line_no,
                                reason: "ISRC 指令出现在 TRACK 指令之前".to_string(),
                            })?;
                    let val = unquote_optional(rest);
                    validate_isrc(track.number, &val)?;
                    track.isrc = Some(val.to_ascii_uppercase());
                }
                "PREGAP" => {
                    let track =
                        current_track
                            .as_mut()
                            .ok_or_else(|| CueSheetError::ParseError {
                                line: line_no,
                                reason: "PREGAP 指令出现在 TRACK 指令之前".to_string(),
                            })?;
                    track.pregap = Some(CueTimecode::parse(rest)?);
                }
                "POSTGAP" => {
                    let track =
                        current_track
                            .as_mut()
                            .ok_or_else(|| CueSheetError::ParseError {
                                line: line_no,
                                reason: "POSTGAP 指令出现在 TRACK 指令之前".to_string(),
                            })?;
                    track.postgap = Some(CueTimecode::parse(rest)?);
                }
                "INDEX" => {
                    let track =
                        current_track
                            .as_mut()
                            .ok_or_else(|| CueSheetError::ParseError {
                                line: line_no,
                                reason: "INDEX 指令出现在 TRACK 指令之前".to_string(),
                            })?;
                    let (idx_str, tc_str) = split_first_token(rest);
                    if idx_str.len() != 2 || !idx_str.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(CueSheetError::ParseError {
                            line: line_no,
                            reason: format!("索引编号应为两位数字：{idx_str}"),
                        });
                    }
                    let idx_num = idx_str
                        .parse::<u8>()
                        .map_err(|_| CueSheetError::ParseError {
                            line: line_no,
                            reason: format!("索引编号无法解析：{idx_str}"),
                        })?;
                    if idx_num > MAX_INDEX_NUMBER {
                        return Err(CueSheetError::InvalidIndexNumber(idx_num));
                    }
                    if track.indexes.contains_key(&idx_num) {
                        return Err(CueSheetError::DuplicateIndex {
                            track: track.number,
                            index: idx_num,
                        });
                    }
                    let pos = CueTimecode::parse(tc_str)?;
                    track.indexes.insert(idx_num, pos);
                }
                other => {
                    return Err(CueSheetError::ParseError {
                        line: line_no,
                        reason: format!("不支持的 Cue 指令：{other}"),
                    });
                }
            }
        }

        if let Some(track) = current_track.take() {
            if let Some(file) = current_file.as_mut() {
                file.tracks.push(track);
            }
        }
        if let Some(file) = current_file.take() {
            sheet.files.push(file);
        }

        let _summary = sheet.validate(None)?;
        Ok(sheet)
    }
}

pub fn build_sequential_tracks_from_durations(
    durations_frames: &[u64],
    pregaps_frames: &[u64],
) -> Result<Vec<CueTrackSpec>, CueSheetError> {
    if durations_frames.is_empty() {
        return Err(CueSheetError::EmptyTrackList);
    }
    if durations_frames.len() != pregaps_frames.len() {
        return Err(CueSheetError::MismatchedInputLengths {
            durations: durations_frames.len(),
            pregaps: pregaps_frames.len(),
        });
    }
    if durations_frames.len() > usize::from(MAX_TRACK_NUMBER) {
        return Err(CueSheetError::TooManyTracks {
            count: durations_frames.len(),
            max: usize::from(MAX_TRACK_NUMBER),
        });
    }

    let mut tracks = Vec::with_capacity(durations_frames.len());
    let mut cursor = 0u64;

    for (i, (&dur, &gap)) in durations_frames
        .iter()
        .zip(pregaps_frames.iter())
        .enumerate()
    {
        if dur < MIN_TRACK_LENGTH_FRAMES {
            return Err(CueSheetError::TrackTooShort {
                track: (i + 1) as u8,
                frames: dur,
                min_frames: MIN_TRACK_LENGTH_FRAMES,
            });
        }
        let number = (i + 1) as u8;
        let mut track = CueTrackSpec::new(number, CueTrackMode::Audio)?;
        if gap > 0 {
            if number == 1 && gap < DEFAULT_PREGAP_FRAMES {
                return Err(CueSheetError::FirstTrackPregapTooShort {
                    frames: gap,
                    min_frames: DEFAULT_PREGAP_FRAMES,
                });
            }
            let idx00 = CueTimecode::from_total_frames(cursor)?;
            track = track.with_index(0, idx00)?;
            cursor = cursor
                .checked_add(gap)
                .ok_or(CueSheetError::FrameOverflow)?;
        }
        let idx01 = CueTimecode::from_total_frames(cursor)?;
        track = track.with_index(1, idx01)?;
        cursor = cursor
            .checked_add(dur)
            .ok_or(CueSheetError::FrameOverflow)?;
        tracks.push(track);
    }

    Ok(tracks)
}

fn split_first_token(input: &str) -> (&str, &str) {
    let trimmed = input.trim();
    match trimmed.find(char::is_whitespace) {
        Some(pos) => (&trimmed[..pos], trimmed[pos..].trim_start()),
        None => (trimmed, ""),
    }
}

fn escape_cue_string(value: &str) -> String {
    value.replace('"', "'")
}

fn unquote_optional(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed[1..trimmed.len() - 1].to_string()
    } else {
        trimmed.to_string()
    }
}

fn parse_file_directive(rest: &str, line_no: usize) -> Result<(String, String), CueSheetError> {
    let trimmed = rest.trim();
    if let Some(after_open) = trimmed.strip_prefix('"') {
        let close = after_open
            .find('"')
            .ok_or_else(|| CueSheetError::ParseError {
                line: line_no,
                reason: "FILE 文件名缺少闭合引号".to_string(),
            })?;
        let filename = after_open[..close].to_string();
        let file_type = after_open[close + 1..].trim().to_string();
        if file_type.is_empty() {
            return Err(CueSheetError::ParseError {
                line: line_no,
                reason: "FILE 指令缺少文件类型".to_string(),
            });
        }
        Ok((filename, file_type))
    } else {
        let (filename, file_type) = split_first_token(trimmed);
        if filename.is_empty() || file_type.is_empty() {
            return Err(CueSheetError::ParseError {
                line: line_no,
                reason: "FILE 指令格式错误".to_string(),
            });
        }
        Ok((filename.to_string(), file_type.to_string()))
    }
}

#[cfg(test)]
mod tests;
