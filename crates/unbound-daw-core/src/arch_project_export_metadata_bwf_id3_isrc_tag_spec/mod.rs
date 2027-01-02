use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetadataError {
    EmptyField {
        field: String,
    },
    InvalidLength {
        field: String,
        max_bytes: usize,
        actual_bytes: usize,
    },
    InvalidAscii {
        field: String,
        byte_offset: usize,
        ch: char,
    },
    InvalidControlChar {
        field: String,
        byte_offset: usize,
    },
    InvalidDate {
        value: String,
        reason: String,
    },
    InvalidTime {
        value: String,
        reason: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTimeReference {
        reason: String,
    },
    InvalidUmid {
        reason: String,
    },
    InvalidLoudness {
        field: String,
        value: i16,
    },
    InvalidIsrc {
        value: String,
        reason: String,
    },
    InvalidUpc {
        value: String,
        reason: String,
    },
    InvalidNumericField {
        field: String,
        value: String,
    },
    InvalidCustomKey {
        key: String,
        reason: String,
    },
    FieldTruncatedRejected {
        format: TagFormat,
        field: String,
        max_bytes: usize,
        actual_bytes: usize,
    },
    DuplicateMapping {
        format: TagFormat,
        tag_name: String,
    },
    UnsupportedFormatField {
        format: TagFormat,
        field: MetadataField,
    },
    InvalidBextVersion {
        version: u16,
    },
}

impl MetadataError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyField { field } => {
                format!("必填元数据字段「{field}」不能为空")
            }
            Self::InvalidLength {
                field,
                max_bytes,
                actual_bytes,
            } => {
                format!(
                    "字段「{field}」字节长度超限：最大 {max_bytes} 字节，实际 {actual_bytes} 字节"
                )
            }
            Self::InvalidAscii {
                field,
                byte_offset,
                ch,
            } => {
                format!("字段「{field}」在字节偏移 {byte_offset} 处包含非 ASCII 字符「{ch}」")
            }
            Self::InvalidControlChar { field, byte_offset } => {
                format!("字段「{field}」在字节偏移 {byte_offset} 处包含非法控制字符")
            }
            Self::InvalidDate { value, reason } => {
                format!("origination_date「{value}」无效：{reason}")
            }
            Self::InvalidTime { value, reason } => {
                format!("origination_time「{value}」无效：{reason}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!("采样率 {sample_rate_hz} Hz 无效，必须大于 0 且不超过 768000 Hz")
            }
            Self::InvalidTimeReference { reason } => {
                format!("BWF 时间戳参考值无效：{reason}")
            }
            Self::InvalidUmid { reason } => {
                format!("UMID 标识符无效：{reason}")
            }
            Self::InvalidLoudness { field, value } => {
                format!("EBU R128 响度字段「{field}」数值 {value} 超出合法范围")
            }
            Self::InvalidIsrc { value, reason } => {
                format!("ISRC 代码「{value}」校验失败：{reason}")
            }
            Self::InvalidUpc { value, reason } => {
                format!("UPC/EAN 代码「{value}」校验失败：{reason}")
            }
            Self::InvalidNumericField { field, value } => {
                format!("数值字段「{field}」的值「{value}」格式无效")
            }
            Self::InvalidCustomKey { key, reason } => {
                format!("自定义标签键「{key}」无效：{reason}")
            }
            Self::FieldTruncatedRejected {
                format,
                field,
                max_bytes,
                actual_bytes,
            } => {
                format!(
                    "目标格式 {} 字段「{field}」超出上限（{actual_bytes} > {max_bytes} 字节），当前策略拒绝截断",
                    format.label_zh()
                )
            }
            Self::DuplicateMapping { format, tag_name } => {
                format!(
                    "目标格式 {} 中存在重复标签映射「{tag_name}」",
                    format.label_zh()
                )
            }
            Self::UnsupportedFormatField { format, field } => {
                format!(
                    "目标格式 {} 不支持字段「{}」",
                    format.label_zh(),
                    field.label_zh()
                )
            }
            Self::InvalidBextVersion { version } => {
                format!("不支持的 BWF bext 版本号：{version}，仅支持 0、1 或 2")
            }
        }
    }
}

impl fmt::Display for MetadataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for MetadataError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TagFormat {
    BwfBext,
    Id3v24,
    VorbisComment,
    Ixml,
}

impl TagFormat {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BwfBext => "BWF-bext",
            Self::Id3v24 => "ID3v2.4",
            Self::VorbisComment => "VorbisComment",
            Self::Ixml => "iXML",
        }
    }

    pub fn canonical_name(self) -> &'static str {
        match self {
            Self::BwfBext => "bwf_bext",
            Self::Id3v24 => "id3v2_4",
            Self::VorbisComment => "vorbis_comment",
            Self::Ixml => "ixml",
        }
    }

    pub fn all() -> [TagFormat; 4] {
        [Self::BwfBext, Self::Id3v24, Self::VorbisComment, Self::Ixml]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MetadataField {
    Title,
    Artist,
    Album,
    AlbumArtist,
    Composer,
    Genre,
    Date,
    TrackNumber,
    TrackTotal,
    DiscNumber,
    DiscTotal,
    Bpm,
    InitialKey,
    Isrc,
    Upc,
    Copyright,
    Publisher,
    EncodedBy,
    Comment,
    Language,
    Lyrics,
    ProjectName,
    Scene,
    Take,
    Tape,
    Circled,
    Note,
    TimecodeRate,
}

impl MetadataField {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Title => "标题",
            Self::Artist => "艺术家",
            Self::Album => "专辑",
            Self::AlbumArtist => "专辑艺术家",
            Self::Composer => "作曲者",
            Self::Genre => "流派",
            Self::Date => "发行日期",
            Self::TrackNumber => "音轨号",
            Self::TrackTotal => "总音轨数",
            Self::DiscNumber => "碟号",
            Self::DiscTotal => "总碟数",
            Self::Bpm => "速度(BPM)",
            Self::InitialKey => "起始调性",
            Self::Isrc => "ISRC代码",
            Self::Upc => "UPC代码",
            Self::Copyright => "版权信息",
            Self::Publisher => "发行厂牌",
            Self::EncodedBy => "编码器",
            Self::Comment => "备注",
            Self::Language => "语言",
            Self::Lyrics => "歌词",
            Self::ProjectName => "工程名称",
            Self::Scene => "场次",
            Self::Take => "镜次/遍次",
            Self::Tape => "磁带/卷号",
            Self::Circled => "精选标记",
            Self::Note => "制作笔记",
            Self::TimecodeRate => "时间码帧率",
        }
    }

    pub fn canonical_key(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Artist => "artist",
            Self::Album => "album",
            Self::AlbumArtist => "album_artist",
            Self::Composer => "composer",
            Self::Genre => "genre",
            Self::Date => "date",
            Self::TrackNumber => "track_number",
            Self::TrackTotal => "track_total",
            Self::DiscNumber => "disc_number",
            Self::DiscTotal => "disc_total",
            Self::Bpm => "bpm",
            Self::InitialKey => "initial_key",
            Self::Isrc => "isrc",
            Self::Upc => "upc",
            Self::Copyright => "copyright",
            Self::Publisher => "publisher",
            Self::EncodedBy => "encoded_by",
            Self::Comment => "comment",
            Self::Language => "language",
            Self::Lyrics => "lyrics",
            Self::ProjectName => "project_name",
            Self::Scene => "scene",
            Self::Take => "take",
            Self::Tape => "tape",
            Self::Circled => "circled",
            Self::Note => "note",
            Self::TimecodeRate => "timecode_rate",
        }
    }

    pub fn id3v24_frame(self) -> Option<&'static str> {
        match self {
            Self::Title => Some("TIT2"),
            Self::Artist => Some("TPE1"),
            Self::Album => Some("TALB"),
            Self::AlbumArtist => Some("TPE2"),
            Self::Composer => Some("TCOM"),
            Self::Genre => Some("TCON"),
            Self::Date => Some("TDRC"),
            Self::TrackNumber | Self::TrackTotal => Some("TRCK"),
            Self::DiscNumber | Self::DiscTotal => Some("TPOS"),
            Self::Bpm => Some("TBPM"),
            Self::InitialKey => Some("TKEY"),
            Self::Isrc => Some("TSRC"),
            Self::Upc => Some("TXXX:UPC"),
            Self::Copyright => Some("TCOP"),
            Self::Publisher => Some("TPUB"),
            Self::EncodedBy => Some("TENC"),
            Self::Comment => Some("COMM"),
            Self::Language => Some("TLAN"),
            Self::Lyrics => Some("USLT"),
            Self::ProjectName => Some("TXXX:PROJECT"),
            Self::Scene => Some("TXXX:SCENE"),
            Self::Take => Some("TXXX:TAKE"),
            Self::Tape => Some("TXXX:TAPE"),
            Self::Circled => Some("TXXX:CIRCLED"),
            Self::Note => Some("TXXX:NOTE"),
            Self::TimecodeRate => Some("TXXX:TIMECODE_RATE"),
        }
    }

    pub fn vorbis_key(self) -> Option<&'static str> {
        match self {
            Self::Title => Some("TITLE"),
            Self::Artist => Some("ARTIST"),
            Self::Album => Some("ALBUM"),
            Self::AlbumArtist => Some("ALBUMARTIST"),
            Self::Composer => Some("COMPOSER"),
            Self::Genre => Some("GENRE"),
            Self::Date => Some("DATE"),
            Self::TrackNumber => Some("TRACKNUMBER"),
            Self::TrackTotal => Some("TRACKTOTAL"),
            Self::DiscNumber => Some("DISCNUMBER"),
            Self::DiscTotal => Some("DISCTOTAL"),
            Self::Bpm => Some("BPM"),
            Self::InitialKey => Some("INITIALKEY"),
            Self::Isrc => Some("ISRC"),
            Self::Upc => Some("UPC"),
            Self::Copyright => Some("COPYRIGHT"),
            Self::Publisher => Some("LABEL"),
            Self::EncodedBy => Some("ENCODEDBY"),
            Self::Comment => Some("COMMENT"),
            Self::Language => Some("LANGUAGE"),
            Self::Lyrics => Some("LYRICS"),
            Self::ProjectName => Some("PROJECT"),
            Self::Scene => Some("SCENE"),
            Self::Take => Some("TAKE"),
            Self::Tape => Some("TAPE"),
            Self::Circled => Some("CIRCLED"),
            Self::Note => Some("NOTE"),
            Self::TimecodeRate => Some("TIMECODE_RATE"),
        }
    }

    pub fn ixml_path(self) -> Option<&'static str> {
        match self {
            Self::ProjectName => Some("BWFXML/PROJECT"),
            Self::Scene => Some("BWFXML/SCENE"),
            Self::Take => Some("BWFXML/TAKE"),
            Self::Tape => Some("BWFXML/TAPE"),
            Self::Circled => Some("BWFXML/CIRCLED"),
            Self::Note => Some("BWFXML/NOTE"),
            Self::TimecodeRate => Some("BWFXML/SPEED/TIMECODE_RATE"),
            Self::Title => Some("BWFXML/TRACK_LIST/TRACK/NAME"),
            Self::Isrc => Some("BWFXML/USER/ISRC"),
            Self::Upc => Some("BWFXML/USER/UPC"),
            Self::Artist => Some("BWFXML/USER/ARTIST"),
            Self::Album => Some("BWFXML/USER/ALBUM"),
            Self::Copyright => Some("BWFXML/USER/COPYRIGHT"),
            Self::Comment => Some("BWFXML/USER/COMMENT"),
            _ => None,
        }
    }

    pub fn max_id3_bytes(self) -> usize {
        match self {
            Self::Lyrics => 65536,
            Self::Comment | Self::Note => 4096,
            Self::Isrc => 15,
            Self::Upc => 13,
            Self::Date => 32,
            Self::Language => 3,
            _ => 1024,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TruncationPolicy {
    Reject,
    TruncateAsciiBytes,
    TruncateUtf8Chars,
    TruncateWithEllipsis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsciiSanitizePolicy {
    Reject,
    ReplaceWithQuestionMark,
    DropNonAscii,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TruncationEvent {
    pub format: TagFormat,
    pub field: String,
    pub original_bytes: usize,
    pub final_bytes: usize,
    pub original_chars: usize,
    pub final_chars: usize,
    pub policy: TruncationPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingWarning {
    pub format: TagFormat,
    pub field: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsrcCode {
    country: [u8; 2],
    registrant: [u8; 3],
    year: [u8; 2],
    designation: [u8; 5],
}

impl IsrcCode {
    pub fn parse(raw: &str) -> Result<Self, MetadataError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MetadataError::InvalidIsrc {
                value: raw.to_string(),
                reason: "代码为空".to_string(),
            });
        }
        let mut compact = Vec::with_capacity(12);
        for ch in trimmed.chars() {
            if ch == '-' {
                continue;
            }
            if !ch.is_ascii() {
                return Err(MetadataError::InvalidIsrc {
                    value: raw.to_string(),
                    reason: format!("包含非 ASCII 字符「{ch}」"),
                });
            }
            compact.push(ch.to_ascii_uppercase() as u8);
        }
        if compact.len() != 12 {
            return Err(MetadataError::InvalidIsrc {
                value: raw.to_string(),
                reason: format!("去除连字符后长度必须为 12 位，实际为 {} 位", compact.len()),
            });
        }
        if !compact[0].is_ascii_alphabetic() || !compact[1].is_ascii_alphabetic() {
            return Err(MetadataError::InvalidIsrc {
                value: raw.to_string(),
                reason: "国家代码前 2 位必须为英文字母".to_string(),
            });
        }
        for &b in &compact[2..5] {
            if !b.is_ascii_alphanumeric() {
                return Err(MetadataError::InvalidIsrc {
                    value: raw.to_string(),
                    reason: "注册者代码第 3-5 位必须为字母或数字".to_string(),
                });
            }
        }
        for &b in &compact[5..7] {
            if !b.is_ascii_digit() {
                return Err(MetadataError::InvalidIsrc {
                    value: raw.to_string(),
                    reason: "年份代码第 6-7 位必须为数字".to_string(),
                });
            }
        }
        for &b in &compact[7..12] {
            if !b.is_ascii_digit() {
                return Err(MetadataError::InvalidIsrc {
                    value: raw.to_string(),
                    reason: "编号第 8-12 位必须为数字".to_string(),
                });
            }
        }
        Ok(Self {
            country: [compact[0], compact[1]],
            registrant: [compact[2], compact[3], compact[4]],
            year: [compact[5], compact[6]],
            designation: [compact[7], compact[8], compact[9], compact[10], compact[11]],
        })
    }

    pub fn format_compact(&self) -> String {
        let mut s = String::with_capacity(12);
        push_ascii_bytes(&mut s, &self.country);
        push_ascii_bytes(&mut s, &self.registrant);
        push_ascii_bytes(&mut s, &self.year);
        push_ascii_bytes(&mut s, &self.designation);
        s
    }

    pub fn format_hyphenated(&self) -> String {
        let mut s = String::with_capacity(15);
        push_ascii_bytes(&mut s, &self.country);
        s.push('-');
        push_ascii_bytes(&mut s, &self.registrant);
        s.push('-');
        push_ascii_bytes(&mut s, &self.year);
        s.push('-');
        push_ascii_bytes(&mut s, &self.designation);
        s
    }

    pub fn country_code(&self) -> String {
        ascii_bytes_to_string(&self.country)
    }

    pub fn registrant_code(&self) -> String {
        ascii_bytes_to_string(&self.registrant)
    }

    pub fn year_code(&self) -> String {
        ascii_bytes_to_string(&self.year)
    }

    pub fn designation_code(&self) -> String {
        ascii_bytes_to_string(&self.designation)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpcKind {
    UpcA,
    Ean13,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpcCode {
    kind: UpcKind,
    digits: Vec<u8>,
}

impl UpcCode {
    pub fn parse(raw: &str) -> Result<Self, MetadataError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MetadataError::InvalidUpc {
                value: raw.to_string(),
                reason: "代码为空".to_string(),
            });
        }
        let mut digits = Vec::with_capacity(13);
        for ch in trimmed.chars() {
            if ch == '-' || ch == ' ' {
                continue;
            }
            if !ch.is_ascii_digit() {
                return Err(MetadataError::InvalidUpc {
                    value: raw.to_string(),
                    reason: format!("包含非数字字符「{ch}」"),
                });
            }
            digits.push(ch as u8 - b'0');
        }
        let kind = match digits.len() {
            12 => UpcKind::UpcA,
            13 => UpcKind::Ean13,
            n => {
                return Err(MetadataError::InvalidUpc {
                    value: raw.to_string(),
                    reason: format!("长度必须为 12 位（UPC-A）或 13 位（EAN-13），实际为 {n} 位"),
                });
            }
        };
        let expected = compute_gs1_check_digit(&digits[..digits.len() - 1]);
        let actual = digits[digits.len() - 1];
        if expected != actual {
            return Err(MetadataError::InvalidUpc {
                value: raw.to_string(),
                reason: format!("校验位错误：期望 {expected}，实际为 {actual}"),
            });
        }
        Ok(Self { kind, digits })
    }

    pub fn kind(&self) -> UpcKind {
        self.kind
    }

    pub fn format_digits(&self) -> String {
        let mut s = String::with_capacity(self.digits.len());
        for &d in &self.digits {
            s.push((b'0' + d) as char);
        }
        s
    }

    pub fn to_ean13(&self) -> String {
        match self.kind {
            UpcKind::Ean13 => self.format_digits(),
            UpcKind::UpcA => {
                let mut s = String::with_capacity(13);
                s.push('0');
                for &d in &self.digits {
                    s.push((b'0' + d) as char);
                }
                s
            }
        }
    }

    pub fn check_digit(&self) -> u8 {
        self.digits[self.digits.len() - 1]
    }
}

pub fn compute_gs1_check_digit(payload: &[u8]) -> u8 {
    let mut sum: u32 = 0;
    for (idx, &digit) in payload.iter().rev().enumerate() {
        let weight = if idx % 2 == 0 { 3 } else { 1 };
        sum += u32::from(digit) * weight;
    }
    ((10 - (sum % 10)) % 10) as u8
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OriginationDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl OriginationDate {
    pub fn parse(raw: &str) -> Result<Self, MetadataError> {
        let bytes = raw.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(MetadataError::InvalidDate {
                value: raw.to_string(),
                reason: "格式必须为 YYYY-MM-DD".to_string(),
            });
        }
        let year = parse_ascii_u16(&bytes[0..4]).ok_or_else(|| MetadataError::InvalidDate {
            value: raw.to_string(),
            reason: "年份必须为 4 位数字".to_string(),
        })?;
        let month = parse_ascii_u8(&bytes[5..7]).ok_or_else(|| MetadataError::InvalidDate {
            value: raw.to_string(),
            reason: "月份必须为 2 位数字".to_string(),
        })?;
        let day = parse_ascii_u8(&bytes[8..10]).ok_or_else(|| MetadataError::InvalidDate {
            value: raw.to_string(),
            reason: "日期必须为 2 位数字".to_string(),
        })?;
        if !(1..=12).contains(&month) {
            return Err(MetadataError::InvalidDate {
                value: raw.to_string(),
                reason: format!("月份 {month} 超出 1..=12 范围"),
            });
        }
        let max_day = days_in_month(year, month);
        if day < 1 || day > max_day {
            return Err(MetadataError::InvalidDate {
                value: raw.to_string(),
                reason: format!("日期 {day} 超出当月最大天数 {max_day}"),
            });
        }
        Ok(Self { year, month, day })
    }

    pub fn format_bext(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OriginationTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl OriginationTime {
    pub fn parse(raw: &str) -> Result<Self, MetadataError> {
        let bytes = raw.as_bytes();
        if bytes.len() != 8 || bytes[2] != b':' || bytes[5] != b':' {
            return Err(MetadataError::InvalidTime {
                value: raw.to_string(),
                reason: "格式必须为 HH:MM:SS".to_string(),
            });
        }
        let hour = parse_ascii_u8(&bytes[0..2]).ok_or_else(|| MetadataError::InvalidTime {
            value: raw.to_string(),
            reason: "小时必须为 2 位数字".to_string(),
        })?;
        let minute = parse_ascii_u8(&bytes[3..5]).ok_or_else(|| MetadataError::InvalidTime {
            value: raw.to_string(),
            reason: "分钟必须为 2 位数字".to_string(),
        })?;
        let second = parse_ascii_u8(&bytes[6..8]).ok_or_else(|| MetadataError::InvalidTime {
            value: raw.to_string(),
            reason: "秒必须为 2 位数字".to_string(),
        })?;
        if hour > 23 {
            return Err(MetadataError::InvalidTime {
                value: raw.to_string(),
                reason: format!("小时 {hour} 超出 0..=23 范围"),
            });
        }
        if minute > 59 {
            return Err(MetadataError::InvalidTime {
                value: raw.to_string(),
                reason: format!("分钟 {minute} 超出 0..=59 范围"),
            });
        }
        if second > 59 {
            return Err(MetadataError::InvalidTime {
                value: raw.to_string(),
                reason: format!("秒 {second} 超出 0..=59 范围"),
            });
        }
        Ok(Self {
            hour,
            minute,
            second,
        })
    }

    pub fn format_bext(&self) -> String {
        format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }

    pub fn seconds_since_midnight(&self) -> u64 {
        u64::from(self.hour) * 3600 + u64::from(self.minute) * 60 + u64::from(self.second)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeReference {
    pub sample_count: u64,
    pub sample_rate_hz: u32,
}

impl TimeReference {
    pub fn new(sample_count: u64, sample_rate_hz: u32) -> Result<Self, MetadataError> {
        validate_sample_rate(sample_rate_hz)?;
        Ok(Self {
            sample_count,
            sample_rate_hz,
        })
    }

    pub fn from_parts(low: u32, high: u32, sample_rate_hz: u32) -> Result<Self, MetadataError> {
        validate_sample_rate(sample_rate_hz)?;
        let sample_count = (u64::from(high) << 32) | u64::from(low);
        Ok(Self {
            sample_count,
            sample_rate_hz,
        })
    }

    pub fn from_origination_time(
        time: OriginationTime,
        sample_rate_hz: u32,
    ) -> Result<Self, MetadataError> {
        validate_sample_rate(sample_rate_hz)?;
        let sample_count = time
            .seconds_since_midnight()
            .checked_mul(u64::from(sample_rate_hz))
            .ok_or_else(|| MetadataError::InvalidTimeReference {
                reason: "时间戳采样计数溢出".to_string(),
            })?;
        Ok(Self {
            sample_count,
            sample_rate_hz,
        })
    }

    pub fn low(&self) -> u32 {
        (self.sample_count & 0xFFFF_FFFF) as u32
    }

    pub fn high(&self) -> u32 {
        (self.sample_count >> 32) as u32
    }

    pub fn to_seconds_f64(&self) -> f64 {
        self.sample_count as f64 / f64::from(self.sample_rate_hz)
    }

    pub fn to_smpte_non_drop(&self, fps: u32) -> Result<String, MetadataError> {
        if fps == 0 || fps > 120 {
            return Err(MetadataError::InvalidTimeReference {
                reason: format!("SMPTE 帧率 {fps} 无效，必须在 1..=120 范围内"),
            });
        }
        let total_frames = ((u128::from(self.sample_count) * u128::from(fps))
            / u128::from(self.sample_rate_hz)) as u64;
        let frames_per_sec = u64::from(fps);
        let frames = total_frames % frames_per_sec;
        let total_seconds = total_frames / frames_per_sec;
        let seconds = total_seconds % 60;
        let total_minutes = total_seconds / 60;
        let minutes = total_minutes % 60;
        let hours = total_minutes / 60;
        Ok(format!("{hours:02}:{minutes:02}:{seconds:02}:{frames:02}"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BextLoudnessSpec {
    pub loudness_value: i16,
    pub loudness_range: i16,
    pub max_true_peak_level: i16,
    pub max_momentary_loudness: i16,
    pub max_short_term_loudness: i16,
}

impl BextLoudnessSpec {
    pub fn validate(&self) -> Result<(), MetadataError> {
        validate_loudness_field("loudness_value", self.loudness_value, -9999, 9999)?;
        validate_loudness_field("loudness_range", self.loudness_range, 0, 9999)?;
        validate_loudness_field("max_true_peak_level", self.max_true_peak_level, -9999, 9999)?;
        validate_loudness_field(
            "max_momentary_loudness",
            self.max_momentary_loudness,
            -9999,
            9999,
        )?;
        validate_loudness_field(
            "max_short_term_loudness",
            self.max_short_term_loudness,
            -9999,
            9999,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwfBextSpec {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: OriginationDate,
    pub origination_time: OriginationTime,
    pub time_reference: TimeReference,
    pub version: u16,
    pub umid: [u8; 64],
    pub loudness: Option<BextLoudnessSpec>,
    pub coding_history: String,
}

impl BwfBextSpec {
    pub fn parse_umid_hex(hex: &str) -> Result<[u8; 64], MetadataError> {
        let trimmed = hex.trim();
        let clean: String = trimmed
            .chars()
            .filter(|c| !matches!(c, '-' | ' ' | ':'))
            .collect();
        if clean.len() != 64 && clean.len() != 128 {
            return Err(MetadataError::InvalidUmid {
                reason: format!(
                    "UMID 十六进制长度必须为 64 或 128 字符，实际为 {}",
                    clean.len()
                ),
            });
        }
        let mut out = [0u8; 64];
        let bytes = clean.as_bytes();
        for i in 0..(clean.len() / 2) {
            let hi = hex_nibble(bytes[i * 2]).ok_or_else(|| MetadataError::InvalidUmid {
                reason: "包含非法十六进制字符".to_string(),
            })?;
            let lo = hex_nibble(bytes[i * 2 + 1]).ok_or_else(|| MetadataError::InvalidUmid {
                reason: "包含非法十六进制字符".to_string(),
            })?;
            out[i] = (hi << 4) | lo;
        }
        Ok(out)
    }

    pub fn validate(&self) -> Result<(), MetadataError> {
        if self.version > 2 {
            return Err(MetadataError::InvalidBextVersion {
                version: self.version,
            });
        }
        validate_ascii_field("description", &self.description, 256)?;
        validate_ascii_field("originator", &self.originator, 32)?;
        validate_ascii_field("originator_reference", &self.originator_reference, 32)?;
        validate_sample_rate(self.time_reference.sample_rate_hz)?;
        if self.version == 2
            && let Some(loudness) = self.loudness
        {
            loudness.validate()?;
        }
        for (idx, ch) in self.coding_history.chars().enumerate() {
            if !ch.is_ascii() {
                return Err(MetadataError::InvalidAscii {
                    field: "coding_history".to_string(),
                    byte_offset: idx,
                    ch,
                });
            }
        }
        Ok(())
    }

    pub fn serialize_chunk_bytes(&self) -> Result<Vec<u8>, MetadataError> {
        self.validate()?;
        let normalized_history = normalize_crlf(&self.coding_history);
        let mut buf = Vec::with_capacity(602 + normalized_history.len());
        write_padded_ascii(&mut buf, &self.description, 256);
        write_padded_ascii(&mut buf, &self.originator, 32);
        write_padded_ascii(&mut buf, &self.originator_reference, 32);
        write_padded_ascii(&mut buf, &self.origination_date.format_bext(), 10);
        write_padded_ascii(&mut buf, &self.origination_time.format_bext(), 8);
        buf.extend_from_slice(&self.time_reference.low().to_le_bytes());
        buf.extend_from_slice(&self.time_reference.high().to_le_bytes());
        buf.extend_from_slice(&self.version.to_le_bytes());
        buf.extend_from_slice(&self.umid);
        if self.version == 2 {
            if let Some(loudness) = self.loudness {
                buf.extend_from_slice(&loudness.loudness_value.to_le_bytes());
                buf.extend_from_slice(&loudness.loudness_range.to_le_bytes());
                buf.extend_from_slice(&loudness.max_true_peak_level.to_le_bytes());
                buf.extend_from_slice(&loudness.max_momentary_loudness.to_le_bytes());
                buf.extend_from_slice(&loudness.max_short_term_loudness.to_le_bytes());
            } else {
                buf.resize(buf.len() + 10, 0);
            }
        } else {
            buf.resize(buf.len() + 10, 0);
        }
        buf.resize(buf.len() + 180, 0);
        buf.extend_from_slice(normalized_history.as_bytes());
        Ok(buf)
    }

    pub fn format_umid_hex(&self) -> String {
        let mut s = String::with_capacity(128);
        for &b in &self.umid {
            s.push(lower_hex_char(b >> 4));
            s.push(lower_hex_char(b & 0x0F));
        }
        s
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportMetadataPolicy {
    pub truncation_policy: TruncationPolicy,
    pub ascii_sanitize_policy: AsciiSanitizePolicy,
    pub hyphenate_isrc: bool,
    pub promote_upc_to_ean13: bool,
    pub include_custom_tags: bool,
}

impl Default for ExportMetadataPolicy {
    fn default() -> Self {
        Self {
            truncation_policy: TruncationPolicy::TruncateUtf8Chars,
            ascii_sanitize_policy: AsciiSanitizePolicy::ReplaceWithQuestionMark,
            hyphenate_isrc: false,
            promote_upc_to_ean13: false,
            include_custom_tags: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectExportMetadata {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub composer: Option<String>,
    pub genre: Option<String>,
    pub date: Option<String>,
    pub track_number: Option<u32>,
    pub track_total: Option<u32>,
    pub disc_number: Option<u32>,
    pub disc_total: Option<u32>,
    pub bpm: Option<u32>,
    pub initial_key: Option<String>,
    pub isrc: Option<IsrcCode>,
    pub upc: Option<UpcCode>,
    pub copyright: Option<String>,
    pub publisher: Option<String>,
    pub encoded_by: Option<String>,
    pub comment: Option<String>,
    pub language: Option<String>,
    pub lyrics: Option<String>,
    pub project_name: Option<String>,
    pub scene: Option<String>,
    pub take: Option<String>,
    pub tape: Option<String>,
    pub circled: Option<bool>,
    pub note: Option<String>,
    pub timecode_rate: Option<String>,
    pub bext: Option<BwfBextSpec>,
    pub custom_tags: BTreeMap<String, String>,
}

impl ProjectExportMetadata {
    pub fn minimal(title: &str) -> Result<Self, MetadataError> {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err(MetadataError::EmptyField {
                field: "title".to_string(),
            });
        }
        Ok(Self {
            title: trimmed.to_string(),
            artist: None,
            album: None,
            album_artist: None,
            composer: None,
            genre: None,
            date: None,
            track_number: None,
            track_total: None,
            disc_number: None,
            disc_total: None,
            bpm: None,
            initial_key: None,
            isrc: None,
            upc: None,
            copyright: None,
            publisher: None,
            encoded_by: None,
            comment: None,
            language: None,
            lyrics: None,
            project_name: None,
            scene: None,
            take: None,
            tape: None,
            circled: None,
            note: None,
            timecode_rate: None,
            bext: None,
            custom_tags: BTreeMap::new(),
        })
    }

    pub fn validate(&self) -> Result<(), MetadataError> {
        if self.title.trim().is_empty() {
            return Err(MetadataError::EmptyField {
                field: "title".to_string(),
            });
        }
        if let (Some(num), Some(total)) = (self.track_number, self.track_total)
            && (num == 0 || num > total)
        {
            return Err(MetadataError::InvalidNumericField {
                field: "track_number".to_string(),
                value: format!("{num}/{total}"),
            });
        }
        if let (Some(num), Some(total)) = (self.disc_number, self.disc_total)
            && (num == 0 || num > total)
        {
            return Err(MetadataError::InvalidNumericField {
                field: "disc_number".to_string(),
                value: format!("{num}/{total}"),
            });
        }
        if let Some(bpm) = self.bpm
            && (bpm == 0 || bpm > 999)
        {
            return Err(MetadataError::InvalidNumericField {
                field: "bpm".to_string(),
                value: bpm.to_string(),
            });
        }
        if let Some(ref lang) = self.language
            && (lang.len() != 3 || !lang.bytes().all(|b| b.is_ascii_lowercase()))
        {
            return Err(MetadataError::InvalidNumericField {
                field: "language".to_string(),
                value: lang.clone(),
            });
        }
        for key in self.custom_tags.keys() {
            validate_custom_tag_key(key)?;
        }
        if let Some(ref bext) = self.bext {
            bext.validate()?;
        }
        Ok(())
    }

    pub fn canonical_field_entries(
        &self,
        policy: &ExportMetadataPolicy,
    ) -> BTreeMap<MetadataField, String> {
        let mut map = BTreeMap::new();
        map.insert(MetadataField::Title, self.title.clone());
        insert_opt(&mut map, MetadataField::Artist, &self.artist);
        insert_opt(&mut map, MetadataField::Album, &self.album);
        insert_opt(&mut map, MetadataField::AlbumArtist, &self.album_artist);
        insert_opt(&mut map, MetadataField::Composer, &self.composer);
        insert_opt(&mut map, MetadataField::Genre, &self.genre);
        insert_opt(&mut map, MetadataField::Date, &self.date);
        if let Some(n) = self.track_number {
            map.insert(MetadataField::TrackNumber, n.to_string());
        }
        if let Some(t) = self.track_total {
            map.insert(MetadataField::TrackTotal, t.to_string());
        }
        if let Some(n) = self.disc_number {
            map.insert(MetadataField::DiscNumber, n.to_string());
        }
        if let Some(t) = self.disc_total {
            map.insert(MetadataField::DiscTotal, t.to_string());
        }
        if let Some(bpm) = self.bpm {
            map.insert(MetadataField::Bpm, bpm.to_string());
        }
        insert_opt(&mut map, MetadataField::InitialKey, &self.initial_key);
        if let Some(ref isrc) = self.isrc {
            let formatted = if policy.hyphenate_isrc {
                isrc.format_hyphenated()
            } else {
                isrc.format_compact()
            };
            map.insert(MetadataField::Isrc, formatted);
        }
        if let Some(ref upc) = self.upc {
            let formatted = if policy.promote_upc_to_ean13 {
                upc.to_ean13()
            } else {
                upc.format_digits()
            };
            map.insert(MetadataField::Upc, formatted);
        }
        insert_opt(&mut map, MetadataField::Copyright, &self.copyright);
        insert_opt(&mut map, MetadataField::Publisher, &self.publisher);
        insert_opt(&mut map, MetadataField::EncodedBy, &self.encoded_by);
        insert_opt(&mut map, MetadataField::Comment, &self.comment);
        insert_opt(&mut map, MetadataField::Language, &self.language);
        insert_opt(&mut map, MetadataField::Lyrics, &self.lyrics);
        insert_opt(&mut map, MetadataField::ProjectName, &self.project_name);
        insert_opt(&mut map, MetadataField::Scene, &self.scene);
        insert_opt(&mut map, MetadataField::Take, &self.take);
        insert_opt(&mut map, MetadataField::Tape, &self.tape);
        if let Some(circled) = self.circled {
            map.insert(
                MetadataField::Circled,
                if circled { "TRUE" } else { "FALSE" }.to_string(),
            );
        }
        insert_opt(&mut map, MetadataField::Note, &self.note);
        insert_opt(&mut map, MetadataField::TimecodeRate, &self.timecode_rate);
        map
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatMappedTags {
    pub format: TagFormat,
    pub tags: BTreeMap<String, String>,
    pub truncations: Vec<TruncationEvent>,
    pub warnings: Vec<MappingWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataSpecReport {
    pub formats: BTreeMap<TagFormat, FormatMappedTags>,
    pub bext_chunk_bytes: Option<Vec<u8>>,
    pub covered_fields: BTreeSet<MetadataField>,
    pub total_truncations: usize,
    pub total_warnings: usize,
    pub digest: String,
}

pub fn apply_truncation(
    format: TagFormat,
    field: &str,
    value: &str,
    max_bytes: usize,
    policy: TruncationPolicy,
) -> Result<(String, Option<TruncationEvent>), MetadataError> {
    if value.len() <= max_bytes {
        return Ok((value.to_string(), None));
    }
    let original_bytes = value.len();
    let original_chars = value.chars().count();
    let truncated = match policy {
        TruncationPolicy::Reject => {
            return Err(MetadataError::FieldTruncatedRejected {
                format,
                field: field.to_string(),
                max_bytes,
                actual_bytes: original_bytes,
            });
        }
        TruncationPolicy::TruncateAsciiBytes => {
            let mut end = max_bytes.min(value.len());
            while end > 0 && !value.is_char_boundary(end) {
                end -= 1;
            }
            value[..end].to_string()
        }
        TruncationPolicy::TruncateUtf8Chars => {
            let mut out = String::new();
            for ch in value.chars() {
                if out.len() + ch.len_utf8() > max_bytes {
                    break;
                }
                out.push(ch);
            }
            out
        }
        TruncationPolicy::TruncateWithEllipsis => {
            let ellipsis = "...";
            if max_bytes <= ellipsis.len() {
                let mut out = String::new();
                for ch in value.chars() {
                    if out.len() + ch.len_utf8() > max_bytes {
                        break;
                    }
                    out.push(ch);
                }
                out
            } else {
                let budget = max_bytes - ellipsis.len();
                let mut out = String::new();
                for ch in value.chars() {
                    if out.len() + ch.len_utf8() > budget {
                        break;
                    }
                    out.push(ch);
                }
                out.push_str(ellipsis);
                out
            }
        }
    };
    let event = TruncationEvent {
        format,
        field: field.to_string(),
        original_bytes,
        final_bytes: truncated.len(),
        original_chars,
        final_chars: truncated.chars().count(),
        policy,
    };
    Ok((truncated, Some(event)))
}

pub fn sanitize_ascii_value(
    field: &str,
    value: &str,
    policy: AsciiSanitizePolicy,
) -> Result<String, MetadataError> {
    let mut out = String::with_capacity(value.len());
    for (idx, ch) in value.chars().enumerate() {
        if ch.is_ascii() && (ch == '\r' || ch == '\n' || !ch.is_ascii_control()) {
            out.push(ch);
        } else {
            match policy {
                AsciiSanitizePolicy::Reject => {
                    if ch.is_ascii_control() {
                        return Err(MetadataError::InvalidControlChar {
                            field: field.to_string(),
                            byte_offset: idx,
                        });
                    }
                    return Err(MetadataError::InvalidAscii {
                        field: field.to_string(),
                        byte_offset: idx,
                        ch,
                    });
                }
                AsciiSanitizePolicy::ReplaceWithQuestionMark => out.push('?'),
                AsciiSanitizePolicy::DropNonAscii => {}
            }
        }
    }
    Ok(out)
}

pub fn build_export_metadata_report(
    meta: &ProjectExportMetadata,
    policy: &ExportMetadataPolicy,
) -> Result<MetadataSpecReport, MetadataError> {
    meta.validate()?;
    let entries = meta.canonical_field_entries(policy);
    let mut covered_fields = BTreeSet::new();
    for field in entries.keys() {
        covered_fields.insert(*field);
    }

    let mut formats = BTreeMap::new();
    let id3 = map_to_id3v24(meta, &entries, policy)?;
    let vorbis = map_to_vorbis(meta, &entries, policy)?;
    let ixml = map_to_ixml(meta, &entries, policy)?;
    let bwf = map_to_bwf_bext(meta, &entries, policy)?;

    let bext_chunk_bytes = if let Some(ref bext) = meta.bext {
        Some(bext.serialize_chunk_bytes()?)
    } else {
        None
    };

    let total_truncations = id3.truncations.len()
        + vorbis.truncations.len()
        + ixml.truncations.len()
        + bwf.truncations.len();
    let total_warnings =
        id3.warnings.len() + vorbis.warnings.len() + ixml.warnings.len() + bwf.warnings.len();

    formats.insert(TagFormat::BwfBext, bwf);
    formats.insert(TagFormat::Id3v24, id3);
    formats.insert(TagFormat::VorbisComment, vorbis);
    formats.insert(TagFormat::Ixml, ixml);

    let digest = compute_report_digest(&formats, bext_chunk_bytes.as_deref());

    Ok(MetadataSpecReport {
        formats,
        bext_chunk_bytes,
        covered_fields,
        total_truncations,
        total_warnings,
        digest,
    })
}

pub fn serialize_canonical_kv(tags: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    for (k, v) in tags {
        out.push_str(k);
        out.push('=');
        out.push_str(&escape_canonical_value(v));
        out.push('\n');
    }
    out
}

pub fn compute_fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn map_to_id3v24(
    meta: &ProjectExportMetadata,
    entries: &BTreeMap<MetadataField, String>,
    policy: &ExportMetadataPolicy,
) -> Result<FormatMappedTags, MetadataError> {
    let mut tags = BTreeMap::new();
    let mut truncations = Vec::new();
    let warnings = Vec::new();

    for (field, value) in entries {
        if matches!(
            field,
            MetadataField::TrackNumber
                | MetadataField::TrackTotal
                | MetadataField::DiscNumber
                | MetadataField::DiscTotal
        ) {
            continue;
        }
        if let Some(frame) = field.id3v24_frame() {
            let max_bytes = field.max_id3_bytes();
            let (final_val, ev) = apply_truncation(
                TagFormat::Id3v24,
                frame,
                value,
                max_bytes,
                policy.truncation_policy,
            )?;
            if let Some(event) = ev {
                truncations.push(event);
            }
            tags.insert(frame.to_string(), final_val);
        }
    }

    if let Some(track) = format_pair(meta.track_number, meta.track_total) {
        tags.insert("TRCK".to_string(), track);
    }
    if let Some(disc) = format_pair(meta.disc_number, meta.disc_total) {
        tags.insert("TPOS".to_string(), disc);
    }

    if policy.include_custom_tags {
        for (k, v) in &meta.custom_tags {
            let frame = format!("TXXX:{}", k.trim().to_ascii_uppercase());
            if tags.contains_key(&frame) {
                return Err(MetadataError::DuplicateMapping {
                    format: TagFormat::Id3v24,
                    tag_name: frame,
                });
            }
            let (final_val, ev) =
                apply_truncation(TagFormat::Id3v24, &frame, v, 1024, policy.truncation_policy)?;
            if let Some(event) = ev {
                truncations.push(event);
            }
            tags.insert(frame, final_val);
        }
    }

    Ok(FormatMappedTags {
        format: TagFormat::Id3v24,
        tags,
        truncations,
        warnings,
    })
}

fn map_to_vorbis(
    meta: &ProjectExportMetadata,
    entries: &BTreeMap<MetadataField, String>,
    policy: &ExportMetadataPolicy,
) -> Result<FormatMappedTags, MetadataError> {
    let mut tags = BTreeMap::new();
    let mut truncations = Vec::new();
    let warnings = Vec::new();

    for (field, value) in entries {
        if let Some(key) = field.vorbis_key() {
            let (final_val, ev) = apply_truncation(
                TagFormat::VorbisComment,
                key,
                value,
                65536,
                policy.truncation_policy,
            )?;
            if let Some(event) = ev {
                truncations.push(event);
            }
            tags.insert(key.to_string(), final_val);
        }
    }

    if policy.include_custom_tags {
        for (k, v) in &meta.custom_tags {
            let key = k.trim().to_ascii_uppercase();
            if tags.contains_key(&key) {
                return Err(MetadataError::DuplicateMapping {
                    format: TagFormat::VorbisComment,
                    tag_name: key,
                });
            }
            tags.insert(key, v.clone());
        }
    }

    Ok(FormatMappedTags {
        format: TagFormat::VorbisComment,
        tags,
        truncations,
        warnings,
    })
}

fn map_to_ixml(
    meta: &ProjectExportMetadata,
    entries: &BTreeMap<MetadataField, String>,
    policy: &ExportMetadataPolicy,
) -> Result<FormatMappedTags, MetadataError> {
    let mut tags = BTreeMap::new();
    let mut truncations = Vec::new();
    let mut warnings = Vec::new();

    for (field, value) in entries {
        if let Some(path) = field.ixml_path() {
            let (final_val, ev) =
                apply_truncation(TagFormat::Ixml, path, value, 4096, policy.truncation_policy)?;
            if let Some(event) = ev {
                truncations.push(event);
            }
            tags.insert(path.to_string(), final_val);
        } else {
            warnings.push(MappingWarning {
                format: TagFormat::Ixml,
                field: field.canonical_key().to_string(),
                message_zh: format!("iXML 无标准映射路径，已跳过字段「{}」", field.label_zh()),
            });
        }
    }

    if policy.include_custom_tags {
        for (k, v) in &meta.custom_tags {
            let path = format!("BWFXML/USER/{}", k.trim().to_ascii_uppercase());
            if tags.contains_key(&path) {
                return Err(MetadataError::DuplicateMapping {
                    format: TagFormat::Ixml,
                    tag_name: path,
                });
            }
            tags.insert(path, v.clone());
        }
    }

    Ok(FormatMappedTags {
        format: TagFormat::Ixml,
        tags,
        truncations,
        warnings,
    })
}

fn map_to_bwf_bext(
    meta: &ProjectExportMetadata,
    entries: &BTreeMap<MetadataField, String>,
    policy: &ExportMetadataPolicy,
) -> Result<FormatMappedTags, MetadataError> {
    let mut tags = BTreeMap::new();
    let mut truncations = Vec::new();
    let mut warnings = Vec::new();

    if let Some(ref bext) = meta.bext {
        let (desc, ev) = apply_truncation(
            TagFormat::BwfBext,
            "description",
            &bext.description,
            256,
            policy.truncation_policy,
        )?;
        if let Some(event) = ev {
            truncations.push(event);
        }
        tags.insert("description".to_string(), desc);
        tags.insert("originator".to_string(), bext.originator.clone());
        tags.insert(
            "originator_reference".to_string(),
            bext.originator_reference.clone(),
        );
        tags.insert(
            "origination_date".to_string(),
            bext.origination_date.format_bext(),
        );
        tags.insert(
            "origination_time".to_string(),
            bext.origination_time.format_bext(),
        );
        tags.insert(
            "time_reference".to_string(),
            bext.time_reference.sample_count.to_string(),
        );
        tags.insert(
            "time_reference_low".to_string(),
            bext.time_reference.low().to_string(),
        );
        tags.insert(
            "time_reference_high".to_string(),
            bext.time_reference.high().to_string(),
        );
        tags.insert("version".to_string(), bext.version.to_string());
        tags.insert("umid".to_string(), bext.format_umid_hex());
        if !bext.coding_history.is_empty() {
            tags.insert(
                "coding_history".to_string(),
                normalize_crlf(&bext.coding_history),
            );
        }
        if let Some(loudness) = bext.loudness {
            tags.insert(
                "loudness_value".to_string(),
                loudness.loudness_value.to_string(),
            );
            tags.insert(
                "loudness_range".to_string(),
                loudness.loudness_range.to_string(),
            );
            tags.insert(
                "max_true_peak_level".to_string(),
                loudness.max_true_peak_level.to_string(),
            );
            tags.insert(
                "max_momentary_loudness".to_string(),
                loudness.max_momentary_loudness.to_string(),
            );
            tags.insert(
                "max_short_term_loudness".to_string(),
                loudness.max_short_term_loudness.to_string(),
            );
        }
    } else if let Some(title) = entries.get(&MetadataField::Title) {
        let sanitized = sanitize_ascii_value("description", title, policy.ascii_sanitize_policy)?;
        let (desc, ev) = apply_truncation(
            TagFormat::BwfBext,
            "description",
            &sanitized,
            256,
            policy.truncation_policy,
        )?;
        if let Some(event) = ev {
            truncations.push(event);
        }
        tags.insert("description".to_string(), desc);
        warnings.push(MappingWarning {
            format: TagFormat::BwfBext,
            field: "bext".to_string(),
            message_zh: "未提供完整 BWF bext 元数据块，仅派生 description 摘要字段".to_string(),
        });
    }

    Ok(FormatMappedTags {
        format: TagFormat::BwfBext,
        tags,
        truncations,
        warnings,
    })
}

fn compute_report_digest(
    formats: &BTreeMap<TagFormat, FormatMappedTags>,
    bext_chunk_bytes: Option<&[u8]>,
) -> String {
    let mut payload = Vec::new();
    for (format, mapped) in formats {
        payload.extend_from_slice(format.canonical_name().as_bytes());
        payload.push(b'\n');
        let serialized = serialize_canonical_kv(&mapped.tags);
        payload.extend_from_slice(serialized.as_bytes());
        payload.push(0x1E);
    }
    if let Some(bytes) = bext_chunk_bytes {
        payload.extend_from_slice(b"bext_bin:");
        payload.extend_from_slice(bytes);
    }
    let hash = compute_fnv1a64(&payload);
    format!("bwfmeta-v1:{hash:016x}")
}

fn insert_opt(
    map: &mut BTreeMap<MetadataField, String>,
    field: MetadataField,
    value: &Option<String>,
) {
    if let Some(v) = value {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            map.insert(field, trimmed.to_string());
        }
    }
}

fn format_pair(num: Option<u32>, total: Option<u32>) -> Option<String> {
    match (num, total) {
        (Some(n), Some(t)) => Some(format!("{n}/{t}")),
        (Some(n), None) => Some(n.to_string()),
        (None, Some(t)) => Some(format!("0/{t}")),
        (None, None) => None,
    }
}

fn push_ascii_bytes(target: &mut String, bytes: &[u8]) {
    for &b in bytes {
        target.push(b as char);
    }
}

fn ascii_bytes_to_string(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len());
    push_ascii_bytes(&mut s, bytes);
    s
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), MetadataError> {
    if sample_rate_hz == 0 || sample_rate_hz > 768_000 {
        return Err(MetadataError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_loudness_field(
    field: &str,
    value: i16,
    min: i16,
    max: i16,
) -> Result<(), MetadataError> {
    if value < min || value > max {
        return Err(MetadataError::InvalidLoudness {
            field: field.to_string(),
            value,
        });
    }
    Ok(())
}

fn validate_ascii_field(field: &str, value: &str, max_bytes: usize) -> Result<(), MetadataError> {
    if value.len() > max_bytes {
        return Err(MetadataError::InvalidLength {
            field: field.to_string(),
            max_bytes,
            actual_bytes: value.len(),
        });
    }
    for (idx, ch) in value.chars().enumerate() {
        if !ch.is_ascii() {
            return Err(MetadataError::InvalidAscii {
                field: field.to_string(),
                byte_offset: idx,
                ch,
            });
        }
        if ch.is_ascii_control() {
            return Err(MetadataError::InvalidControlChar {
                field: field.to_string(),
                byte_offset: idx,
            });
        }
    }
    Ok(())
}

fn validate_custom_tag_key(key: &str) -> Result<(), MetadataError> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err(MetadataError::InvalidCustomKey {
            key: key.to_string(),
            reason: "键名不能为空".to_string(),
        });
    }
    if trimmed.len() > 64 {
        return Err(MetadataError::InvalidCustomKey {
            key: key.to_string(),
            reason: "键名长度不能超过 64 字节".to_string(),
        });
    }
    for ch in trimmed.chars() {
        if !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-') {
            return Err(MetadataError::InvalidCustomKey {
                key: key.to_string(),
                reason: format!("仅允许 ASCII 字母、数字、下划线或连字符，发现「{ch}」"),
            });
        }
    }
    Ok(())
}

fn write_padded_ascii(buf: &mut Vec<u8>, value: &str, width: usize) {
    let bytes = value.as_bytes();
    let copy_len = bytes.len().min(width);
    buf.extend_from_slice(&bytes[..copy_len]);
    if copy_len < width {
        buf.resize(buf.len() + (width - copy_len), 0);
    }
}

fn normalize_crlf(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    let mut prev_cr = false;
    for ch in input.chars() {
        if ch == '\r' {
            out.push_str("\r\n");
            prev_cr = true;
        } else if ch == '\n' {
            if !prev_cr {
                out.push_str("\r\n");
            }
            prev_cr = false;
        } else {
            out.push(ch);
            prev_cr = false;
        }
    }
    out
}

fn escape_canonical_value(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for ch in v.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

fn parse_ascii_u8(bytes: &[u8]) -> Option<u8> {
    let mut val: u8 = 0;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val.checked_mul(10)?.checked_add(b - b'0')?;
    }
    Some(val)
}

fn parse_ascii_u16(bytes: &[u8]) -> Option<u16> {
    let mut val: u16 = 0;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val.checked_mul(10)?.checked_add(u16::from(b - b'0'))?;
    }
    Some(val)
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn is_leap_year(year: u16) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn lower_hex_char(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'a' + (nibble - 10)) as char,
        _ => '0',
    }
}

#[cfg(test)]
mod tests;
