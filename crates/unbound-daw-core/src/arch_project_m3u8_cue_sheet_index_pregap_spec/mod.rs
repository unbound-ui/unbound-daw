use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FRAMES_PER_SECOND: u64 = 75;
const SECONDS_PER_MINUTE: u64 = 60;
const FRAMES_PER_MINUTE: u64 = FRAMES_PER_SECOND * SECONDS_PER_MINUTE;
const MAX_TRACK_NUMBER: u8 = 99;
const MAX_INDEX_NUMBER: u8 = 99;
const MAX_SECONDS_VALUE: u8 = 59;
const MAX_FRAMES_VALUE: u8 = 74;
const CATALOG_LENGTH: usize = 13;
const ISRC_LENGTH: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueSpecError {
    EmptyInput,
    InvalidLine {
        line: usize,
        reason: String,
    },
    InvalidMsf {
        value: String,
        reason: String,
    },
    MsfOverflow {
        reason: String,
    },
    MsfUnderflow {
        reason: String,
    },
    InvalidTrackNumber {
        value: u8,
    },
    DuplicateTrack {
        track: u8,
    },
    TrackOrderViolation {
        previous: u8,
        current: u8,
    },
    InvalidIndexNumber {
        value: u8,
    },
    DuplicateIndex {
        track: u8,
        index: u8,
    },
    MissingIndex01 {
        track: u8,
    },
    NonMonotonicIndex {
        track: u8,
        previous_index: u8,
        current_index: u8,
    },
    TrackPositionRegression {
        previous_track: u8,
        current_track: u8,
    },
    InvalidTrackMode {
        value: String,
    },
    InvalidFileFormat {
        value: String,
    },
    MissingFileContext {
        line: usize,
        directive: String,
    },
    MissingTrackContext {
        line: usize,
        directive: String,
    },
    InvalidCatalog {
        value: String,
    },
    InvalidIsrc {
        value: String,
    },
    InvalidSampleRate {
        value: u32,
    },
    PregapConflict {
        track: u8,
        reason: String,
    },
}

impl fmt::Display for CueSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "CUE 文档内容为空，无法解析"),
            Self::InvalidLine { line, reason } => {
                write!(f, "第 {line} 行语法错误：{reason}")
            }
            Self::InvalidMsf { value, reason } => {
                write!(f, "无效的 MSF 时间码 `{value}`：{reason}")
            }
            Self::MsfOverflow { reason } => write!(f, "MSF 时间码运算溢出：{reason}"),
            Self::MsfUnderflow { reason } => write!(f, "MSF 时间码运算下溢：{reason}"),
            Self::InvalidTrackNumber { value } => {
                write!(f, "音轨编号 {value} 超出合法范围 1..=99")
            }
            Self::DuplicateTrack { track } => write!(f, "检测到重复的音轨编号 {track:02}"),
            Self::TrackOrderViolation { previous, current } => {
                write!(
                    f,
                    "音轨编号未严格递增：前一轨为 {previous:02}，当前轨为 {current:02}"
                )
            }
            Self::InvalidIndexNumber { value } => {
                write!(f, "索引编号 {value} 超出合法范围 0..=99")
            }
            Self::DuplicateIndex { track, index } => {
                write!(f, "音轨 {track:02} 存在重复索引 INDEX {index:02}")
            }
            Self::MissingIndex01 { track } => {
                write!(f, "音轨 {track:02} 缺少必需的 INDEX 01")
            }
            Self::NonMonotonicIndex {
                track,
                previous_index,
                current_index,
            } => write!(
                f,
                "音轨 {track:02} 索引时间码未按顺序递增：INDEX {previous_index:02} 到 INDEX {current_index:02}"
            ),
            Self::TrackPositionRegression {
                previous_track,
                current_track,
            } => write!(
                f,
                "同一文件内音轨时间码发生回退：音轨 {previous_track:02} 到音轨 {current_track:02}"
            ),
            Self::InvalidTrackMode { value } => write!(f, "不支持的音轨模式：{value}"),
            Self::InvalidFileFormat { value } => write!(f, "不支持的文件格式：{value}"),
            Self::MissingFileContext { line, directive } => {
                write!(f, "第 {line} 行指令 {directive} 之前缺少 FILE 声明")
            }
            Self::MissingTrackContext { line, directive } => {
                write!(f, "第 {line} 行指令 {directive} 之前缺少 TRACK 声明")
            }
            Self::InvalidCatalog { value } => {
                write!(f, "CATALOG 编号 `{value}` 无效，必须为 13 位 ASCII 数字")
            }
            Self::InvalidIsrc { value } => {
                write!(f, "ISRC 编号 `{value}` 无效，必须为 12 位 ASCII 字母或数字")
            }
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率 {value} 无效，必须大于 0")
            }
            Self::PregapConflict { track, reason } => {
                write!(f, "音轨 {track:02} 的 Pregap 定义冲突：{reason}")
            }
        }
    }
}

impl std::error::Error for CueSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MsfTimecode {
    pub minutes: u32,
    pub seconds: u8,
    pub frames: u8,
}

impl MsfTimecode {
    pub fn new(minutes: u32, seconds: u8, frames: u8) -> Result<Self, CueSpecError> {
        if seconds > MAX_SECONDS_VALUE {
            return Err(CueSpecError::InvalidMsf {
                value: format!("{minutes:02}:{seconds:02}:{frames:02}"),
                reason: String::from("秒数必须在 0..=59 范围内"),
            });
        }
        if frames > MAX_FRAMES_VALUE {
            return Err(CueSpecError::InvalidMsf {
                value: format!("{minutes:02}:{seconds:02}:{frames:02}"),
                reason: String::from("帧数必须在 0..=74 范围内"),
            });
        }
        Ok(Self {
            minutes,
            seconds,
            frames,
        })
    }

    pub fn zero() -> Self {
        Self {
            minutes: 0,
            seconds: 0,
            frames: 0,
        }
    }

    pub fn parse(input: &str) -> Result<Self, CueSpecError> {
        let trimmed = input.trim();
        let parts: Vec<&str> = trimmed.split(':').collect();
        if parts.len() != 3 {
            return Err(CueSpecError::InvalidMsf {
                value: trimmed.to_string(),
                reason: String::from("必须严格采用 MM:SS:FF 三段格式"),
            });
        }
        let min_str = parts[0];
        let sec_str = parts[1];
        let frm_str = parts[2];
        if min_str.len() < 2 || !is_ascii_digits(min_str) {
            return Err(CueSpecError::InvalidMsf {
                value: trimmed.to_string(),
                reason: String::from("分钟段必须为至少两位 ASCII 数字"),
            });
        }
        if sec_str.len() != 2 || !is_ascii_digits(sec_str) {
            return Err(CueSpecError::InvalidMsf {
                value: trimmed.to_string(),
                reason: String::from("秒段必须为两位 ASCII 数字"),
            });
        }
        if frm_str.len() != 2 || !is_ascii_digits(frm_str) {
            return Err(CueSpecError::InvalidMsf {
                value: trimmed.to_string(),
                reason: String::from("帧段必须为两位 ASCII 数字"),
            });
        }
        let minutes = min_str
            .parse::<u32>()
            .map_err(|_| CueSpecError::InvalidMsf {
                value: trimmed.to_string(),
                reason: String::from("分钟数超出 u32 表示范围"),
            })?;
        let seconds = sec_str
            .parse::<u8>()
            .map_err(|_| CueSpecError::InvalidMsf {
                value: trimmed.to_string(),
                reason: String::from("秒数解析失败"),
            })?;
        let frames = frm_str
            .parse::<u8>()
            .map_err(|_| CueSpecError::InvalidMsf {
                value: trimmed.to_string(),
                reason: String::from("帧数解析失败"),
            })?;
        Self::new(minutes, seconds, frames)
    }

    pub fn to_total_frames(self) -> Result<u64, CueSpecError> {
        let min_frames = u64::from(self.minutes)
            .checked_mul(FRAMES_PER_MINUTE)
            .ok_or_else(|| CueSpecError::MsfOverflow {
                reason: String::from("分钟转换为帧时溢出"),
            })?;
        let sec_frames = u64::from(self.seconds)
            .checked_mul(FRAMES_PER_SECOND)
            .ok_or_else(|| CueSpecError::MsfOverflow {
                reason: String::from("秒转换为帧时溢出"),
            })?;
        min_frames
            .checked_add(sec_frames)
            .and_then(|v| v.checked_add(u64::from(self.frames)))
            .ok_or_else(|| CueSpecError::MsfOverflow {
                reason: String::from("总帧数累加溢出"),
            })
    }

    pub fn from_total_frames(total_frames: u64) -> Result<Self, CueSpecError> {
        let minutes_u64 = total_frames / FRAMES_PER_MINUTE;
        let minutes = u32::try_from(minutes_u64).map_err(|_| CueSpecError::MsfOverflow {
            reason: String::from("总帧数对应的分钟数超出 u32 范围"),
        })?;
        let rem = total_frames % FRAMES_PER_MINUTE;
        let seconds =
            u8::try_from(rem / FRAMES_PER_SECOND).map_err(|_| CueSpecError::MsfOverflow {
                reason: String::from("秒数超出范围"),
            })?;
        let frames =
            u8::try_from(rem % FRAMES_PER_SECOND).map_err(|_| CueSpecError::MsfOverflow {
                reason: String::from("帧数超出范围"),
            })?;
        Self::new(minutes, seconds, frames)
    }

    pub fn checked_add_frames(self, delta: u64) -> Result<Self, CueSpecError> {
        let total = self.to_total_frames()?;
        let sum = total
            .checked_add(delta)
            .ok_or_else(|| CueSpecError::MsfOverflow {
                reason: String::from("帧偏移相加溢出"),
            })?;
        Self::from_total_frames(sum)
    }

    pub fn checked_sub_frames(self, earlier: Self) -> Result<u64, CueSpecError> {
        let lhs = self.to_total_frames()?;
        let rhs = earlier.to_total_frames()?;
        lhs.checked_sub(rhs)
            .ok_or_else(|| CueSpecError::MsfUnderflow {
                reason: String::from("结束时间码早于起始时间码"),
            })
    }

    pub fn checked_sub(self, earlier: Self) -> Result<Self, CueSpecError> {
        let diff = self.checked_sub_frames(earlier)?;
        Self::from_total_frames(diff)
    }

    pub fn to_samples(self, sample_rate_hz: u32) -> Result<u64, CueSpecError> {
        if sample_rate_hz == 0 {
            return Err(CueSpecError::InvalidSampleRate {
                value: sample_rate_hz,
            });
        }
        let frames = self.to_total_frames()?;
        let scaled = u128::from(frames)
            .checked_mul(u128::from(sample_rate_hz))
            .ok_or_else(|| CueSpecError::MsfOverflow {
                reason: String::from("采样点换算溢出"),
            })?;
        let samples = scaled / u128::from(FRAMES_PER_SECOND);
        u64::try_from(samples).map_err(|_| CueSpecError::MsfOverflow {
            reason: String::from("采样点结果超出 u64 范围"),
        })
    }

    pub fn to_millis(self) -> Result<u64, CueSpecError> {
        let frames = self.to_total_frames()?;
        let scaled =
            u128::from(frames)
                .checked_mul(1000)
                .ok_or_else(|| CueSpecError::MsfOverflow {
                    reason: String::from("毫秒换算溢出"),
                })?;
        let millis = scaled / u128::from(FRAMES_PER_SECOND);
        u64::try_from(millis).map_err(|_| CueSpecError::MsfOverflow {
            reason: String::from("毫秒结果超出 u64 范围"),
        })
    }

    pub fn format_cue(self) -> String {
        format!("{:02}:{:02}:{:02}", self.minutes, self.seconds, self.frames)
    }
}

impl fmt::Display for MsfTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_cue())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueIndexKind {
    Pregap,
    TrackStart,
    SubIndex(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CueIndex {
    pub number: u8,
    pub position: MsfTimecode,
}

impl CueIndex {
    pub fn from_number(number: u8, position: MsfTimecode) -> Result<Self, CueSpecError> {
        if number > MAX_INDEX_NUMBER {
            return Err(CueSpecError::InvalidIndexNumber { value: number });
        }
        Ok(Self { number, position })
    }

    pub fn kind(self) -> CueIndexKind {
        match self.number {
            0 => CueIndexKind::Pregap,
            1 => CueIndexKind::TrackStart,
            n => CueIndexKind::SubIndex(n),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueTrackMode {
    Audio,
    Cdg,
    Mode1_2048,
    Mode1_2352,
    Mode2_2336,
    Mode2_2352,
    Cdi2336,
    Cdi2352,
}

impl CueTrackMode {
    pub fn parse(token: &str) -> Result<Self, CueSpecError> {
        match token.trim().to_ascii_uppercase().as_str() {
            "AUDIO" => Ok(Self::Audio),
            "CDG" => Ok(Self::Cdg),
            "MODE1/2048" => Ok(Self::Mode1_2048),
            "MODE1/2352" => Ok(Self::Mode1_2352),
            "MODE2/2336" => Ok(Self::Mode2_2336),
            "MODE2/2352" => Ok(Self::Mode2_2352),
            "CDI/2336" => Ok(Self::Cdi2336),
            "CDI/2352" => Ok(Self::Cdi2352),
            _ => Err(CueSpecError::InvalidTrackMode {
                value: token.to_string(),
            }),
        }
    }

    pub fn as_cue_token(self) -> &'static str {
        match self {
            Self::Audio => "AUDIO",
            Self::Cdg => "CDG",
            Self::Mode1_2048 => "MODE1/2048",
            Self::Mode1_2352 => "MODE1/2352",
            Self::Mode2_2336 => "MODE2/2336",
            Self::Mode2_2352 => "MODE2/2352",
            Self::Cdi2336 => "CDI/2336",
            Self::Cdi2352 => "CDI/2352",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueFileFormat {
    Wave,
    Mp3,
    Aiff,
    Binary,
    Motorola,
}

impl CueFileFormat {
    pub fn parse(token: &str) -> Result<Self, CueSpecError> {
        match token.trim().to_ascii_uppercase().as_str() {
            "WAVE" => Ok(Self::Wave),
            "MP3" => Ok(Self::Mp3),
            "AIFF" => Ok(Self::Aiff),
            "BINARY" => Ok(Self::Binary),
            "MOTOROLA" => Ok(Self::Motorola),
            _ => Err(CueSpecError::InvalidFileFormat {
                value: token.to_string(),
            }),
        }
    }

    pub fn as_cue_token(self) -> &'static str {
        match self {
            Self::Wave => "WAVE",
            Self::Mp3 => "MP3",
            Self::Aiff => "AIFF",
            Self::Binary => "BINARY",
            Self::Motorola => "MOTOROLA",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CuePregapSource {
    None,
    ExplicitDirective,
    Index00Span,
    Combined,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CuePregapSpec {
    pub source: CuePregapSource,
    pub directive_duration: Option<MsfTimecode>,
    pub index00_position: Option<MsfTimecode>,
    pub index01_position: MsfTimecode,
    pub index00_span_frames: u64,
    pub directive_frames: u64,
    pub effective_gap_frames: u64,
}

impl CuePregapSpec {
    pub fn has_hidden_track_one_audio(self, track_number: u8) -> bool {
        track_number == 1
            && self.index00_position == Some(MsfTimecode::zero())
            && self.index00_span_frames > 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueFileEntry {
    pub path: String,
    pub format: CueFileFormat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueTrack {
    pub number: u8,
    pub mode: CueTrackMode,
    pub file_index: usize,
    pub title: Option<String>,
    pub performer: Option<String>,
    pub songwriter: Option<String>,
    pub isrc: Option<String>,
    pub flags: BTreeSet<String>,
    pub pregap: Option<MsfTimecode>,
    pub postgap: Option<MsfTimecode>,
    pub indices: BTreeMap<u8, CueIndex>,
}

impl CueTrack {
    pub fn index00(&self) -> Option<&CueIndex> {
        self.indices.get(&0)
    }

    pub fn index01(&self) -> Option<&CueIndex> {
        self.indices.get(&1)
    }

    pub fn validate_indices(&self) -> Result<(), CueSpecError> {
        if self.number == 0 || self.number > MAX_TRACK_NUMBER {
            return Err(CueSpecError::InvalidTrackNumber { value: self.number });
        }
        if let Some(isrc) = &self.isrc {
            if !is_valid_isrc(isrc) {
                return Err(CueSpecError::InvalidIsrc {
                    value: isrc.clone(),
                });
            }
        }
        if !self.indices.contains_key(&1) {
            return Err(CueSpecError::MissingIndex01 { track: self.number });
        }
        let mut prev: Option<(u8, u64)> = None;
        for (idx_num, idx) in &self.indices {
            if *idx_num > MAX_INDEX_NUMBER || idx.number != *idx_num {
                return Err(CueSpecError::InvalidIndexNumber { value: *idx_num });
            }
            let pos = idx.position.to_total_frames()?;
            if let Some((prev_num, prev_pos)) = prev {
                if pos < prev_pos || (prev_num == 0 && *idx_num == 1 && pos == prev_pos) {
                    return Err(CueSpecError::NonMonotonicIndex {
                        track: self.number,
                        previous_index: prev_num,
                        current_index: *idx_num,
                    });
                }
            }
            prev = Some((*idx_num, pos));
        }
        Ok(())
    }

    pub fn pregap_spec(&self) -> Result<CuePregapSpec, CueSpecError> {
        self.validate_indices()?;
        let index01 = match self.indices.get(&1) {
            Some(idx) => idx.position,
            None => return Err(CueSpecError::MissingIndex01 { track: self.number }),
        };
        let index00_position = self.indices.get(&0).map(|idx| idx.position);
        let index00_span_frames = match index00_position {
            Some(idx00) => index01.checked_sub_frames(idx00)?,
            None => 0,
        };
        let directive_frames = match self.pregap {
            Some(gap) => gap.to_total_frames()?,
            None => 0,
        };
        let effective_gap_frames = directive_frames
            .checked_add(index00_span_frames)
            .ok_or_else(|| CueSpecError::PregapConflict {
                track: self.number,
                reason: String::from("Pregap 总帧数累加溢出"),
            })?;
        let source = match (self.pregap.is_some(), index00_position.is_some()) {
            (false, false) => CuePregapSource::None,
            (true, false) => CuePregapSource::ExplicitDirective,
            (false, true) => CuePregapSource::Index00Span,
            (true, true) => CuePregapSource::Combined,
        };
        Ok(CuePregapSpec {
            source,
            directive_duration: self.pregap,
            index00_position,
            index01_position: index01,
            index00_span_frames,
            directive_frames,
            effective_gap_frames,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueTrackSegment {
    pub track_number: u8,
    pub file_index: usize,
    pub pregap_start: Option<MsfTimecode>,
    pub audio_start: MsfTimecode,
    pub audio_end: Option<MsfTimecode>,
    pub pregap_frames: u64,
    pub audio_frames: Option<u64>,
    pub postgap_frames: u64,
    pub pregap_source: CuePregapSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSheet {
    pub catalog: Option<String>,
    pub title: Option<String>,
    pub performer: Option<String>,
    pub songwriter: Option<String>,
    pub comments: Vec<String>,
    pub files: Vec<CueFileEntry>,
    pub tracks: BTreeMap<u8, CueTrack>,
}

impl CueSheet {
    pub fn parse(input: &str) -> Result<Self, CueSpecError> {
        let content = input.strip_prefix('\u{feff}').unwrap_or(input);
        if content.trim().is_empty() {
            return Err(CueSpecError::EmptyInput);
        }

        let mut sheet = Self {
            catalog: None,
            title: None,
            performer: None,
            songwriter: None,
            comments: Vec::new(),
            files: Vec::new(),
            tracks: BTreeMap::new(),
        };

        let mut current_file: Option<usize> = None;
        let mut current_track_num: Option<u8> = None;
        let mut last_track_num: Option<u8> = None;

        for (zero_idx, raw_line) in content.lines().enumerate() {
            let line_no = zero_idx + 1;
            let trimmed = raw_line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let (directive_raw, rest) = split_first_token(trimmed);
            let directive = directive_raw.to_ascii_uppercase();

            match directive.as_str() {
                "REM" => {
                    sheet.comments.push(rest.trim().to_string());
                }
                "CATALOG" => {
                    let value = unquote_token(rest.trim(), line_no, "CATALOG")?;
                    if !is_valid_catalog(&value) {
                        return Err(CueSpecError::InvalidCatalog { value });
                    }
                    sheet.catalog = Some(value);
                }
                "TITLE" => {
                    let value = unquote_token(rest.trim(), line_no, "TITLE")?;
                    if let Some(track_no) = current_track_num {
                        if let Some(track) = sheet.tracks.get_mut(&track_no) {
                            track.title = Some(value);
                        }
                    } else {
                        sheet.title = Some(value);
                    }
                }
                "PERFORMER" => {
                    let value = unquote_token(rest.trim(), line_no, "PERFORMER")?;
                    if let Some(track_no) = current_track_num {
                        if let Some(track) = sheet.tracks.get_mut(&track_no) {
                            track.performer = Some(value);
                        }
                    } else {
                        sheet.performer = Some(value);
                    }
                }
                "SONGWRITER" => {
                    let value = unquote_token(rest.trim(), line_no, "SONGWRITER")?;
                    if let Some(track_no) = current_track_num {
                        if let Some(track) = sheet.tracks.get_mut(&track_no) {
                            track.songwriter = Some(value);
                        }
                    } else {
                        sheet.songwriter = Some(value);
                    }
                }
                "FILE" => {
                    let tokens = tokenize_cue_args(rest, line_no)?;
                    if tokens.len() != 2 {
                        return Err(CueSpecError::InvalidLine {
                            line: line_no,
                            reason: String::from("FILE 指令必须包含文件路径和格式两个参数"),
                        });
                    }
                    let format = CueFileFormat::parse(&tokens[1])?;
                    sheet.files.push(CueFileEntry {
                        path: tokens[0].clone(),
                        format,
                    });
                    current_file = Some(sheet.files.len() - 1);
                    current_track_num = None;
                }
                "TRACK" => {
                    let file_index = match current_file {
                        Some(idx) => idx,
                        None => {
                            return Err(CueSpecError::MissingFileContext {
                                line: line_no,
                                directive: String::from("TRACK"),
                            });
                        }
                    };
                    let tokens = tokenize_cue_args(rest, line_no)?;
                    if tokens.len() != 2 {
                        return Err(CueSpecError::InvalidLine {
                            line: line_no,
                            reason: String::from("TRACK 指令必须包含音轨编号和模式两个参数"),
                        });
                    }
                    let track_no = parse_two_digit_u8(&tokens[0], line_no, "TRACK 编号")?;
                    if track_no == 0 || track_no > MAX_TRACK_NUMBER {
                        return Err(CueSpecError::InvalidTrackNumber { value: track_no });
                    }
                    if sheet.tracks.contains_key(&track_no) {
                        return Err(CueSpecError::DuplicateTrack { track: track_no });
                    }
                    if let Some(prev_no) = last_track_num {
                        if track_no <= prev_no {
                            return Err(CueSpecError::TrackOrderViolation {
                                previous: prev_no,
                                current: track_no,
                            });
                        }
                    }
                    let mode = CueTrackMode::parse(&tokens[1])?;
                    sheet.tracks.insert(
                        track_no,
                        CueTrack {
                            number: track_no,
                            mode,
                            file_index,
                            title: None,
                            performer: None,
                            songwriter: None,
                            isrc: None,
                            flags: BTreeSet::new(),
                            pregap: None,
                            postgap: None,
                            indices: BTreeMap::new(),
                        },
                    );
                    current_track_num = Some(track_no);
                    last_track_num = Some(track_no);
                }
                "FLAGS" => {
                    let track_no = require_track(current_track_num, line_no, "FLAGS")?;
                    let tokens = tokenize_cue_args(rest, line_no)?;
                    if tokens.is_empty() {
                        return Err(CueSpecError::InvalidLine {
                            line: line_no,
                            reason: String::from("FLAGS 指令至少需要一个标志位"),
                        });
                    }
                    if let Some(track) = sheet.tracks.get_mut(&track_no) {
                        for flag in tokens {
                            track.flags.insert(flag.to_ascii_uppercase());
                        }
                    }
                }
                "ISRC" => {
                    let track_no = require_track(current_track_num, line_no, "ISRC")?;
                    let value = unquote_token(rest.trim(), line_no, "ISRC")?;
                    if !is_valid_isrc(&value) {
                        return Err(CueSpecError::InvalidIsrc { value });
                    }
                    if let Some(track) = sheet.tracks.get_mut(&track_no) {
                        track.isrc = Some(value);
                    }
                }
                "PREGAP" => {
                    let track_no = require_track(current_track_num, line_no, "PREGAP")?;
                    let gap = MsfTimecode::parse(rest.trim())?;
                    if let Some(track) = sheet.tracks.get_mut(&track_no) {
                        track.pregap = Some(gap);
                    }
                }
                "POSTGAP" => {
                    let track_no = require_track(current_track_num, line_no, "POSTGAP")?;
                    let gap = MsfTimecode::parse(rest.trim())?;
                    if let Some(track) = sheet.tracks.get_mut(&track_no) {
                        track.postgap = Some(gap);
                    }
                }
                "INDEX" => {
                    let track_no = require_track(current_track_num, line_no, "INDEX")?;
                    let tokens = tokenize_cue_args(rest, line_no)?;
                    if tokens.len() != 2 {
                        return Err(CueSpecError::InvalidLine {
                            line: line_no,
                            reason: String::from("INDEX 指令必须包含索引号和 MSF 时间码两个参数"),
                        });
                    }
                    let idx_no = parse_two_digit_u8(&tokens[0], line_no, "INDEX 编号")?;
                    let pos = MsfTimecode::parse(&tokens[1])?;
                    let cue_index = CueIndex::from_number(idx_no, pos)?;
                    if let Some(track) = sheet.tracks.get_mut(&track_no) {
                        if track.indices.contains_key(&idx_no) {
                            return Err(CueSpecError::DuplicateIndex {
                                track: track_no,
                                index: idx_no,
                            });
                        }
                        track.indices.insert(idx_no, cue_index);
                    }
                }
                _ => {
                    return Err(CueSpecError::InvalidLine {
                        line: line_no,
                        reason: format!("未知指令 `{directive_raw}`"),
                    });
                }
            }
        }

        sheet.validate()?;
        Ok(sheet)
    }

    pub fn validate(&self) -> Result<(), CueSpecError> {
        if let Some(catalog) = &self.catalog {
            if !is_valid_catalog(catalog) {
                return Err(CueSpecError::InvalidCatalog {
                    value: catalog.clone(),
                });
            }
        }
        let mut prev_track: Option<&CueTrack> = None;
        for track in self.tracks.values() {
            track.validate_indices()?;
            if let Some(prev) = prev_track {
                if track.number <= prev.number {
                    return Err(CueSpecError::TrackOrderViolation {
                        previous: prev.number,
                        current: track.number,
                    });
                }
                if track.file_index == prev.file_index {
                    let prev_idx01 = match prev.indices.get(&1) {
                        Some(idx) => idx.position.to_total_frames()?,
                        None => return Err(CueSpecError::MissingIndex01 { track: prev.number }),
                    };
                    let curr_anchor = match track.indices.get(&0) {
                        Some(idx00) => idx00.position.to_total_frames()?,
                        None => match track.indices.get(&1) {
                            Some(idx01) => idx01.position.to_total_frames()?,
                            None => {
                                return Err(CueSpecError::MissingIndex01 {
                                    track: track.number,
                                });
                            }
                        },
                    };
                    if curr_anchor < prev_idx01 {
                        return Err(CueSpecError::TrackPositionRegression {
                            previous_track: prev.number,
                            current_track: track.number,
                        });
                    }
                }
            }
            prev_track = Some(track);
        }
        Ok(())
    }

    pub fn track_segments(
        &self,
        file_end_frames: &BTreeMap<usize, u64>,
    ) -> Result<Vec<CueTrackSegment>, CueSpecError> {
        self.validate()?;
        let ordered: Vec<&CueTrack> = self.tracks.values().collect();
        let mut segments = Vec::with_capacity(ordered.len());

        for (i, track) in ordered.iter().enumerate() {
            let pregap_spec = track.pregap_spec()?;
            let audio_start = pregap_spec.index01_position;
            let audio_start_frames = audio_start.to_total_frames()?;
            let postgap_frames = match track.postgap {
                Some(gap) => gap.to_total_frames()?,
                None => 0,
            };

            let end_frames: Option<u64> =
                if i + 1 < ordered.len() && ordered[i + 1].file_index == track.file_index {
                    let next_track = ordered[i + 1];
                    let next_anchor = match next_track.indices.get(&0) {
                        Some(idx00) => idx00.position.to_total_frames()?,
                        None => match next_track.indices.get(&1) {
                            Some(idx01) => idx01.position.to_total_frames()?,
                            None => {
                                return Err(CueSpecError::MissingIndex01 {
                                    track: next_track.number,
                                });
                            }
                        },
                    };
                    Some(next_anchor)
                } else {
                    file_end_frames.get(&track.file_index).copied()
                };

            let (audio_end, audio_frames) = match end_frames {
                Some(end_f) => {
                    if end_f < audio_start_frames {
                        return Err(CueSpecError::MsfUnderflow {
                            reason: format!(
                                "音轨 {:02} 结束帧 {} 早于音频起始帧 {}",
                                track.number, end_f, audio_start_frames
                            ),
                        });
                    }
                    let end_msf = MsfTimecode::from_total_frames(end_f)?;
                    (Some(end_msf), Some(end_f - audio_start_frames))
                }
                None => (None, None),
            };

            segments.push(CueTrackSegment {
                track_number: track.number,
                file_index: track.file_index,
                pregap_start: pregap_spec.index00_position,
                audio_start,
                audio_end,
                pregap_frames: pregap_spec.effective_gap_frames,
                audio_frames,
                postgap_frames,
                pregap_source: pregap_spec.source,
            });
        }

        Ok(segments)
    }

    pub fn to_cue_text(&self) -> Result<String, CueSpecError> {
        self.validate()?;
        let mut lines = Vec::new();
        for comment in &self.comments {
            lines.push(format!("REM {comment}"));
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

        let mut active_file: Option<usize> = None;
        for track in self.tracks.values() {
            if active_file != Some(track.file_index) {
                if let Some(file_entry) = self.files.get(track.file_index) {
                    lines.push(format!(
                        "FILE \"{}\" {}",
                        file_entry.path,
                        file_entry.format.as_cue_token()
                    ));
                }
                active_file = Some(track.file_index);
            }
            lines.push(format!(
                "  TRACK {:02} {}",
                track.number,
                track.mode.as_cue_token()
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
                lines.push(format!("    ISRC {isrc}"));
            }
            if !track.flags.is_empty() {
                let joined: Vec<&str> = track.flags.iter().map(String::as_str).collect();
                lines.push(format!("    FLAGS {}", joined.join(" ")));
            }
            if let Some(pregap) = track.pregap {
                lines.push(format!("    PREGAP {}", pregap.format_cue()));
            }
            for idx in track.indices.values() {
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
        Ok(lines.join("\n"))
    }
}

fn is_ascii_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn is_valid_catalog(value: &str) -> bool {
    value.len() == CATALOG_LENGTH && is_ascii_digits(value)
}

fn is_valid_isrc(value: &str) -> bool {
    value.len() == ISRC_LENGTH && value.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn split_first_token(input: &str) -> (&str, &str) {
    match input.find(char::is_whitespace) {
        Some(pos) => (&input[..pos], &input[pos..]),
        None => (input, ""),
    }
}

fn require_track(
    current_track_num: Option<u8>,
    line: usize,
    directive: &str,
) -> Result<u8, CueSpecError> {
    match current_track_num {
        Some(track_no) => Ok(track_no),
        None => Err(CueSpecError::MissingTrackContext {
            line,
            directive: directive.to_string(),
        }),
    }
}

fn parse_two_digit_u8(token: &str, line: usize, label: &str) -> Result<u8, CueSpecError> {
    if token.is_empty() || token.len() > 2 || !is_ascii_digits(token) {
        return Err(CueSpecError::InvalidLine {
            line,
            reason: format!("{label} `{token}` 必须为 1 至 2 位 ASCII 数字"),
        });
    }
    token.parse::<u8>().map_err(|_| CueSpecError::InvalidLine {
        line,
        reason: format!("{label} `{token}` 解析失败"),
    })
}

fn unquote_token(raw: &str, line: usize, directive: &str) -> Result<String, CueSpecError> {
    if raw.is_empty() {
        return Err(CueSpecError::InvalidLine {
            line,
            reason: format!("{directive} 指令缺少参数"),
        });
    }
    if let Some(after_open) = raw.strip_prefix('"') {
        match after_open.strip_suffix('"') {
            Some(inner) => Ok(inner.to_string()),
            None => Err(CueSpecError::InvalidLine {
                line,
                reason: format!("{directive} 指令字符串引号未闭合"),
            }),
        }
    } else {
        Ok(raw.to_string())
    }
}

fn tokenize_cue_args(input: &str, line: usize) -> Result<Vec<String>, CueSpecError> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        if ch == '"' {
            chars.next();
            let mut buf = String::new();
            let mut closed = false;
            for next_ch in chars.by_ref() {
                if next_ch == '"' {
                    closed = true;
                    break;
                }
                buf.push(next_ch);
            }
            if !closed {
                return Err(CueSpecError::InvalidLine {
                    line,
                    reason: String::from("参数中的双引号未闭合"),
                });
            }
            tokens.push(buf);
        } else {
            let mut buf = String::new();
            while let Some(&next_ch) = chars.peek() {
                if next_ch.is_whitespace() {
                    break;
                }
                buf.push(next_ch);
                chars.next();
            }
            tokens.push(buf);
        }
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests;
