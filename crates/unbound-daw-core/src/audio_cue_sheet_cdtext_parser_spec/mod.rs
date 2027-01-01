use std::fmt;

const CD_FRAMES_PER_SECOND: u64 = 75;
const SECONDS_PER_MINUTE: u64 = 60;
const CD_SAMPLE_RATE_HZ: u64 = 44_100;
const SAMPLES_PER_CD_FRAME_44100: u64 = 588;
const MIN_TRACK_NUMBER: u8 = 1;
const MAX_TRACK_NUMBER: u8 = 99;
const MAX_INDEX_NUMBER: u8 = 99;
const CATALOG_LENGTH: usize = 13;
const ISRC_LENGTH: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueSheetErrorKind {
    EmptyInput,
    Syntax,
    TimecodeFormat,
    TimecodeRange,
    InvalidCatalog,
    InvalidIsrc,
    InvalidTrackNumber,
    InvalidIndexNumber,
    TrackNotMonotonic,
    TrackOverlap,
    IndexNotMonotonic,
    MissingIndex01,
    MissingFile,
    MissingTrack,
    DuplicateTrack,
    DuplicateCatalog,
    DuplicateIsrc,
    UnsupportedSampleRate,
    ArithmeticOverflow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSheetError {
    pub kind: CueSheetErrorKind,
    pub line: Option<usize>,
    pub message: String,
}

impl CueSheetError {
    pub fn new(kind: CueSheetErrorKind, line: Option<usize>, message: impl Into<String>) -> Self {
        Self {
            kind,
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for CueSheetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line_no) => write!(f, "第 {} 行错误：{}", line_no, self.message),
            None => write!(f, "错误：{}", self.message),
        }
    }
}

impl std::error::Error for CueSheetError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct CueTimecode {
    pub minutes: u32,
    pub seconds: u8,
    pub frames: u8,
}

impl CueTimecode {
    pub fn new(minutes: u32, seconds: u8, frames: u8) -> Result<Self, CueSheetError> {
        if seconds >= SECONDS_PER_MINUTE as u8 {
            return Err(CueSheetError::new(
                CueSheetErrorKind::TimecodeRange,
                None,
                format!("秒字段超出范围（允许 00..=59，实际 {}）", seconds),
            ));
        }
        if frames >= CD_FRAMES_PER_SECOND as u8 {
            return Err(CueSheetError::new(
                CueSheetErrorKind::TimecodeRange,
                None,
                format!("帧字段超出范围（允许 00..=74，实际 {}）", frames),
            ));
        }
        Ok(Self {
            minutes,
            seconds,
            frames,
        })
    }

    pub fn parse(input: &str) -> Result<Self, CueSheetError> {
        Self::parse_at_line(input, None)
    }

    fn parse_at_line(input: &str, line: Option<usize>) -> Result<Self, CueSheetError> {
        let trimmed = input.trim();
        let parts: Vec<&str> = trimmed.split(':').collect();
        if parts.len() != 3 {
            return Err(CueSheetError::new(
                CueSheetErrorKind::TimecodeFormat,
                line,
                format!("时间码格式无效，应为 MM:SS:FF，实际为 `{}`", trimmed),
            ));
        }
        let mm_str = parts[0];
        let ss_str = parts[1];
        let ff_str = parts[2];
        if mm_str.len() < 2 || !mm_str.bytes().all(|b| b.is_ascii_digit()) {
            return Err(CueSheetError::new(
                CueSheetErrorKind::TimecodeFormat,
                line,
                format!("时间码分钟字段无效：`{}`", mm_str),
            ));
        }
        if ss_str.len() != 2 || !ss_str.bytes().all(|b| b.is_ascii_digit()) {
            return Err(CueSheetError::new(
                CueSheetErrorKind::TimecodeFormat,
                line,
                format!("时间码秒字段必须为两位数字：`{}`", ss_str),
            ));
        }
        if ff_str.len() != 2 || !ff_str.bytes().all(|b| b.is_ascii_digit()) {
            return Err(CueSheetError::new(
                CueSheetErrorKind::TimecodeFormat,
                line,
                format!("时间码帧字段必须为两位数字：`{}`", ff_str),
            ));
        }
        let minutes = mm_str.parse::<u32>().map_err(|_| {
            CueSheetError::new(
                CueSheetErrorKind::ArithmeticOverflow,
                line,
                format!("时间码分钟数值溢出：`{}`", mm_str),
            )
        })?;
        let seconds = ss_str.parse::<u8>().map_err(|_| {
            CueSheetError::new(
                CueSheetErrorKind::TimecodeFormat,
                line,
                format!("时间码秒数值无效：`{}`", ss_str),
            )
        })?;
        let frames = ff_str.parse::<u8>().map_err(|_| {
            CueSheetError::new(
                CueSheetErrorKind::TimecodeFormat,
                line,
                format!("时间码帧数值无效：`{}`", ff_str),
            )
        })?;
        Self::new(minutes, seconds, frames)
            .map_err(|err| CueSheetError::new(err.kind, line, err.message))
    }

    pub fn format_cd(&self) -> String {
        format!("{:02}:{:02}:{:02}", self.minutes, self.seconds, self.frames)
    }

    pub fn to_total_frames(&self) -> Result<u64, CueSheetError> {
        let total_seconds = (self.minutes as u64)
            .checked_mul(SECONDS_PER_MINUTE)
            .and_then(|v| v.checked_add(self.seconds as u64))
            .ok_or_else(|| {
                CueSheetError::new(
                    CueSheetErrorKind::ArithmeticOverflow,
                    None,
                    "时间码换算总秒数时发生算术溢出",
                )
            })?;
        total_seconds
            .checked_mul(CD_FRAMES_PER_SECOND)
            .and_then(|v| v.checked_add(self.frames as u64))
            .ok_or_else(|| {
                CueSheetError::new(
                    CueSheetErrorKind::ArithmeticOverflow,
                    None,
                    "时间码换算总帧数时发生算术溢出",
                )
            })
    }

    pub fn from_total_frames(total_frames: u64) -> Result<Self, CueSheetError> {
        let frames = (total_frames % CD_FRAMES_PER_SECOND) as u8;
        let total_seconds = total_frames / CD_FRAMES_PER_SECOND;
        let seconds = (total_seconds % SECONDS_PER_MINUTE) as u8;
        let minutes_u64 = total_seconds / SECONDS_PER_MINUTE;
        let minutes = u32::try_from(minutes_u64).map_err(|_| {
            CueSheetError::new(
                CueSheetErrorKind::ArithmeticOverflow,
                None,
                "总帧数换算分钟字段时超出 u32 表示范围",
            )
        })?;
        Self::new(minutes, seconds, frames)
    }

    pub fn to_cd_samples(&self) -> Result<u64, CueSheetError> {
        let total_frames = self.to_total_frames()?;
        total_frames
            .checked_mul(SAMPLES_PER_CD_FRAME_44100)
            .ok_or_else(|| {
                CueSheetError::new(
                    CueSheetErrorKind::ArithmeticOverflow,
                    None,
                    "CD 帧换算 44100Hz 采样位置时发生算术溢出",
                )
            })
    }

    pub fn from_cd_samples(samples: u64) -> Result<Self, CueSheetError> {
        let total_frames = samples / SAMPLES_PER_CD_FRAME_44100;
        Self::from_total_frames(total_frames)
    }

    pub fn to_sample_position(&self, sample_rate_hz: u32) -> Result<u64, CueSheetError> {
        if sample_rate_hz == 0 {
            return Err(CueSheetError::new(
                CueSheetErrorKind::UnsupportedSampleRate,
                None,
                "采样率必须大于 0",
            ));
        }
        if sample_rate_hz as u64 == CD_SAMPLE_RATE_HZ {
            return self.to_cd_samples();
        }
        let total_frames = self.to_total_frames()? as u128;
        let scaled = total_frames
            .checked_mul(sample_rate_hz as u128)
            .ok_or_else(|| {
                CueSheetError::new(
                    CueSheetErrorKind::ArithmeticOverflow,
                    None,
                    "时间码换算采样位置时发生算术溢出",
                )
            })?;
        let samples = scaled / (CD_FRAMES_PER_SECOND as u128);
        u64::try_from(samples).map_err(|_| {
            CueSheetError::new(
                CueSheetErrorKind::ArithmeticOverflow,
                None,
                "换算后的采样位置超出 u64 表示范围",
            )
        })
    }

    pub fn from_sample_position(samples: u64, sample_rate_hz: u32) -> Result<Self, CueSheetError> {
        if sample_rate_hz == 0 {
            return Err(CueSheetError::new(
                CueSheetErrorKind::UnsupportedSampleRate,
                None,
                "采样率必须大于 0",
            ));
        }
        if sample_rate_hz as u64 == CD_SAMPLE_RATE_HZ {
            return Self::from_cd_samples(samples);
        }
        let scaled = (samples as u128)
            .checked_mul(CD_FRAMES_PER_SECOND as u128)
            .ok_or_else(|| {
                CueSheetError::new(
                    CueSheetErrorKind::ArithmeticOverflow,
                    None,
                    "采样位置换算 CD 帧时发生算术溢出",
                )
            })?;
        let total_frames_u128 = scaled / (sample_rate_hz as u128);
        let total_frames = u64::try_from(total_frames_u128).map_err(|_| {
            CueSheetError::new(
                CueSheetErrorKind::ArithmeticOverflow,
                None,
                "换算后的总帧数超出 u64 表示范围",
            )
        })?;
        Self::from_total_frames(total_frames)
    }

    pub fn checked_add(&self, other: &Self) -> Result<Self, CueSheetError> {
        let left = self.to_total_frames()?;
        let right = other.to_total_frames()?;
        let sum = left.checked_add(right).ok_or_else(|| {
            CueSheetError::new(
                CueSheetErrorKind::ArithmeticOverflow,
                None,
                "时间码相加时发生算术溢出",
            )
        })?;
        Self::from_total_frames(sum)
    }

    pub fn checked_sub(&self, other: &Self) -> Result<Self, CueSheetError> {
        let left = self.to_total_frames()?;
        let right = other.to_total_frames()?;
        let diff = left.checked_sub(right).ok_or_else(|| {
            CueSheetError::new(
                CueSheetErrorKind::TimecodeRange,
                None,
                "时间码相减结果为负值",
            )
        })?;
        Self::from_total_frames(diff)
    }
}

impl fmt::Display for CueTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_cd())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsrcCode(String);

impl IsrcCode {
    pub fn parse(input: &str) -> Result<Self, CueSheetError> {
        Self::parse_at_line(input, None)
    }

    fn parse_at_line(input: &str, line: Option<usize>) -> Result<Self, CueSheetError> {
        let normalized = input.trim().to_ascii_uppercase();
        let bytes = normalized.as_bytes();
        if bytes.len() != ISRC_LENGTH {
            return Err(CueSheetError::new(
                CueSheetErrorKind::InvalidIsrc,
                line,
                format!("ISRC 长度必须为 12 个字符，实际长度为 {}", bytes.len()),
            ));
        }
        if !bytes[0..2].iter().all(|b| b.is_ascii_uppercase()) {
            return Err(CueSheetError::new(
                CueSheetErrorKind::InvalidIsrc,
                line,
                format!("ISRC 国家码（前 2 位）必须为大写英文字母：`{}`", normalized),
            ));
        }
        if !bytes[2..5]
            .iter()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            return Err(CueSheetError::new(
                CueSheetErrorKind::InvalidIsrc,
                line,
                format!(
                    "ISRC 注册者码（第 3-5 位）必须为大写字母或数字：`{}`",
                    normalized
                ),
            ));
        }
        if !bytes[5..7].iter().all(|b| b.is_ascii_digit()) {
            return Err(CueSheetError::new(
                CueSheetErrorKind::InvalidIsrc,
                line,
                format!("ISRC 年份码（第 6-7 位）必须为数字：`{}`", normalized),
            ));
        }
        if !bytes[7..12].iter().all(|b| b.is_ascii_digit()) {
            return Err(CueSheetError::new(
                CueSheetErrorKind::InvalidIsrc,
                line,
                format!("ISRC 指定码（后 5 位）必须为数字：`{}`", normalized),
            ));
        }
        Ok(Self(normalized))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn country(&self) -> &str {
        &self.0[0..2]
    }

    pub fn registrant(&self) -> &str {
        &self.0[2..5]
    }

    pub fn year(&self) -> &str {
        &self.0[5..7]
    }

    pub fn designation(&self) -> &str {
        &self.0[7..12]
    }
}

impl fmt::Display for IsrcCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogCode(String);

impl CatalogCode {
    pub fn parse(input: &str) -> Result<Self, CueSheetError> {
        Self::parse_at_line(input, None)
    }

    fn parse_at_line(input: &str, line: Option<usize>) -> Result<Self, CueSheetError> {
        let trimmed = input.trim();
        if trimmed.len() != CATALOG_LENGTH || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
            return Err(CueSheetError::new(
                CueSheetErrorKind::InvalidCatalog,
                line,
                format!("CATALOG 必须为 13 位 ASCII 数字，实际为 `{}`", trimmed),
            ));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CatalogCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueFileFormat {
    Wave,
    Mp3,
    Aiff,
    Binary,
    Motorola,
    Other(String),
}

impl CueFileFormat {
    pub fn parse(token: &str) -> Self {
        match token.to_ascii_uppercase().as_str() {
            "WAVE" => Self::Wave,
            "MP3" => Self::Mp3,
            "AIFF" => Self::Aiff,
            "BINARY" => Self::Binary,
            "MOTOROLA" => Self::Motorola,
            other => Self::Other(other.to_string()),
        }
    }

    pub fn as_cue_token(&self) -> &str {
        match self {
            Self::Wave => "WAVE",
            Self::Mp3 => "MP3",
            Self::Aiff => "AIFF",
            Self::Binary => "BINARY",
            Self::Motorola => "MOTOROLA",
            Self::Other(value) => value.as_str(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueTrackMode {
    Audio,
    Cdg,
    Mode1_2048,
    Mode1_2352,
    Mode2_2336,
    Mode2_2352,
    Cdi2336,
    Cdi2352,
    Other(String),
}

impl CueTrackMode {
    pub fn parse(token: &str) -> Self {
        match token.to_ascii_uppercase().as_str() {
            "AUDIO" => Self::Audio,
            "CDG" => Self::Cdg,
            "MODE1/2048" => Self::Mode1_2048,
            "MODE1/2352" => Self::Mode1_2352,
            "MODE2/2336" => Self::Mode2_2336,
            "MODE2/2352" => Self::Mode2_2352,
            "CDI/2336" => Self::Cdi2336,
            "CDI/2352" => Self::Cdi2352,
            other => Self::Other(other.to_string()),
        }
    }

    pub fn as_cue_token(&self) -> &str {
        match self {
            Self::Audio => "AUDIO",
            Self::Cdg => "CDG",
            Self::Mode1_2048 => "MODE1/2048",
            Self::Mode1_2352 => "MODE1/2352",
            Self::Mode2_2336 => "MODE2/2336",
            Self::Mode2_2352 => "MODE2/2352",
            Self::Cdi2336 => "CDI/2336",
            Self::Cdi2352 => "CDI/2352",
            Self::Other(value) => value.as_str(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CueIndex {
    pub number: u8,
    pub position: CueTimecode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueTrack {
    pub number: u8,
    pub mode: CueTrackMode,
    pub title: Option<String>,
    pub performer: Option<String>,
    pub isrc: Option<IsrcCode>,
    pub pregap: Option<CueTimecode>,
    pub indices: Vec<CueIndex>,
}

impl CueTrack {
    pub fn index(&self, number: u8) -> Option<&CueIndex> {
        self.indices.iter().find(|item| item.number == number)
    }

    pub fn index_00(&self) -> Option<CueTimecode> {
        self.index(0).map(|item| item.position)
    }

    pub fn index_01(&self) -> Option<CueTimecode> {
        self.index(1).map(|item| item.position)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueFile {
    pub path: String,
    pub format: CueFileFormat,
    pub tracks: Vec<CueTrack>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CueSheet {
    pub catalog: Option<CatalogCode>,
    pub performer: Option<String>,
    pub title: Option<String>,
    pub files: Vec<CueFile>,
}

impl CueSheet {
    pub fn parse(input: &str) -> Result<Self, CueSheetError> {
        let content = input.strip_prefix('\u{feff}').unwrap_or(input);
        let mut sheet = Self::default();
        let mut has_any_command = false;

        for (zero_idx, raw_line) in content.lines().enumerate() {
            let line_no = zero_idx + 1;
            let trimmed = raw_line.trim();
            if trimmed.is_empty() {
                continue;
            }
            has_any_command = true;
            let (keyword, rest) = split_keyword_and_rest(trimmed);
            let upper = keyword.to_ascii_uppercase();
            match upper.as_str() {
                "CATALOG" => {
                    if sheet.catalog.is_some() {
                        return Err(CueSheetError::new(
                            CueSheetErrorKind::DuplicateCatalog,
                            Some(line_no),
                            "重复定义 CATALOG 指令",
                        ));
                    }
                    let token = parse_single_token(rest, line_no, "CATALOG")?;
                    sheet.catalog = Some(CatalogCode::parse_at_line(&token, Some(line_no))?);
                }
                "TITLE" => {
                    let value = parse_quoted_or_rest(rest, line_no, "TITLE")?;
                    if let Some(current_track) = current_track_mut(&mut sheet) {
                        current_track.title = Some(value);
                    } else {
                        sheet.title = Some(value);
                    }
                }
                "PERFORMER" => {
                    let value = parse_quoted_or_rest(rest, line_no, "PERFORMER")?;
                    if let Some(current_track) = current_track_mut(&mut sheet) {
                        current_track.performer = Some(value);
                    } else {
                        sheet.performer = Some(value);
                    }
                }
                "FILE" => {
                    let tokens = tokenize_line(rest, line_no)?;
                    if tokens.len() != 2 {
                        return Err(CueSheetError::new(
                            CueSheetErrorKind::Syntax,
                            Some(line_no),
                            "FILE 指令必须包含文件路径与格式两个参数",
                        ));
                    }
                    sheet.files.push(CueFile {
                        path: tokens[0].clone(),
                        format: CueFileFormat::parse(&tokens[1]),
                        tracks: Vec::new(),
                    });
                }
                "TRACK" => {
                    let current_file = sheet.files.last_mut().ok_or_else(|| {
                        CueSheetError::new(
                            CueSheetErrorKind::MissingFile,
                            Some(line_no),
                            "TRACK 指令前缺少对应的 FILE 指令",
                        )
                    })?;
                    let tokens = tokenize_line(rest, line_no)?;
                    if tokens.len() != 2 {
                        return Err(CueSheetError::new(
                            CueSheetErrorKind::Syntax,
                            Some(line_no),
                            "TRACK 指令必须包含音轨编号与模式两个参数",
                        ));
                    }
                    let number = parse_track_number(&tokens[0], line_no)?;
                    let mode = CueTrackMode::parse(&tokens[1]);
                    current_file.tracks.push(CueTrack {
                        number,
                        mode,
                        title: None,
                        performer: None,
                        isrc: None,
                        pregap: None,
                        indices: Vec::new(),
                    });
                }
                "ISRC" => {
                    let current_track = current_track_mut(&mut sheet).ok_or_else(|| {
                        CueSheetError::new(
                            CueSheetErrorKind::MissingTrack,
                            Some(line_no),
                            "ISRC 指令前缺少对应的 TRACK 指令",
                        )
                    })?;
                    if current_track.isrc.is_some() {
                        return Err(CueSheetError::new(
                            CueSheetErrorKind::DuplicateIsrc,
                            Some(line_no),
                            format!("音轨 {:02} 重复定义 ISRC", current_track.number),
                        ));
                    }
                    let token = parse_single_token(rest, line_no, "ISRC")?;
                    current_track.isrc = Some(IsrcCode::parse_at_line(&token, Some(line_no))?);
                }
                "PREGAP" => {
                    let current_track = current_track_mut(&mut sheet).ok_or_else(|| {
                        CueSheetError::new(
                            CueSheetErrorKind::MissingTrack,
                            Some(line_no),
                            "PREGAP 指令前缺少对应的 TRACK 指令",
                        )
                    })?;
                    let token = parse_single_token(rest, line_no, "PREGAP")?;
                    let tc = CueTimecode::parse_at_line(&token, Some(line_no))?;
                    current_track.pregap = Some(tc);
                }
                "INDEX" => {
                    let current_track = current_track_mut(&mut sheet).ok_or_else(|| {
                        CueSheetError::new(
                            CueSheetErrorKind::MissingTrack,
                            Some(line_no),
                            "INDEX 指令前缺少对应的 TRACK 指令",
                        )
                    })?;
                    let tokens = tokenize_line(rest, line_no)?;
                    if tokens.len() != 2 {
                        return Err(CueSheetError::new(
                            CueSheetErrorKind::Syntax,
                            Some(line_no),
                            "INDEX 指令必须包含索引编号与时间码两个参数",
                        ));
                    }
                    let index_number = parse_index_number(&tokens[0], line_no)?;
                    let position = CueTimecode::parse_at_line(&tokens[1], Some(line_no))?;
                    current_track.indices.push(CueIndex {
                        number: index_number,
                        position,
                    });
                }
                _ => {
                    return Err(CueSheetError::new(
                        CueSheetErrorKind::Syntax,
                        Some(line_no),
                        format!("不支持或无法识别的 Cue Sheet 指令：`{}`", keyword),
                    ));
                }
            }
        }

        if !has_any_command {
            return Err(CueSheetError::new(
                CueSheetErrorKind::EmptyInput,
                None,
                "Cue Sheet 内容为空",
            ));
        }

        sheet.validate()?;
        Ok(sheet)
    }

    pub fn validate(&self) -> Result<(), CueSheetError> {
        if self.files.is_empty() {
            return Err(CueSheetError::new(
                CueSheetErrorKind::MissingFile,
                None,
                "Cue Sheet 至少需要包含一个 FILE 条目",
            ));
        }

        let mut seen_tracks: Vec<u8> = Vec::new();
        let mut prev_track_number: Option<u8> = None;

        for file in &self.files {
            if file.tracks.is_empty() {
                return Err(CueSheetError::new(
                    CueSheetErrorKind::MissingTrack,
                    None,
                    format!("FILE `{}` 下未定义任何 TRACK", file.path),
                ));
            }
            let mut prev_file_frame: Option<u64> = None;

            for track in &file.tracks {
                if track.number < MIN_TRACK_NUMBER || track.number > MAX_TRACK_NUMBER {
                    return Err(CueSheetError::new(
                        CueSheetErrorKind::InvalidTrackNumber,
                        None,
                        format!("音轨编号超出范围（允许 01..=99，实际 {:02}）", track.number),
                    ));
                }
                if seen_tracks.contains(&track.number) {
                    return Err(CueSheetError::new(
                        CueSheetErrorKind::DuplicateTrack,
                        None,
                        format!("存在重复的音轨编号：{:02}", track.number),
                    ));
                }
                if let Some(prev) = prev_track_number
                    && track.number <= prev
                {
                    return Err(CueSheetError::new(
                        CueSheetErrorKind::TrackNotMonotonic,
                        None,
                        format!(
                            "音轨编号未严格递增：上一轨 {:02}，当前轨 {:02}",
                            prev, track.number
                        ),
                    ));
                }
                seen_tracks.push(track.number);
                prev_track_number = Some(track.number);

                let mut prev_idx_num: Option<u8> = None;
                let mut prev_idx_frame: Option<u64> = None;
                let mut has_index_01 = false;

                for idx in &track.indices {
                    if idx.number > MAX_INDEX_NUMBER {
                        return Err(CueSheetError::new(
                            CueSheetErrorKind::InvalidIndexNumber,
                            None,
                            format!(
                                "音轨 {:02} 索引编号超出范围（允许 00..=99，实际 {:02}）",
                                track.number, idx.number
                            ),
                        ));
                    }
                    if let Some(prev_n) = prev_idx_num
                        && idx.number <= prev_n
                    {
                        return Err(CueSheetError::new(
                            CueSheetErrorKind::IndexNotMonotonic,
                            None,
                            format!(
                                "音轨 {:02} 的 INDEX 编号未严格递增：{:02} 后出现 {:02}",
                                track.number, prev_n, idx.number
                            ),
                        ));
                    }
                    let frame = idx.position.to_total_frames()?;
                    if let Some(prev_f) = prev_idx_frame
                        && frame <= prev_f
                    {
                        return Err(CueSheetError::new(
                            CueSheetErrorKind::IndexNotMonotonic,
                            None,
                            format!(
                                "音轨 {:02} 的 INDEX {:02} 时间码未严格递增",
                                track.number, idx.number
                            ),
                        ));
                    }
                    if let Some(file_prev_f) = prev_file_frame
                        && frame < file_prev_f
                    {
                        return Err(CueSheetError::new(
                            CueSheetErrorKind::TrackOverlap,
                            None,
                            format!(
                                "音轨 {:02} 的 INDEX {:02}（{}）与前序音轨时间区间重叠",
                                track.number, idx.number, idx.position
                            ),
                        ));
                    }
                    if idx.number == 1 {
                        has_index_01 = true;
                    }
                    prev_idx_num = Some(idx.number);
                    prev_idx_frame = Some(frame);
                    prev_file_frame = Some(frame);
                }

                if !has_index_01 {
                    return Err(CueSheetError::new(
                        CueSheetErrorKind::MissingIndex01,
                        None,
                        format!("音轨 {:02} 缺少必需的 INDEX 01", track.number),
                    ));
                }
            }
        }

        Ok(())
    }

    pub fn validate_with_durations(
        &self,
        file_durations: &[Option<CueTimecode>],
    ) -> Result<(), CueSheetError> {
        self.validate()?;
        for (idx, file) in self.files.iter().enumerate() {
            let duration_opt = file_durations.get(idx).copied().flatten();
            if let Some(duration) = duration_opt {
                let limit_frame = duration.to_total_frames()?;
                for track in &file.tracks {
                    for cue_index in &track.indices {
                        let frame = cue_index.position.to_total_frames()?;
                        if frame >= limit_frame {
                            return Err(CueSheetError::new(
                                CueSheetErrorKind::TimecodeRange,
                                None,
                                format!(
                                    "音轨 {:02} 的 INDEX {:02}（{}）超出文件 `{}` 时长（{}）",
                                    track.number,
                                    cue_index.number,
                                    cue_index.position,
                                    file.path,
                                    duration
                                ),
                            ));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn total_tracks(&self) -> usize {
        self.files.iter().map(|file| file.tracks.len()).sum()
    }

    pub fn format_cue(&self) -> String {
        let mut out = String::new();
        if let Some(catalog) = &self.catalog {
            out.push_str(&format!("CATALOG {}\n", catalog.as_str()));
        }
        if let Some(performer) = &self.performer {
            out.push_str(&format!("PERFORMER \"{}\"\n", escape_quoted(performer)));
        }
        if let Some(title) = &self.title {
            out.push_str(&format!("TITLE \"{}\"\n", escape_quoted(title)));
        }
        for file in &self.files {
            out.push_str(&format!(
                "FILE \"{}\" {}\n",
                escape_quoted(&file.path),
                file.format.as_cue_token()
            ));
            for track in &file.tracks {
                out.push_str(&format!(
                    "  TRACK {:02} {}\n",
                    track.number,
                    track.mode.as_cue_token()
                ));
                if let Some(title) = &track.title {
                    out.push_str(&format!("    TITLE \"{}\"\n", escape_quoted(title)));
                }
                if let Some(performer) = &track.performer {
                    out.push_str(&format!("    PERFORMER \"{}\"\n", escape_quoted(performer)));
                }
                if let Some(isrc) = &track.isrc {
                    out.push_str(&format!("    ISRC {}\n", isrc.as_str()));
                }
                if let Some(pregap) = &track.pregap {
                    out.push_str(&format!("    PREGAP {}\n", pregap.format_cd()));
                }
                for index in &track.indices {
                    out.push_str(&format!(
                        "    INDEX {:02} {}\n",
                        index.number,
                        index.position.format_cd()
                    ));
                }
            }
        }
        out
    }
}

fn current_track_mut(sheet: &mut CueSheet) -> Option<&mut CueTrack> {
    sheet.files.last_mut()?.tracks.last_mut()
}

fn split_keyword_and_rest(line: &str) -> (&str, &str) {
    match line.find(|ch: char| ch.is_ascii_whitespace()) {
        Some(pos) => (&line[..pos], line[pos..].trim_start()),
        None => (line, ""),
    }
}

fn parse_single_token(rest: &str, line_no: usize, cmd: &str) -> Result<String, CueSheetError> {
    let tokens = tokenize_line(rest, line_no)?;
    if tokens.len() != 1 {
        return Err(CueSheetError::new(
            CueSheetErrorKind::Syntax,
            Some(line_no),
            format!("{} 指令必须仅包含一个参数", cmd),
        ));
    }
    Ok(tokens[0].clone())
}

fn parse_quoted_or_rest(rest: &str, line_no: usize, cmd: &str) -> Result<String, CueSheetError> {
    let trimmed = rest.trim();
    if trimmed.is_empty() {
        return Err(CueSheetError::new(
            CueSheetErrorKind::Syntax,
            Some(line_no),
            format!("{} 指令缺少文本参数", cmd),
        ));
    }
    if trimmed.starts_with('"') {
        let tokens = tokenize_line(trimmed, line_no)?;
        if tokens.len() != 1 {
            return Err(CueSheetError::new(
                CueSheetErrorKind::Syntax,
                Some(line_no),
                format!("{} 指令引号文本参数格式无效", cmd),
            ));
        }
        return Ok(tokens[0].clone());
    }
    Ok(trimmed.to_string())
}

fn tokenize_line(input: &str, line_no: usize) -> Result<Vec<String>, CueSheetError> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_ascii_whitespace() {
            let _ = chars.next();
            continue;
        }
        if ch == '"' {
            let _ = chars.next();
            let mut value = String::new();
            let mut closed = false;
            while let Some(inner) = chars.next() {
                if inner == '\\' {
                    match chars.next() {
                        Some(escaped) => value.push(escaped),
                        None => {
                            return Err(CueSheetError::new(
                                CueSheetErrorKind::Syntax,
                                Some(line_no),
                                "引号字符串末尾存在未转义的反斜杠",
                            ));
                        }
                    }
                } else if inner == '"' {
                    closed = true;
                    break;
                } else {
                    value.push(inner);
                }
            }
            if !closed {
                return Err(CueSheetError::new(
                    CueSheetErrorKind::Syntax,
                    Some(line_no),
                    "引号字符串未闭合",
                ));
            }
            tokens.push(value);
        } else {
            let mut value = String::new();
            while let Some(&inner) = chars.peek() {
                if inner.is_ascii_whitespace() {
                    break;
                }
                value.push(inner);
                let _ = chars.next();
            }
            tokens.push(value);
        }
    }
    Ok(tokens)
}

fn parse_track_number(token: &str, line_no: usize) -> Result<u8, CueSheetError> {
    if token.is_empty() || token.len() > 2 || !token.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CueSheetError::new(
            CueSheetErrorKind::InvalidTrackNumber,
            Some(line_no),
            format!("音轨编号格式无效：`{}`", token),
        ));
    }
    let number = token.parse::<u8>().map_err(|_| {
        CueSheetError::new(
            CueSheetErrorKind::InvalidTrackNumber,
            Some(line_no),
            format!("音轨编号解析失败：`{}`", token),
        )
    })?;
    if number < MIN_TRACK_NUMBER || number > MAX_TRACK_NUMBER {
        return Err(CueSheetError::new(
            CueSheetErrorKind::InvalidTrackNumber,
            Some(line_no),
            format!("音轨编号超出范围（允许 01..=99，实际 {}）", number),
        ));
    }
    Ok(number)
}

fn parse_index_number(token: &str, line_no: usize) -> Result<u8, CueSheetError> {
    if token.is_empty() || token.len() > 2 || !token.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CueSheetError::new(
            CueSheetErrorKind::InvalidIndexNumber,
            Some(line_no),
            format!("索引编号格式无效：`{}`", token),
        ));
    }
    let number = token.parse::<u8>().map_err(|_| {
        CueSheetError::new(
            CueSheetErrorKind::InvalidIndexNumber,
            Some(line_no),
            format!("索引编号解析失败：`{}`", token),
        )
    })?;
    if number > MAX_INDEX_NUMBER {
        return Err(CueSheetError::new(
            CueSheetErrorKind::InvalidIndexNumber,
            Some(line_no),
            format!("索引编号超出范围（允许 00..=99，实际 {}）", number),
        ));
    }
    Ok(number)
}

fn escape_quoted(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        if ch == '\\' || ch == '"' {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests;
