use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

const FRAMES_PER_SECOND: u64 = 75;
const SECONDS_PER_MINUTE: u64 = 60;
const FRAMES_PER_MINUTE: u64 = FRAMES_PER_SECOND * SECONDS_PER_MINUTE;
const MAX_TRACK_NUMBER: u8 = 99;
const MAX_INDEX_NUMBER: u8 = 99;
const MAX_MINUTES: u32 = 9999;
const CD_TEXT_MAX_LEN: usize = 80;
const CHAPTER_TITLE_MAX_LEN: usize = 255;
const CATALOG_LENGTH: usize = 13;
const ISRC_LENGTH: usize = 12;
const FNV_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueSheetError {
    InvalidTimecodeFormat(String),
    InvalidSeconds(u8),
    InvalidFrames(u8),
    MinutesOverflow(u32),
    InvalidDurationRange,
    NonFiniteSeconds,
    NegativeSeconds,
    InvalidIsrc(String),
    InvalidCatalog(String),
    EmptyMetadataField(String),
    MetadataTooLong {
        field: String,
        len: usize,
        max: usize,
    },
    InvalidMetadataCharacter(String),
    EmptyFileList,
    EmptyTrackList(String),
    InvalidTrackNumber(u8),
    TrackNumberNotIncreasing {
        previous: u8,
        current: u8,
    },
    InvalidIndexNumber(u8),
    IndexNumberNotIncreasing {
        track: u8,
        previous: u8,
        current: u8,
    },
    MissingIndex01(u8),
    DuplicateTrackFlag {
        track: u8,
        flag: String,
    },
    TimeIndexNotIncreasing {
        track: u8,
        previous: String,
        current: String,
    },
    InvalidAudioFileFormat(String),
    InvalidTrackMode(String),
    InvalidTrackFlag(String),
    ParseError {
        line: usize,
        detail: String,
    },
    EmptyChapterList,
    TooManyChapters(usize),
    ChapterTimeNotIncreasing {
        chapter: u32,
        previous: String,
        current: String,
    },
    InvalidChapterLine {
        line: usize,
        detail: String,
    },
}

impl CueSheetError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidTimecodeFormat(raw) => {
                format!("时间码格式无效：'{raw}'，必须符合 MM:SS:FF（75帧/秒）")
            }
            Self::InvalidSeconds(sec) => format!("时间码秒数越界：{sec}，合法范围为 0..=59"),
            Self::InvalidFrames(frame) => format!("时间码帧号越界：{frame}，合法范围为 0..=74"),
            Self::MinutesOverflow(min) => {
                format!("时间码分钟数超出上限：{min}，最大允许 {MAX_MINUTES}")
            }
            Self::InvalidDurationRange => "结束时间码不得早于起始时间码".to_string(),
            Self::NonFiniteSeconds => "秒数必须为有限浮点数".to_string(),
            Self::NegativeSeconds => "秒数不得为负数".to_string(),
            Self::InvalidIsrc(raw) => {
                format!("国际标准录音代码 ISRC 无效：'{raw}'，须为 12 位 CCXXXYYNNNNN")
            }
            Self::InvalidCatalog(raw) => {
                format!("目录编号 CATALOG 无效：'{raw}'，须为 13 位 ASCII 数字")
            }
            Self::EmptyMetadataField(field) => format!("元数据字段“{field}”不能为空或纯空白"),
            Self::MetadataTooLong { field, len, max } => {
                format!("元数据字段“{field}”长度超出限制：{len} > {max}")
            }
            Self::InvalidMetadataCharacter(field) => {
                format!("元数据字段“{field}”包含非法控制字符或双引号")
            }
            Self::EmptyFileList => "分轨表至少需要包含一个音频文件条目".to_string(),
            Self::EmptyTrackList(file) => format!("音频文件“{file}”至少需要包含一条音轨"),
            Self::InvalidTrackNumber(num) => format!("音轨编号越界：{num}，合法范围为 1..=99"),
            Self::TrackNumberNotIncreasing { previous, current } => {
                format!("音轨编号必须严格递增：前轨 {previous}，当前 {current}")
            }
            Self::InvalidIndexNumber(num) => format!("索引编号越界：{num}，合法范围为 0..=99"),
            Self::IndexNumberNotIncreasing {
                track,
                previous,
                current,
            } => format!(
                "音轨 {track:02} 的索引编号必须严格递增：前值 {previous:02}，当前 {current:02}"
            ),
            Self::MissingIndex01(track) => format!("音轨 {track:02} 缺少必需的 INDEX 01 起始索引"),
            Self::DuplicateTrackFlag { track, flag } => {
                format!("音轨 {track:02} 存在重复标记：{flag}")
            }
            Self::TimeIndexNotIncreasing {
                track,
                previous,
                current,
            } => format!("音轨 {track:02} 的时间索引必须严格递增：前值 {previous}，当前 {current}"),
            Self::InvalidAudioFileFormat(raw) => format!("不支持的音频文件类型：'{raw}'"),
            Self::InvalidTrackMode(raw) => format!("不支持的音轨模式：'{raw}'"),
            Self::InvalidTrackFlag(raw) => format!("不支持的音轨标记：'{raw}'"),
            Self::ParseError { line, detail } => format!("第 {line} 行解析失败：{detail}"),
            Self::EmptyChapterList => "章节标记列表不能为空".to_string(),
            Self::TooManyChapters(count) => {
                format!("章节数量超出 CD 分轨上限：{count} > {MAX_TRACK_NUMBER}")
            }
            Self::ChapterTimeNotIncreasing {
                chapter,
                previous,
                current,
            } => format!("章节 {chapter} 的时间码必须严格递增：前值 {previous}，当前 {current}"),
            Self::InvalidChapterLine { line, detail } => {
                format!("第 {line} 行章节文本解析失败：{detail}")
            }
        }
    }
}

impl fmt::Display for CueSheetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for CueSheetError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CueTimecode {
    minutes: u32,
    seconds: u8,
    frames: u8,
}

impl CueTimecode {
    pub fn new(minutes: u32, seconds: u8, frames: u8) -> Result<Self, CueSheetError> {
        if minutes > MAX_MINUTES {
            return Err(CueSheetError::MinutesOverflow(minutes));
        }
        if seconds >= SECONDS_PER_MINUTE as u8 {
            return Err(CueSheetError::InvalidSeconds(seconds));
        }
        if frames >= FRAMES_PER_SECOND as u8 {
            return Err(CueSheetError::InvalidFrames(frames));
        }
        Ok(Self {
            minutes,
            seconds,
            frames,
        })
    }

    pub fn minutes(self) -> u32 {
        self.minutes
    }

    pub fn seconds(self) -> u8 {
        self.seconds
    }

    pub fn frames(self) -> u8 {
        self.frames
    }

    pub fn to_total_frames(self) -> u64 {
        u64::from(self.minutes) * FRAMES_PER_MINUTE
            + u64::from(self.seconds) * FRAMES_PER_SECOND
            + u64::from(self.frames)
    }

    pub fn from_total_frames(total_frames: u64) -> Result<Self, CueSheetError> {
        let minutes = total_frames / FRAMES_PER_MINUTE;
        if minutes > u64::from(MAX_MINUTES) {
            return Err(CueSheetError::MinutesOverflow(
                MAX_MINUTES.saturating_add(1),
            ));
        }
        let rem = total_frames % FRAMES_PER_MINUTE;
        let seconds = (rem / FRAMES_PER_SECOND) as u8;
        let frames = (rem % FRAMES_PER_SECOND) as u8;
        Self::new(minutes as u32, seconds, frames)
    }

    pub fn from_seconds_f64(seconds: f64) -> Result<Self, CueSheetError> {
        if !seconds.is_finite() {
            return Err(CueSheetError::NonFiniteSeconds);
        }
        if seconds < 0.0 {
            return Err(CueSheetError::NegativeSeconds);
        }
        let rounded = (seconds * FRAMES_PER_SECOND as f64).round();
        if !rounded.is_finite() || rounded < 0.0 {
            return Err(CueSheetError::NonFiniteSeconds);
        }
        let max_frames = (u64::from(MAX_MINUTES) + 1) * FRAMES_PER_MINUTE;
        if rounded >= max_frames as f64 {
            return Err(CueSheetError::MinutesOverflow(
                MAX_MINUTES.saturating_add(1),
            ));
        }
        Self::from_total_frames(rounded as u64)
    }

    pub fn to_seconds_f64(self) -> f64 {
        self.to_total_frames() as f64 / FRAMES_PER_SECOND as f64
    }

    pub fn duration_until(self, end: Self) -> Result<Self, CueSheetError> {
        let start_frames = self.to_total_frames();
        let end_frames = end.to_total_frames();
        if end_frames < start_frames {
            return Err(CueSheetError::InvalidDurationRange);
        }
        Self::from_total_frames(end_frames - start_frames)
    }

    pub fn parse(input: &str) -> Result<Self, CueSheetError> {
        let trimmed = input.trim();
        let parts: Vec<&str> = trimmed.split(':').collect();
        if parts.len() != 3 {
            return Err(CueSheetError::InvalidTimecodeFormat(trimmed.to_string()));
        }
        let min_part = parts[0];
        let sec_part = parts[1];
        let frame_part = parts[2];
        if min_part.len() < 2
            || sec_part.len() != 2
            || frame_part.len() != 2
            || !min_part.bytes().all(|b| b.is_ascii_digit())
            || !sec_part.bytes().all(|b| b.is_ascii_digit())
            || !frame_part.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(CueSheetError::InvalidTimecodeFormat(trimmed.to_string()));
        }
        let minutes = min_part
            .parse::<u32>()
            .map_err(|_| CueSheetError::InvalidTimecodeFormat(trimmed.to_string()))?;
        let seconds = sec_part
            .parse::<u8>()
            .map_err(|_| CueSheetError::InvalidTimecodeFormat(trimmed.to_string()))?;
        let frames = frame_part
            .parse::<u8>()
            .map_err(|_| CueSheetError::InvalidTimecodeFormat(trimmed.to_string()))?;
        Self::new(minutes, seconds, frames)
    }

    pub fn format_cue(self) -> String {
        format!("{:02}:{:02}:{:02}", self.minutes, self.seconds, self.frames)
    }
}

impl fmt::Display for CueTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_cue())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Isrc(String);

impl Isrc {
    pub fn parse(input: &str) -> Result<Self, CueSheetError> {
        let trimmed = input.trim();
        let bytes = trimmed.as_bytes();
        if bytes.len() != ISRC_LENGTH {
            return Err(CueSheetError::InvalidIsrc(trimmed.to_string()));
        }
        let country_ok = bytes[0].is_ascii_uppercase() && bytes[1].is_ascii_uppercase();
        let registrant_ok = bytes[2..5]
            .iter()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
        let year_ok = bytes[5..7].iter().all(|b| b.is_ascii_digit());
        let designation_ok = bytes[7..12].iter().all(|b| b.is_ascii_digit());
        if !(country_ok && registrant_ok && year_ok && designation_ok) {
            return Err(CueSheetError::InvalidIsrc(trimmed.to_string()));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Isrc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

pub fn validate_metadata_text(
    field_name: &str,
    value: &str,
    max_len: usize,
) -> Result<String, CueSheetError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(CueSheetError::EmptyMetadataField(field_name.to_string()));
    }
    let char_count = trimmed.chars().count();
    if char_count > max_len {
        return Err(CueSheetError::MetadataTooLong {
            field: field_name.to_string(),
            len: char_count,
            max: max_len,
        });
    }
    if trimmed.chars().any(|c| c.is_control() || c == '"') {
        return Err(CueSheetError::InvalidMetadataCharacter(
            field_name.to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn validate_catalog_number(value: &str) -> Result<String, CueSheetError> {
    let trimmed = value.trim();
    if trimmed.len() != CATALOG_LENGTH || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CueSheetError::InvalidCatalog(trimmed.to_string()));
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioFileFormat {
    Wave,
    Mp3,
    Aiff,
    Flac,
    Binary,
    Motorola,
}

impl AudioFileFormat {
    pub fn as_cue_keyword(self) -> &'static str {
        match self {
            Self::Wave => "WAVE",
            Self::Mp3 => "MP3",
            Self::Aiff => "AIFF",
            Self::Flac => "FLAC",
            Self::Binary => "BINARY",
            Self::Motorola => "MOTOROLA",
        }
    }

    pub fn parse(input: &str) -> Result<Self, CueSheetError> {
        match input.trim() {
            "WAVE" => Ok(Self::Wave),
            "MP3" => Ok(Self::Mp3),
            "AIFF" => Ok(Self::Aiff),
            "FLAC" => Ok(Self::Flac),
            "BINARY" => Ok(Self::Binary),
            "MOTOROLA" => Ok(Self::Motorola),
            other => Err(CueSheetError::InvalidAudioFileFormat(other.to_string())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackMode {
    Audio,
    Mode1_2048,
    Mode1_2352,
    Mode2_2336,
    Mode2_2352,
}

impl TrackMode {
    pub fn as_cue_keyword(self) -> &'static str {
        match self {
            Self::Audio => "AUDIO",
            Self::Mode1_2048 => "MODE1/2048",
            Self::Mode1_2352 => "MODE1/2352",
            Self::Mode2_2336 => "MODE2/2336",
            Self::Mode2_2352 => "MODE2/2352",
        }
    }

    pub fn parse(input: &str) -> Result<Self, CueSheetError> {
        match input.trim() {
            "AUDIO" => Ok(Self::Audio),
            "MODE1/2048" => Ok(Self::Mode1_2048),
            "MODE1/2352" => Ok(Self::Mode1_2352),
            "MODE2/2336" => Ok(Self::Mode2_2336),
            "MODE2/2352" => Ok(Self::Mode2_2352),
            other => Err(CueSheetError::InvalidTrackMode(other.to_string())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackFlag {
    Dcp,
    FourCh,
    Pre,
    Scms,
}

impl TrackFlag {
    pub fn as_cue_keyword(self) -> &'static str {
        match self {
            Self::Dcp => "DCP",
            Self::FourCh => "4CH",
            Self::Pre => "PRE",
            Self::Scms => "SCMS",
        }
    }

    pub fn parse(input: &str) -> Result<Self, CueSheetError> {
        match input.trim() {
            "DCP" => Ok(Self::Dcp),
            "4CH" => Ok(Self::FourCh),
            "PRE" => Ok(Self::Pre),
            "SCMS" => Ok(Self::Scms),
            other => Err(CueSheetError::InvalidTrackFlag(other.to_string())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackIndex {
    pub number: u8,
    pub position: CueTimecode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueTrack {
    pub number: u8,
    pub mode: TrackMode,
    pub title: Option<String>,
    pub performer: Option<String>,
    pub songwriter: Option<String>,
    pub isrc: Option<Isrc>,
    pub flags: Vec<TrackFlag>,
    pub pregap: Option<CueTimecode>,
    pub postgap: Option<CueTimecode>,
    pub indexes: Vec<TrackIndex>,
}

impl CueTrack {
    pub fn index_01(&self) -> Option<CueTimecode> {
        self.indexes
            .iter()
            .find(|idx| idx.number == 1)
            .map(|idx| idx.position)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueFile {
    pub name: String,
    pub format: AudioFileFormat,
    pub tracks: Vec<CueTrack>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterMarker {
    pub index: u32,
    pub title: String,
    pub start: CueTimecode,
    pub performer: Option<String>,
    pub isrc: Option<Isrc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSheet {
    pub catalog: Option<String>,
    pub title: Option<String>,
    pub performer: Option<String>,
    pub songwriter: Option<String>,
    pub rem_fields: Vec<(String, String)>,
    pub files: Vec<CueFile>,
}

impl CueSheet {
    pub fn validate(&self) -> Result<(), CueSheetError> {
        if let Some(catalog) = &self.catalog {
            validate_catalog_number(catalog)?;
        }
        if let Some(title) = &self.title {
            validate_metadata_text("TITLE", title, CD_TEXT_MAX_LEN)?;
        }
        if let Some(performer) = &self.performer {
            validate_metadata_text("PERFORMER", performer, CD_TEXT_MAX_LEN)?;
        }
        if let Some(songwriter) = &self.songwriter {
            validate_metadata_text("SONGWRITER", songwriter, CD_TEXT_MAX_LEN)?;
        }
        for (key, val) in &self.rem_fields {
            validate_metadata_text("REM 键", key, CD_TEXT_MAX_LEN)?;
            validate_metadata_text("REM 值", val, CHAPTER_TITLE_MAX_LEN)?;
        }
        if self.files.is_empty() {
            return Err(CueSheetError::EmptyFileList);
        }

        let mut prev_track_number: Option<u8> = None;
        for file in &self.files {
            validate_metadata_text("FILE", &file.name, CHAPTER_TITLE_MAX_LEN)?;
            if file.tracks.is_empty() {
                return Err(CueSheetError::EmptyTrackList(file.name.clone()));
            }
            let mut prev_file_time: Option<CueTimecode> = None;
            for track in &file.tracks {
                if track.number == 0 || track.number > MAX_TRACK_NUMBER {
                    return Err(CueSheetError::InvalidTrackNumber(track.number));
                }
                if let Some(prev) = prev_track_number
                    && track.number <= prev
                {
                    return Err(CueSheetError::TrackNumberNotIncreasing {
                        previous: prev,
                        current: track.number,
                    });
                }
                prev_track_number = Some(track.number);

                if let Some(title) = &track.title {
                    validate_metadata_text("TITLE", title, CD_TEXT_MAX_LEN)?;
                }
                if let Some(performer) = &track.performer {
                    validate_metadata_text("PERFORMER", performer, CD_TEXT_MAX_LEN)?;
                }
                if let Some(songwriter) = &track.songwriter {
                    validate_metadata_text("SONGWRITER", songwriter, CD_TEXT_MAX_LEN)?;
                }
                if let Some(isrc) = &track.isrc {
                    Isrc::parse(isrc.as_str())?;
                }
                let mut seen_flags = BTreeSet::new();
                for flag in &track.flags {
                    if !seen_flags.insert(*flag) {
                        return Err(CueSheetError::DuplicateTrackFlag {
                            track: track.number,
                            flag: flag.as_cue_keyword().to_string(),
                        });
                    }
                }

                let mut prev_idx_num: Option<u8> = None;
                let mut has_index_01 = false;
                for idx in &track.indexes {
                    if idx.number > MAX_INDEX_NUMBER {
                        return Err(CueSheetError::InvalidIndexNumber(idx.number));
                    }
                    if let Some(prev) = prev_idx_num
                        && idx.number <= prev
                    {
                        return Err(CueSheetError::IndexNumberNotIncreasing {
                            track: track.number,
                            previous: prev,
                            current: idx.number,
                        });
                    }
                    prev_idx_num = Some(idx.number);
                    if idx.number == 1 {
                        has_index_01 = true;
                    }
                    if let Some(prev_tc) = prev_file_time
                        && idx.position <= prev_tc
                    {
                        return Err(CueSheetError::TimeIndexNotIncreasing {
                            track: track.number,
                            previous: prev_tc.format_cue(),
                            current: idx.position.format_cue(),
                        });
                    }
                    prev_file_time = Some(idx.position);
                }
                if !has_index_01 {
                    return Err(CueSheetError::MissingIndex01(track.number));
                }
            }
        }
        Ok(())
    }

    pub fn export_cue_text(&self) -> Result<String, CueSheetError> {
        self.validate()?;
        let mut lines: Vec<String> = Vec::new();
        for (key, val) in &self.rem_fields {
            if val.contains(' ') {
                lines.push(format!("REM {key} \"{val}\""));
            } else {
                lines.push(format!("REM {key} {val}"));
            }
        }
        if let Some(catalog) = &self.catalog {
            lines.push(format!("CATALOG {catalog}"));
        }
        if let Some(performer) = &self.performer {
            lines.push(format!("PERFORMER \"{performer}\""));
        }
        if let Some(title) = &self.title {
            lines.push(format!("TITLE \"{title}\""));
        }
        if let Some(songwriter) = &self.songwriter {
            lines.push(format!("SONGWRITER \"{songwriter}\""));
        }
        for file in &self.files {
            lines.push(format!(
                "FILE \"{}\" {}",
                file.name,
                file.format.as_cue_keyword()
            ));
            for track in &file.tracks {
                lines.push(format!(
                    "  TRACK {:02} {}",
                    track.number,
                    track.mode.as_cue_keyword()
                ));
                if let Some(title) = &track.title {
                    lines.push(format!("    TITLE \"{title}\""));
                }
                if let Some(performer) = &track.performer {
                    lines.push(format!("    PERFORMER \"{performer}\""));
                }
                if let Some(songwriter) = &track.songwriter {
                    lines.push(format!("    SONGWRITER \"{songwriter}\""));
                }
                if let Some(isrc) = &track.isrc {
                    lines.push(format!("    ISRC {}", isrc.as_str()));
                }
                if !track.flags.is_empty() {
                    let flag_text: Vec<&str> =
                        track.flags.iter().map(|f| f.as_cue_keyword()).collect();
                    lines.push(format!("    FLAGS {}", flag_text.join(" ")));
                }
                if let Some(pregap) = track.pregap {
                    lines.push(format!("    PREGAP {}", pregap.format_cue()));
                }
                for idx in &track.indexes {
                    lines.push(format!(
                        "    INDEX {:02} {}",
                        idx.number,
                        idx.position.format_cue()
                    ));
                }
                if let Some(postgap) = track.postgap {
                    lines.push(format!("    POSTGAP {}", postgap.format_cue()));
                }
            }
        }
        let mut out = lines.join("\n");
        out.push('\n');
        Ok(out)
    }

    pub fn parse_cue_text(text: &str) -> Result<Self, CueSheetError> {
        let mut sheet = Self {
            catalog: None,
            title: None,
            performer: None,
            songwriter: None,
            rem_fields: Vec::new(),
            files: Vec::new(),
        };

        for (idx, raw_line) in text.lines().enumerate() {
            let line_no = idx + 1;
            let trimmed = raw_line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let (keyword, rest) = split_keyword(trimmed);
            match keyword {
                "REM" => {
                    let (key, val_raw) = split_keyword(rest);
                    if key.is_empty() || val_raw.is_empty() {
                        return Err(CueSheetError::ParseError {
                            line: line_no,
                            detail: "REM 行必须包含键与值".to_string(),
                        });
                    }
                    let val = unquote_cue_value(val_raw);
                    sheet.rem_fields.push((key.to_string(), val));
                }
                "CATALOG" => {
                    let catalog = validate_catalog_number(rest)?;
                    sheet.catalog = Some(catalog);
                }
                "PERFORMER" => {
                    let val = unquote_cue_value(rest);
                    if let Some(track) = current_track_mut(&mut sheet) {
                        track.performer = Some(val);
                    } else {
                        sheet.performer = Some(val);
                    }
                }
                "TITLE" => {
                    let val = unquote_cue_value(rest);
                    if let Some(track) = current_track_mut(&mut sheet) {
                        track.title = Some(val);
                    } else {
                        sheet.title = Some(val);
                    }
                }
                "SONGWRITER" => {
                    let val = unquote_cue_value(rest);
                    if let Some(track) = current_track_mut(&mut sheet) {
                        track.songwriter = Some(val);
                    } else {
                        sheet.songwriter = Some(val);
                    }
                }
                "FILE" => {
                    let (file_name, format_str) = parse_file_args(rest, line_no)?;
                    let format = AudioFileFormat::parse(format_str)?;
                    sheet.files.push(CueFile {
                        name: file_name,
                        format,
                        tracks: Vec::new(),
                    });
                }
                "TRACK" => {
                    let file = sheet
                        .files
                        .last_mut()
                        .ok_or_else(|| CueSheetError::ParseError {
                            line: line_no,
                            detail: "TRACK 必须出现在 FILE 声明之后".to_string(),
                        })?;
                    let (num_str, mode_str) = split_keyword(rest);
                    let number = num_str
                        .parse::<u8>()
                        .map_err(|_| CueSheetError::ParseError {
                            line: line_no,
                            detail: format!("无法解析音轨编号：'{num_str}'"),
                        })?;
                    let mode = TrackMode::parse(mode_str)?;
                    file.tracks.push(CueTrack {
                        number,
                        mode,
                        title: None,
                        performer: None,
                        songwriter: None,
                        isrc: None,
                        flags: Vec::new(),
                        pregap: None,
                        postgap: None,
                        indexes: Vec::new(),
                    });
                }
                "ISRC" => {
                    let track =
                        current_track_mut(&mut sheet).ok_or_else(|| CueSheetError::ParseError {
                            line: line_no,
                            detail: "ISRC 必须出现在 TRACK 声明之后".to_string(),
                        })?;
                    track.isrc = Some(Isrc::parse(rest)?);
                }
                "FLAGS" => {
                    let track =
                        current_track_mut(&mut sheet).ok_or_else(|| CueSheetError::ParseError {
                            line: line_no,
                            detail: "FLAGS 必须出现在 TRACK 声明之后".to_string(),
                        })?;
                    if rest.trim().is_empty() {
                        return Err(CueSheetError::ParseError {
                            line: line_no,
                            detail: "FLAGS 行不能为空".to_string(),
                        });
                    }
                    for token in rest.split_whitespace() {
                        track.flags.push(TrackFlag::parse(token)?);
                    }
                }
                "PREGAP" => {
                    let track =
                        current_track_mut(&mut sheet).ok_or_else(|| CueSheetError::ParseError {
                            line: line_no,
                            detail: "PREGAP 必须出现在 TRACK 声明之后".to_string(),
                        })?;
                    track.pregap = Some(CueTimecode::parse(rest)?);
                }
                "POSTGAP" => {
                    let track =
                        current_track_mut(&mut sheet).ok_or_else(|| CueSheetError::ParseError {
                            line: line_no,
                            detail: "POSTGAP 必须出现在 TRACK 声明之后".to_string(),
                        })?;
                    track.postgap = Some(CueTimecode::parse(rest)?);
                }
                "INDEX" => {
                    let track =
                        current_track_mut(&mut sheet).ok_or_else(|| CueSheetError::ParseError {
                            line: line_no,
                            detail: "INDEX 必须出现在 TRACK 声明之后".to_string(),
                        })?;
                    let (num_str, tc_str) = split_keyword(rest);
                    let number = num_str
                        .parse::<u8>()
                        .map_err(|_| CueSheetError::ParseError {
                            line: line_no,
                            detail: format!("无法解析索引编号：'{num_str}'"),
                        })?;
                    let position = CueTimecode::parse(tc_str)?;
                    track.indexes.push(TrackIndex { number, position });
                }
                other => {
                    return Err(CueSheetError::ParseError {
                        line: line_no,
                        detail: format!("未知关键字：'{other}'"),
                    });
                }
            }
        }

        sheet.validate()?;
        Ok(sheet)
    }

    pub fn to_chapter_markers(&self) -> Result<Vec<ChapterMarker>, CueSheetError> {
        self.validate()?;
        let mut chapters = Vec::new();
        let mut prev_tc: Option<CueTimecode> = None;
        for file in &self.files {
            for track in &file.tracks {
                let start = track
                    .index_01()
                    .ok_or(CueSheetError::MissingIndex01(track.number))?;
                if let Some(prev) = prev_tc
                    && start <= prev
                {
                    return Err(CueSheetError::ChapterTimeNotIncreasing {
                        chapter: u32::from(track.number),
                        previous: prev.format_cue(),
                        current: start.format_cue(),
                    });
                }
                prev_tc = Some(start);
                let title = track
                    .title
                    .clone()
                    .unwrap_or_else(|| format!("章节 {:02}", track.number));
                chapters.push(ChapterMarker {
                    index: u32::from(track.number),
                    title,
                    start,
                    performer: track.performer.clone(),
                    isrc: track.isrc.clone(),
                });
            }
        }
        Ok(chapters)
    }

    pub fn from_chapter_markers(
        album_title: &str,
        album_performer: &str,
        file_name: &str,
        format: AudioFileFormat,
        chapters: &[ChapterMarker],
    ) -> Result<Self, CueSheetError> {
        if chapters.is_empty() {
            return Err(CueSheetError::EmptyChapterList);
        }
        if chapters.len() > usize::from(MAX_TRACK_NUMBER) {
            return Err(CueSheetError::TooManyChapters(chapters.len()));
        }
        let title = validate_metadata_text("TITLE", album_title, CD_TEXT_MAX_LEN)?;
        let performer = validate_metadata_text("PERFORMER", album_performer, CD_TEXT_MAX_LEN)?;
        let valid_file = validate_metadata_text("FILE", file_name, CHAPTER_TITLE_MAX_LEN)?;

        let mut tracks = Vec::with_capacity(chapters.len());
        let mut prev_tc: Option<CueTimecode> = None;
        for (pos, ch) in chapters.iter().enumerate() {
            let track_num = (pos + 1) as u8;
            let ch_title = validate_metadata_text("TITLE", &ch.title, CD_TEXT_MAX_LEN)?;
            if let Some(prev) = prev_tc
                && ch.start <= prev
            {
                return Err(CueSheetError::ChapterTimeNotIncreasing {
                    chapter: u32::from(track_num),
                    previous: prev.format_cue(),
                    current: ch.start.format_cue(),
                });
            }
            prev_tc = Some(ch.start);
            let ch_performer = match &ch.performer {
                Some(p) => Some(validate_metadata_text("PERFORMER", p, CD_TEXT_MAX_LEN)?),
                None => None,
            };
            tracks.push(CueTrack {
                number: track_num,
                mode: TrackMode::Audio,
                title: Some(ch_title),
                performer: ch_performer,
                songwriter: None,
                isrc: ch.isrc.clone(),
                flags: Vec::new(),
                pregap: None,
                postgap: None,
                indexes: vec![TrackIndex {
                    number: 1,
                    position: ch.start,
                }],
            });
        }

        let sheet = Self {
            catalog: None,
            title: Some(title),
            performer: Some(performer),
            songwriter: None,
            rem_fields: Vec::new(),
            files: vec![CueFile {
                name: valid_file,
                format,
                tracks,
            }],
        };
        sheet.validate()?;
        Ok(sheet)
    }

    pub fn fingerprint_fnv1a64(&self) -> Result<u64, CueSheetError> {
        let exported = self.export_cue_text()?;
        let mut hash = FNV_OFFSET_BASIS;
        for byte in exported.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        Ok(hash)
    }
}

pub fn format_podcast_chapters(chapters: &[ChapterMarker]) -> Result<String, CueSheetError> {
    if chapters.is_empty() {
        return Err(CueSheetError::EmptyChapterList);
    }
    let mut lines = Vec::with_capacity(chapters.len());
    let mut prev_tc: Option<CueTimecode> = None;
    for (idx, ch) in chapters.iter().enumerate() {
        let num = (idx + 1) as u32;
        if let Some(prev) = prev_tc
            && ch.start <= prev
        {
            return Err(CueSheetError::ChapterTimeNotIncreasing {
                chapter: num,
                previous: prev.format_cue(),
                current: ch.start.format_cue(),
            });
        }
        prev_tc = Some(ch.start);
        let title = validate_metadata_text("章节标题", &ch.title, CHAPTER_TITLE_MAX_LEN)?;
        lines.push(format!("{} {title}", ch.start.format_cue()));
    }
    let mut out = lines.join("\n");
    out.push('\n');
    Ok(out)
}

pub fn parse_podcast_chapters(text: &str) -> Result<Vec<ChapterMarker>, CueSheetError> {
    let mut chapters = Vec::new();
    let mut prev_tc: Option<CueTimecode> = None;
    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (tc_str, title_str) = split_keyword(trimmed);
        if tc_str.is_empty() || title_str.is_empty() {
            return Err(CueSheetError::InvalidChapterLine {
                line: line_no,
                detail: "格式须为 'MM:SS:FF 章节标题'".to_string(),
            });
        }
        let start = CueTimecode::parse(tc_str)?;
        if let Some(prev) = prev_tc
            && start <= prev
        {
            return Err(CueSheetError::ChapterTimeNotIncreasing {
                chapter: (chapters.len() + 1) as u32,
                previous: prev.format_cue(),
                current: start.format_cue(),
            });
        }
        prev_tc = Some(start);
        let title = validate_metadata_text("章节标题", title_str, CHAPTER_TITLE_MAX_LEN)?;
        chapters.push(ChapterMarker {
            index: (chapters.len() + 1) as u32,
            title,
            start,
            performer: None,
            isrc: None,
        });
    }
    if chapters.is_empty() {
        return Err(CueSheetError::EmptyChapterList);
    }
    Ok(chapters)
}

fn current_track_mut(sheet: &mut CueSheet) -> Option<&mut CueTrack> {
    sheet.files.last_mut()?.tracks.last_mut()
}

fn split_keyword(line: &str) -> (&str, &str) {
    let trimmed = line.trim();
    match trimmed.find(|c: char| c.is_ascii_whitespace()) {
        Some(pos) => (trimmed[..pos].trim(), trimmed[pos..].trim()),
        None => (trimmed, ""),
    }
}

fn unquote_cue_value(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(stripped) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        stripped.to_string()
    } else {
        trimmed.to_string()
    }
}

fn parse_file_args(rest: &str, line_no: usize) -> Result<(String, &str), CueSheetError> {
    let trimmed = rest.trim();
    if let Some(after_open) = trimmed.strip_prefix('"') {
        let close_pos = after_open
            .find('"')
            .ok_or_else(|| CueSheetError::ParseError {
                line: line_no,
                detail: "FILE 文件名缺少闭合双引号".to_string(),
            })?;
        let name = after_open[..close_pos].to_string();
        let format_str = after_open[close_pos + 1..].trim();
        if format_str.is_empty() {
            return Err(CueSheetError::ParseError {
                line: line_no,
                detail: "FILE 声明缺少格式关键字".to_string(),
            });
        }
        Ok((name, format_str))
    } else {
        let (name, format_str) = split_keyword(trimmed);
        if name.is_empty() || format_str.is_empty() {
            return Err(CueSheetError::ParseError {
                line: line_no,
                detail: "FILE 声明缺少文件名或格式关键字".to_string(),
            });
        }
        Ok((name.to_string(), format_str))
    }
}

#[cfg(test)]
mod tests;
