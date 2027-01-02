use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const CART_FIXED_HEADER_BYTES: usize = 2048;
const CART_VERSION_BYTES: usize = 4;
const CART_TEXT_64_BYTES: usize = 64;
const CART_DATE_BYTES: usize = 10;
const CART_TIME_BYTES: usize = 8;
const CART_POST_TIMER_COUNT: usize = 8;
const CART_POST_TIMER_ENTRY_BYTES: usize = 8;
const CART_RESERVED_BYTES: usize = 276;
const CART_URL_BYTES: usize = 1024;
const CART_MAX_TAG_TEXT_DEFAULT: usize = 65536;
const RIFF_HEADER_BYTES: usize = 12;
const RIFF_CHUNK_HEADER_BYTES: usize = 8;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;

pub fn cart_fixed_header_size() -> usize {
    CART_FIXED_HEADER_BYTES
}

pub fn cart_post_timer_capacity() -> usize {
    CART_POST_TIMER_COUNT
}

pub fn cart_url_field_size() -> usize {
    CART_URL_BYTES
}

pub fn cart_reserved_field_size() -> usize {
    CART_RESERVED_BYTES
}

pub fn cart_spec_schema_id() -> &'static str {
    "ARCH_BROADCAST_WAV_CART_SPEC_V1"
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CartTextField {
    Title,
    Artist,
    CutId,
    ClientId,
    Category,
    Classification,
    OutCue,
    ProducerAppId,
    ProducerAppVersion,
    UserDef,
    Url,
}

impl CartTextField {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Title => "标题(Title)",
            Self::Artist => "艺术家(Artist)",
            Self::CutId => "素材编号(CutID)",
            Self::ClientId => "客户编号(ClientID)",
            Self::Category => "分类(Category)",
            Self::Classification => "分级(Classification)",
            Self::OutCue => "结束提示(OutCue)",
            Self::ProducerAppId => "制作应用标识(ProducerAppID)",
            Self::ProducerAppVersion => "制作应用版本(ProducerAppVersion)",
            Self::UserDef => "用户自定义(UserDef)",
            Self::Url => "关联地址(URL)",
        }
    }

    pub fn byte_limit(self) -> usize {
        match self {
            Self::Url => CART_URL_BYTES,
            _ => CART_TEXT_64_BYTES,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CartDateField {
    StartDate,
    EndDate,
}

impl CartDateField {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StartDate => "起始日期(StartDate)",
            Self::EndDate => "结束日期(EndDate)",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CartTimeField {
    StartTime,
    EndTime,
}

impl CartTimeField {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StartTime => "起始时间(StartTime)",
            Self::EndTime => "结束时间(EndTime)",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CartChunkError {
    ChunkTooShort {
        actual: usize,
        minimum: usize,
    },
    ChunkSizeExceedsLimit {
        actual: usize,
        maximum: usize,
    },
    InvalidFourCc {
        expected: [u8; 4],
        actual: [u8; 4],
    },
    RiffChunkSizeMismatch {
        declared: usize,
        actual: usize,
    },
    InvalidVersionFormat {
        raw: String,
    },
    FieldExceedsByteLimit {
        field: CartTextField,
        actual: usize,
        limit: usize,
    },
    FieldContainsForbiddenByte {
        field: CartTextField,
        byte: u8,
        offset: usize,
    },
    FieldContainsNonAscii {
        field: CartTextField,
        offset: usize,
    },
    InvalidDateFormat {
        field: CartDateField,
        value: String,
    },
    InvalidDateCalendar {
        field: CartDateField,
        year: u16,
        month: u8,
        day: u8,
    },
    InvalidTimeFormat {
        field: CartTimeField,
        value: String,
    },
    InvalidTimeRange {
        field: CartTimeField,
        hour: u8,
        minute: u8,
        second: u8,
    },
    ScheduleWindowInverted {
        start: String,
        end: String,
    },
    TooManyPostTimers {
        count: usize,
        maximum: usize,
    },
    InvalidTimerUsageFourCc {
        slot: usize,
        raw: [u8; 4],
    },
    DuplicateTimerUsage {
        usage: String,
    },
    TimerSampleOutOfRange {
        usage: String,
        sample_offset: u32,
        total_samples: u64,
    },
    TimerPairInverted {
        start_usage: String,
        start_sample: u32,
        end_usage: String,
        end_sample: u32,
    },
    InvalidLevelReference {
        value: u32,
    },
    NonZeroReservedBytes {
        non_zero_count: usize,
    },
    InvalidUrlFormat {
        reason: String,
    },
    TagTextExceedsLimit {
        actual: usize,
        maximum: usize,
    },
    InvalidTagTextEntry {
        line: usize,
        reason: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBitDepth {
        bit_depth: u16,
    },
    RiffContainerInvalid {
        reason: String,
    },
    CartChunkNotFound,
    ManifestIntegrityMismatch {
        expected: u64,
        actual: u64,
    },
}

impl CartChunkError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::ChunkTooShort { actual, minimum } => {
                format!(
                    "广播 WAV Cart 块长度不足：实际为 {} 字节，至少需要 {} 字节",
                    actual, minimum
                )
            }
            Self::ChunkSizeExceedsLimit { actual, maximum } => {
                format!(
                    "广播 WAV Cart 块长度超出上限：实际为 {} 字节，允许最大 {} 字节",
                    actual, maximum
                )
            }
            Self::InvalidFourCc { expected, actual } => {
                format!(
                    "RIFF 块标识不匹配：期望 {:02X?}, 实际 {:02X?}",
                    expected, actual
                )
            }
            Self::RiffChunkSizeMismatch { declared, actual } => {
                format!(
                    "RIFF 块声明长度与实际负载不一致：声明 {} 字节，实际 {} 字节",
                    declared, actual
                )
            }
            Self::InvalidVersionFormat { raw } => {
                format!(
                    "AES46 Cart 版本字段格式非法：'{}'，必须为 4 位十进制数字",
                    raw
                )
            }
            Self::FieldExceedsByteLimit {
                field,
                actual,
                limit,
            } => {
                format!(
                    "字段 {} 字节长度超限：实际 {} 字节，最大允许 {} 字节",
                    field.label_zh(),
                    actual,
                    limit
                )
            }
            Self::FieldContainsForbiddenByte {
                field,
                byte,
                offset,
            } => {
                format!(
                    "字段 {} 在字节偏移 {} 处包含非法控制字节 0x{:02X}",
                    field.label_zh(),
                    offset,
                    byte
                )
            }
            Self::FieldContainsNonAscii { field, offset } => {
                format!(
                    "字段 {} 在字节偏移 {} 处包含非 ASCII 字节，严格模式下禁止",
                    field.label_zh(),
                    offset
                )
            }
            Self::InvalidDateFormat { field, value } => {
                format!(
                    "日期字段 {} 格式非法：'{}'，必须为 YYYY-MM-DD",
                    field.label_zh(),
                    value
                )
            }
            Self::InvalidDateCalendar {
                field,
                year,
                month,
                day,
            } => {
                format!(
                    "日期字段 {} 包含无效公历日期：{:04}-{:02}-{:02}",
                    field.label_zh(),
                    year,
                    month,
                    day
                )
            }
            Self::InvalidTimeFormat { field, value } => {
                format!(
                    "时间字段 {} 格式非法：'{}'，必须为 hh:mm:ss",
                    field.label_zh(),
                    value
                )
            }
            Self::InvalidTimeRange {
                field,
                hour,
                minute,
                second,
            } => {
                format!(
                    "时间字段 {} 超出 24 小时有效范围：{:02}:{:02}:{:02}",
                    field.label_zh(),
                    hour,
                    minute,
                    second
                )
            }
            Self::ScheduleWindowInverted { start, end } => {
                format!(
                    "播出时间窗口倒置：起始时间 '{}' 晚于结束时间 '{}'",
                    start, end
                )
            }
            Self::TooManyPostTimers { count, maximum } => {
                format!(
                    "定时器槽位数量超限：提供了 {} 个，AES46 规范最多允许 {} 个",
                    count, maximum
                )
            }
            Self::InvalidTimerUsageFourCc { slot, raw } => {
                format!(
                    "第 {} 号定时器用途四字符码非法：{:02X?}，必须为可打印 ASCII 字符",
                    slot, raw
                )
            }
            Self::DuplicateTimerUsage { usage } => {
                format!("存在重复的定时器用途标识：'{}'", usage)
            }
            Self::TimerSampleOutOfRange {
                usage,
                sample_offset,
                total_samples,
            } => {
                format!(
                    "定时器 '{}' 的采样偏移 {} 超出音频总采样数 {}",
                    usage, sample_offset, total_samples
                )
            }
            Self::TimerPairInverted {
                start_usage,
                start_sample,
                end_usage,
                end_sample,
            } => {
                format!(
                    "成对定时器区间倒置：起点 '{}' ({}) 大于终点 '{}' ({})",
                    start_usage, start_sample, end_usage, end_sample
                )
            }
            Self::InvalidLevelReference { value } => {
                format!("参考电平值非法：{}，超出有效量化参考范围", value)
            }
            Self::NonZeroReservedBytes { non_zero_count } => {
                format!(
                    "保留区存在 {} 个非零字节，严格模式下保留区必须全零填充",
                    non_zero_count
                )
            }
            Self::InvalidUrlFormat { reason } => {
                format!("关联地址(URL)格式非法：{}", reason)
            }
            Self::TagTextExceedsLimit { actual, maximum } => {
                format!(
                    "扩展标签文本(TagText)长度超限：实际 {} 字节，最大允许 {} 字节",
                    actual, maximum
                )
            }
            Self::InvalidTagTextEntry { line, reason } => {
                format!("扩展标签文本第 {} 行格式非法：{}", line, reason)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!(
                    "采样率非法：{} Hz，必须大于 0 且不超过 768000 Hz",
                    sample_rate_hz
                )
            }
            Self::InvalidBitDepth { bit_depth } => {
                format!(
                    "量化位深非法：{} bit，仅支持 8、16、24 或 32 位线性 PCM",
                    bit_depth
                )
            }
            Self::RiffContainerInvalid { reason } => {
                format!("RIFF WAVE 容器结构无效：{}", reason)
            }
            Self::CartChunkNotFound => String::from("RIFF WAVE 容器中未找到 AES46 cart 元数据块"),
            Self::ManifestIntegrityMismatch { expected, actual } => {
                format!(
                    "审计清单完整性校验失败：期望指纹 0x{:016X}，实际计算 0x{:016X}",
                    expected, actual
                )
            }
        }
    }
}

impl fmt::Display for CartChunkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for CartChunkError {}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CartVersion {
    pub major: u8,
    pub minor: u8,
}

impl CartVersion {
    pub fn aes46_v1_01() -> Self {
        Self { major: 1, minor: 1 }
    }

    pub fn new(major: u8, minor: u8) -> Result<Self, CartChunkError> {
        if major > 99 || minor > 99 {
            return Err(CartChunkError::InvalidVersionFormat {
                raw: format!("{}.{}", major, minor),
            });
        }
        Ok(Self { major, minor })
    }

    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, CartChunkError> {
        if bytes.len() != CART_VERSION_BYTES {
            return Err(CartChunkError::InvalidVersionFormat {
                raw: String::from_utf8_lossy(bytes).into_owned(),
            });
        }
        for &b in bytes {
            if !b.is_ascii_digit() {
                return Err(CartChunkError::InvalidVersionFormat {
                    raw: String::from_utf8_lossy(bytes).into_owned(),
                });
            }
        }
        let major = (bytes[0] - b'0') * 10 + (bytes[1] - b'0');
        let minor = (bytes[2] - b'0') * 10 + (bytes[3] - b'0');
        Ok(Self { major, minor })
    }

    pub fn to_bytes(self) -> [u8; CART_VERSION_BYTES] {
        [
            b'0' + (self.major / 10),
            b'0' + (self.major % 10),
            b'0' + (self.minor / 10),
            b'0' + (self.minor % 10),
        ]
    }

    pub fn to_canonical_string(self) -> String {
        format!("{:02}{:02}", self.major, self.minor)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CartDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl CartDate {
    pub fn new(
        year: u16,
        month: u8,
        day: u8,
        field: CartDateField,
    ) -> Result<Self, CartChunkError> {
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
            return Err(CartChunkError::InvalidDateCalendar {
                field,
                year,
                month,
                day,
            });
        }
        let max_day = days_in_month(year, month);
        if day == 0 || day > max_day {
            return Err(CartChunkError::InvalidDateCalendar {
                field,
                year,
                month,
                day,
            });
        }
        Ok(Self { year, month, day })
    }

    pub fn open_ended_max() -> Self {
        Self {
            year: 9999,
            month: 12,
            day: 31,
        }
    }

    pub fn parse_str(
        raw: &str,
        field: CartDateField,
        allow_slash_separator: bool,
    ) -> Result<Option<Self>, CartChunkError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        let bytes = trimmed.as_bytes();
        if bytes.len() != CART_DATE_BYTES {
            return Err(CartChunkError::InvalidDateFormat {
                field,
                value: trimmed.to_owned(),
            });
        }
        let sep1 = bytes[4];
        let sep2 = bytes[7];
        let sep_valid = (sep1 == b'-' && sep2 == b'-')
            || (allow_slash_separator && sep1 == b'/' && sep2 == b'/');
        if !sep_valid {
            return Err(CartChunkError::InvalidDateFormat {
                field,
                value: trimmed.to_owned(),
            });
        }
        let year =
            parse_ascii_u16(&bytes[0..4]).ok_or_else(|| CartChunkError::InvalidDateFormat {
                field,
                value: trimmed.to_owned(),
            })?;
        let month =
            parse_ascii_u8(&bytes[5..7]).ok_or_else(|| CartChunkError::InvalidDateFormat {
                field,
                value: trimmed.to_owned(),
            })?;
        let day =
            parse_ascii_u8(&bytes[8..10]).ok_or_else(|| CartChunkError::InvalidDateFormat {
                field,
                value: trimmed.to_owned(),
            })?;
        Self::new(year, month, day, field).map(Some)
    }

    pub fn to_canonical_string(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CartTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl CartTime {
    pub fn new(
        hour: u8,
        minute: u8,
        second: u8,
        field: CartTimeField,
    ) -> Result<Self, CartChunkError> {
        if hour > 23 || minute > 59 || second > 59 {
            return Err(CartChunkError::InvalidTimeRange {
                field,
                hour,
                minute,
                second,
            });
        }
        Ok(Self {
            hour,
            minute,
            second,
        })
    }

    pub fn midnight() -> Self {
        Self {
            hour: 0,
            minute: 0,
            second: 0,
        }
    }

    pub fn end_of_day() -> Self {
        Self {
            hour: 23,
            minute: 59,
            second: 59,
        }
    }

    pub fn parse_str(raw: &str, field: CartTimeField) -> Result<Option<Self>, CartChunkError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        let bytes = trimmed.as_bytes();
        if bytes.len() != CART_TIME_BYTES || bytes[2] != b':' || bytes[5] != b':' {
            return Err(CartChunkError::InvalidTimeFormat {
                field,
                value: trimmed.to_owned(),
            });
        }
        let hour =
            parse_ascii_u8(&bytes[0..2]).ok_or_else(|| CartChunkError::InvalidTimeFormat {
                field,
                value: trimmed.to_owned(),
            })?;
        let minute =
            parse_ascii_u8(&bytes[3..5]).ok_or_else(|| CartChunkError::InvalidTimeFormat {
                field,
                value: trimmed.to_owned(),
            })?;
        let second =
            parse_ascii_u8(&bytes[6..8]).ok_or_else(|| CartChunkError::InvalidTimeFormat {
                field,
                value: trimmed.to_owned(),
            })?;
        Self::new(hour, minute, second, field).map(Some)
    }

    pub fn to_seconds_of_day(self) -> u32 {
        u32::from(self.hour) * 3600 + u32::from(self.minute) * 60 + u32::from(self.second)
    }

    pub fn to_canonical_string(self) -> String {
        format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct BroadcastScheduleWindow {
    pub start_date: Option<CartDate>,
    pub start_time: Option<CartTime>,
    pub end_date: Option<CartDate>,
    pub end_time: Option<CartTime>,
}

impl BroadcastScheduleWindow {
    pub fn validate(&self) -> Result<(), CartChunkError> {
        if let (Some(sd), Some(ed)) = (self.start_date, self.end_date) {
            let st = self.start_time.unwrap_or_else(CartTime::midnight);
            let et = self.end_time.unwrap_or_else(CartTime::end_of_day);
            if (sd, st) > (ed, et) {
                return Err(CartChunkError::ScheduleWindowInverted {
                    start: format!("{} {}", sd.to_canonical_string(), st.to_canonical_string()),
                    end: format!("{} {}", ed.to_canonical_string(), et.to_canonical_string()),
                });
            }
        }
        Ok(())
    }

    pub fn is_open_ended(&self) -> bool {
        match self.end_date {
            None => true,
            Some(date) => date == CartDate::open_ended_max(),
        }
    }

    pub fn is_active_at(&self, date: CartDate, time: CartTime) -> bool {
        if let Some(sd) = self.start_date {
            let st = self.start_time.unwrap_or_else(CartTime::midnight);
            if (date, time) < (sd, st) {
                return false;
            }
        }
        if let Some(ed) = self.end_date {
            let et = self.end_time.unwrap_or_else(CartTime::end_of_day);
            if (date, time) > (ed, et) {
                return false;
            }
        }
        true
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CartCategory {
    Music,
    Commercial,
    StationId,
    PublicService,
    News,
    Promo,
    Liner,
    Sweeper,
    MusicBed,
    SoundEffect,
    Custom(String),
}

impl CartCategory {
    pub fn parse_str(raw: &str) -> Self {
        let trimmed = raw.trim();
        match trimmed.to_ascii_uppercase().as_str() {
            "MUS" => Self::Music,
            "COM" => Self::Commercial,
            "ID" => Self::StationId,
            "PSA" => Self::PublicService,
            "NWS" => Self::News,
            "PRO" => Self::Promo,
            "LIN" => Self::Liner,
            "SWE" => Self::Sweeper,
            "BED" => Self::MusicBed,
            "SFX" => Self::SoundEffect,
            _ => Self::Custom(trimmed.to_owned()),
        }
    }

    pub fn as_code(&self) -> &str {
        match self {
            Self::Music => "MUS",
            Self::Commercial => "COM",
            Self::StationId => "ID",
            Self::PublicService => "PSA",
            Self::News => "NWS",
            Self::Promo => "PRO",
            Self::Liner => "LIN",
            Self::Sweeper => "SWE",
            Self::MusicBed => "BED",
            Self::SoundEffect => "SFX",
            Self::Custom(s) => s.as_str(),
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Music => "音乐节目",
            Self::Commercial => "商业广告",
            Self::StationId => "台呼标识",
            Self::PublicService => "公益播报",
            Self::News => "新闻资讯",
            Self::Promo => "节目宣传",
            Self::Liner => "串场口播",
            Self::Sweeper => "过渡片花",
            Self::MusicBed => "背景垫乐",
            Self::SoundEffect => "音效素材",
            Self::Custom(_) => "自定义分类",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LevelReference {
    pub raw_value: u32,
}

impl LevelReference {
    pub fn unspecified() -> Self {
        Self { raw_value: 0 }
    }

    pub fn from_pcm_bit_depth(bit_depth: u16) -> Result<Self, CartChunkError> {
        let raw_value = match bit_depth {
            8 => 128,
            16 => 32768,
            24 => 8_388_608,
            32 => 2_147_483_648,
            _ => return Err(CartChunkError::InvalidBitDepth { bit_depth }),
        };
        Ok(Self { raw_value })
    }

    pub fn new(raw_value: u32) -> Self {
        Self { raw_value }
    }

    pub fn headroom_db_relative_to_full_scale(
        self,
        bit_depth: u16,
    ) -> Result<Option<f64>, CartChunkError> {
        let full_scale = Self::from_pcm_bit_depth(bit_depth)?.raw_value;
        if self.raw_value == 0 {
            return Ok(None);
        }
        if self.raw_value > full_scale {
            return Err(CartChunkError::InvalidLevelReference {
                value: self.raw_value,
            });
        }
        let ratio = f64::from(self.raw_value) / f64::from(full_scale);
        Ok(Some(20.0 * ratio.log10()))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PostTimerUsage {
    Seg,
    SegStart,
    SegEnd,
    Int,
    IntStart,
    IntEnd,
    Aud,
    AudStart,
    AudEnd,
    EndOfData,
    Sec1,
    Sec2,
    Sec3,
    Sec4,
    Ter1,
    Mrk1,
    HookStart,
    HookEnd,
    Out,
    Custom([u8; 4]),
}

impl PostTimerUsage {
    pub fn from_fourcc(bytes: [u8; 4], slot: usize) -> Result<Option<Self>, CartChunkError> {
        if bytes == [0, 0, 0, 0] || bytes == *b"    " {
            return Ok(None);
        }
        for b in bytes {
            if !(0x20..=0x7E).contains(&b) {
                return Err(CartChunkError::InvalidTimerUsageFourCc { slot, raw: bytes });
            }
        }
        let usage = match &bytes {
            b"SEG " => Self::Seg,
            b"SEGs" => Self::SegStart,
            b"SEGe" => Self::SegEnd,
            b"INT " => Self::Int,
            b"INTs" => Self::IntStart,
            b"INTe" => Self::IntEnd,
            b"AUD " => Self::Aud,
            b"AUDs" => Self::AudStart,
            b"AUDe" => Self::AudEnd,
            b"EOD " => Self::EndOfData,
            b"SEC1" => Self::Sec1,
            b"SEC2" => Self::Sec2,
            b"SEC3" => Self::Sec3,
            b"SEC4" => Self::Sec4,
            b"TER1" => Self::Ter1,
            b"MRK1" => Self::Mrk1,
            b"HKS " => Self::HookStart,
            b"HKE " => Self::HookEnd,
            b"OUT " => Self::Out,
            _ => Self::Custom(bytes),
        };
        Ok(Some(usage))
    }

    pub fn to_fourcc(self) -> [u8; 4] {
        match self {
            Self::Seg => *b"SEG ",
            Self::SegStart => *b"SEGs",
            Self::SegEnd => *b"SEGe",
            Self::Int => *b"INT ",
            Self::IntStart => *b"INTs",
            Self::IntEnd => *b"INTe",
            Self::Aud => *b"AUD ",
            Self::AudStart => *b"AUDs",
            Self::AudEnd => *b"AUDe",
            Self::EndOfData => *b"EOD ",
            Self::Sec1 => *b"SEC1",
            Self::Sec2 => *b"SEC2",
            Self::Sec3 => *b"SEC3",
            Self::Sec4 => *b"SEC4",
            Self::Ter1 => *b"TER1",
            Self::Mrk1 => *b"MRK1",
            Self::HookStart => *b"HKS ",
            Self::HookEnd => *b"HKE ",
            Self::Out => *b"OUT ",
            Self::Custom(raw) => raw,
        }
    }

    pub fn canonical_code(self) -> String {
        let raw = self.to_fourcc();
        String::from_utf8_lossy(&raw).trim_end().to_owned()
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Seg => "衔接切入点(SEG)",
            Self::SegStart => "衔接区间起点(SEGs)",
            Self::SegEnd => "衔接区间终点(SEGe)",
            Self::Int => "前奏结束点(INT)",
            Self::IntStart => "前奏区间起点(INTs)",
            Self::IntEnd => "前奏区间终点(INTe)",
            Self::Aud => "音频有效点(AUD)",
            Self::AudStart => "音频起始点(AUDs)",
            Self::AudEnd => "音频结束点(AUDe)",
            Self::EndOfData => "数据结束点(EOD)",
            Self::Sec1 => "副触发点1(SEC1)",
            Self::Sec2 => "副触发点2(SEC2)",
            Self::Sec3 => "副触发点3(SEC3)",
            Self::Sec4 => "副触发点4(SEC4)",
            Self::Ter1 => "三级触发点1(TER1)",
            Self::Mrk1 => "标记点1(MRK1)",
            Self::HookStart => "高潮试听起点(HKS)",
            Self::HookEnd => "高潮试听终点(HKE)",
            Self::Out => "淡出点(OUT)",
            Self::Custom(_) => "自定义定时器",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CartPostTimer {
    pub usage: PostTimerUsage,
    pub sample_offset: u32,
}

impl CartPostTimer {
    pub fn new(usage: PostTimerUsage, sample_offset: u32) -> Self {
        Self {
            usage,
            sample_offset,
        }
    }

    pub fn from_milliseconds(
        usage: PostTimerUsage,
        milliseconds: u64,
        sample_rate_hz: u32,
    ) -> Result<Self, CartChunkError> {
        validate_sample_rate(sample_rate_hz)?;
        let samples_u128 = u128::from(milliseconds) * u128::from(sample_rate_hz) / 1000;
        if samples_u128 > u128::from(u32::MAX) {
            return Err(CartChunkError::TimerSampleOutOfRange {
                usage: usage.canonical_code(),
                sample_offset: u32::MAX,
                total_samples: u64::from(u32::MAX),
            });
        }
        Ok(Self {
            usage,
            sample_offset: samples_u128 as u32,
        })
    }

    pub fn to_milliseconds(self, sample_rate_hz: u32) -> Result<u64, CartChunkError> {
        validate_sample_rate(sample_rate_hz)?;
        let ms = u128::from(self.sample_offset) * 1000 / u128::from(sample_rate_hz);
        Ok(ms as u64)
    }

    pub fn to_seconds(self, sample_rate_hz: u32) -> Result<f64, CartChunkError> {
        validate_sample_rate(sample_rate_hz)?;
        Ok(f64::from(self.sample_offset) / f64::from(sample_rate_hz))
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct CartTagText {
    pub key_values: BTreeMap<String, String>,
    pub extra_lines: Vec<String>,
}

impl CartTagText {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_kv(&mut self, key: &str, value: &str) -> Result<(), CartChunkError> {
        let k = key.trim();
        let v = value.trim();
        if k.is_empty() || k.contains('=') || k.contains('\r') || k.contains('\n') {
            return Err(CartChunkError::InvalidTagTextEntry {
                line: 0,
                reason: String::from("键名不能为空且禁止包含等号或换行符"),
            });
        }
        if v.contains('\r') || v.contains('\n') {
            return Err(CartChunkError::InvalidTagTextEntry {
                line: 0,
                reason: String::from("键值禁止包含回车或换行符"),
            });
        }
        self.key_values.insert(k.to_owned(), v.to_owned());
        Ok(())
    }

    pub fn push_extra_line(&mut self, line: &str) -> Result<(), CartChunkError> {
        let trimmed = line.trim();
        if trimmed.contains('\r') || trimmed.contains('\n') {
            return Err(CartChunkError::InvalidTagTextEntry {
                line: self.extra_lines.len() + 1,
                reason: String::from("自由文本行禁止包含内嵌换行符"),
            });
        }
        if !trimmed.is_empty() {
            self.extra_lines.push(trimmed.to_owned());
        }
        Ok(())
    }

    pub fn parse_bytes(raw: &[u8], strict: bool, max_bytes: usize) -> Result<Self, CartChunkError> {
        if raw.len() > max_bytes {
            return Err(CartChunkError::TagTextExceedsLimit {
                actual: raw.len(),
                maximum: max_bytes,
            });
        }
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        let slice = &raw[..end];
        if slice.is_empty() {
            return Ok(Self::default());
        }
        let text = match core::str::from_utf8(slice) {
            Ok(s) => s.to_owned(),
            Err(_) if !strict => String::from_utf8_lossy(slice).into_owned(),
            Err(_) => {
                return Err(CartChunkError::InvalidTagTextEntry {
                    line: 1,
                    reason: String::from("扩展标签文本包含无效 UTF-8 字节序列"),
                });
            }
        };
        let mut parsed = Self::default();
        for (idx, raw_line) in text.split('\n').enumerate() {
            let line = raw_line.trim_end_matches('\r').trim();
            if line.is_empty() {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let key = k.trim();
                let val = v.trim();
                if key.is_empty() {
                    if strict {
                        return Err(CartChunkError::InvalidTagTextEntry {
                            line: idx + 1,
                            reason: String::from("键值对缺少有效键名"),
                        });
                    }
                    parsed.extra_lines.push(line.to_owned());
                } else {
                    parsed.key_values.insert(key.to_owned(), val.to_owned());
                }
            } else {
                parsed.extra_lines.push(line.to_owned());
            }
        }
        Ok(parsed)
    }

    pub fn to_crlf_bytes(&self, max_bytes: usize) -> Result<Vec<u8>, CartChunkError> {
        let mut out = String::new();
        for (k, v) in &self.key_values {
            if k.trim().is_empty() || k.contains('=') || k.contains('\r') || k.contains('\n') {
                return Err(CartChunkError::InvalidTagTextEntry {
                    line: 0,
                    reason: String::from("序列化键值对时检测到非法键名"),
                });
            }
            if v.contains('\r') || v.contains('\n') {
                return Err(CartChunkError::InvalidTagTextEntry {
                    line: 0,
                    reason: String::from("序列化键值对时检测到非法换行符"),
                });
            }
            out.push_str(k);
            out.push('=');
            out.push_str(v);
            out.push_str("\r\n");
        }
        for (idx, line) in self.extra_lines.iter().enumerate() {
            if line.contains('\r') || line.contains('\n') {
                return Err(CartChunkError::InvalidTagTextEntry {
                    line: idx + 1,
                    reason: String::from("序列化附加行时检测到非法换行符"),
                });
            }
            if !line.is_empty() {
                out.push_str(line);
                out.push_str("\r\n");
            }
        }
        let bytes = out.into_bytes();
        if bytes.len() > max_bytes {
            return Err(CartChunkError::TagTextExceedsLimit {
                actual: bytes.len(),
                maximum: max_bytes,
            });
        }
        Ok(bytes)
    }

    pub fn is_empty(&self) -> bool {
        self.key_values.is_empty() && self.extra_lines.is_empty()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CartDecodeMode {
    Strict,
    BroadcastCompatible,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CartDecodePolicy {
    pub mode: CartDecodeMode,
    pub max_tag_text_bytes: usize,
    pub reject_duplicate_timers: bool,
    pub validate_schedule_window: bool,
}

impl CartDecodePolicy {
    pub fn strict() -> Self {
        Self {
            mode: CartDecodeMode::Strict,
            max_tag_text_bytes: CART_MAX_TAG_TEXT_DEFAULT,
            reject_duplicate_timers: true,
            validate_schedule_window: true,
        }
    }

    pub fn broadcast_compatible() -> Self {
        Self {
            mode: CartDecodeMode::BroadcastCompatible,
            max_tag_text_bytes: CART_MAX_TAG_TEXT_DEFAULT,
            reject_duplicate_timers: false,
            validate_schedule_window: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CartEncodePolicy {
    pub padding_byte: u8,
    pub require_ascii_fields: bool,
    pub validate_schedule_window: bool,
    pub reject_duplicate_timers: bool,
    pub include_even_pad_byte: bool,
    pub max_tag_text_bytes: usize,
}

impl CartEncodePolicy {
    pub fn aes46_strict() -> Self {
        Self {
            padding_byte: 0x00,
            require_ascii_fields: true,
            validate_schedule_window: true,
            reject_duplicate_timers: true,
            include_even_pad_byte: true,
            max_tag_text_bytes: CART_MAX_TAG_TEXT_DEFAULT,
        }
    }

    pub fn space_padded_legacy() -> Self {
        Self {
            padding_byte: 0x20,
            require_ascii_fields: true,
            validate_schedule_window: true,
            reject_duplicate_timers: true,
            include_even_pad_byte: true,
            max_tag_text_bytes: CART_MAX_TAG_TEXT_DEFAULT,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct CartValidationContext {
    pub sample_rate_hz: Option<u32>,
    pub total_audio_samples: Option<u64>,
    pub pcm_bit_depth: Option<u16>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CartChunk {
    pub version: CartVersion,
    pub title: String,
    pub artist: String,
    pub cut_id: String,
    pub client_id: String,
    pub category: CartCategory,
    pub classification: String,
    pub out_cue: String,
    pub schedule: BroadcastScheduleWindow,
    pub producer_app_id: String,
    pub producer_app_version: String,
    pub user_def: String,
    pub level_reference: LevelReference,
    pub post_timers: Vec<CartPostTimer>,
    pub url: String,
    pub tag_text: CartTagText,
    pub reserved_non_zero_count: usize,
}

impl CartChunk {
    pub fn new(title: &str, cut_id: &str) -> Self {
        Self {
            version: CartVersion::aes46_v1_01(),
            title: title.to_owned(),
            artist: String::new(),
            cut_id: cut_id.to_owned(),
            client_id: String::new(),
            category: CartCategory::Music,
            classification: String::new(),
            out_cue: String::new(),
            schedule: BroadcastScheduleWindow::default(),
            producer_app_id: String::from("Unbound-DAW"),
            producer_app_version: String::from("0.1.0"),
            user_def: String::new(),
            level_reference: LevelReference::unspecified(),
            post_timers: Vec::new(),
            url: String::new(),
            tag_text: CartTagText::default(),
            reserved_non_zero_count: 0,
        }
    }

    pub fn validate(
        &self,
        policy: CartEncodePolicy,
        context: CartValidationContext,
    ) -> Result<(), CartChunkError> {
        let _ = CartVersion::new(self.version.major, self.version.minor)?;
        validate_text_field(
            CartTextField::Title,
            &self.title,
            policy.require_ascii_fields,
        )?;
        validate_text_field(
            CartTextField::Artist,
            &self.artist,
            policy.require_ascii_fields,
        )?;
        validate_text_field(
            CartTextField::CutId,
            &self.cut_id,
            policy.require_ascii_fields,
        )?;
        validate_text_field(
            CartTextField::ClientId,
            &self.client_id,
            policy.require_ascii_fields,
        )?;
        validate_text_field(
            CartTextField::Category,
            self.category.as_code(),
            policy.require_ascii_fields,
        )?;
        validate_text_field(
            CartTextField::Classification,
            &self.classification,
            policy.require_ascii_fields,
        )?;
        validate_text_field(
            CartTextField::OutCue,
            &self.out_cue,
            policy.require_ascii_fields,
        )?;
        validate_text_field(
            CartTextField::ProducerAppId,
            &self.producer_app_id,
            policy.require_ascii_fields,
        )?;
        validate_text_field(
            CartTextField::ProducerAppVersion,
            &self.producer_app_version,
            policy.require_ascii_fields,
        )?;
        validate_text_field(
            CartTextField::UserDef,
            &self.user_def,
            policy.require_ascii_fields,
        )?;
        validate_text_field(CartTextField::Url, &self.url, policy.require_ascii_fields)?;
        validate_url_syntax(&self.url)?;

        if policy.validate_schedule_window {
            self.schedule.validate()?;
        }

        if let Some(sr) = context.sample_rate_hz {
            validate_sample_rate(sr)?;
        }
        if let Some(bits) = context.pcm_bit_depth {
            let _ = self
                .level_reference
                .headroom_db_relative_to_full_scale(bits)?;
        }

        if self.post_timers.len() > CART_POST_TIMER_COUNT {
            return Err(CartChunkError::TooManyPostTimers {
                count: self.post_timers.len(),
                maximum: CART_POST_TIMER_COUNT,
            });
        }

        let mut seen_usages = BTreeSet::new();
        let mut usage_map = BTreeMap::new();
        for (slot, timer) in self.post_timers.iter().enumerate() {
            let raw = timer.usage.to_fourcc();
            let _ = PostTimerUsage::from_fourcc(raw, slot)?;
            if policy.reject_duplicate_timers && !seen_usages.insert(timer.usage) {
                return Err(CartChunkError::DuplicateTimerUsage {
                    usage: timer.usage.canonical_code(),
                });
            }
            if let Some(total_samples) = context.total_audio_samples {
                if u64::from(timer.sample_offset) > total_samples {
                    return Err(CartChunkError::TimerSampleOutOfRange {
                        usage: timer.usage.canonical_code(),
                        sample_offset: timer.sample_offset,
                        total_samples,
                    });
                }
            }
            usage_map.entry(timer.usage).or_insert(timer.sample_offset);
        }

        validate_paired_timer_bounds(&usage_map)?;
        let _ = self.tag_text.to_crlf_bytes(policy.max_tag_text_bytes)?;
        Ok(())
    }
}

pub fn encode_cart_payload(
    chunk: &CartChunk,
    policy: CartEncodePolicy,
    context: CartValidationContext,
) -> Result<Vec<u8>, CartChunkError> {
    chunk.validate(policy, context)?;
    let tag_bytes = chunk.tag_text.to_crlf_bytes(policy.max_tag_text_bytes)?;
    let mut buf = vec![0u8; CART_FIXED_HEADER_BYTES + tag_bytes.len()];

    buf[0..4].copy_from_slice(&chunk.version.to_bytes());
    write_fixed_string(&mut buf[4..68], &chunk.title, policy.padding_byte);
    write_fixed_string(&mut buf[68..132], &chunk.artist, policy.padding_byte);
    write_fixed_string(&mut buf[132..196], &chunk.cut_id, policy.padding_byte);
    write_fixed_string(&mut buf[196..260], &chunk.client_id, policy.padding_byte);
    write_fixed_string(
        &mut buf[260..324],
        chunk.category.as_code(),
        policy.padding_byte,
    );
    write_fixed_string(
        &mut buf[324..388],
        &chunk.classification,
        policy.padding_byte,
    );
    write_fixed_string(&mut buf[388..452], &chunk.out_cue, policy.padding_byte);

    let start_date_str = chunk
        .schedule
        .start_date
        .map(CartDate::to_canonical_string)
        .unwrap_or_default();
    let start_time_str = chunk
        .schedule
        .start_time
        .map(CartTime::to_canonical_string)
        .unwrap_or_default();
    let end_date_str = chunk
        .schedule
        .end_date
        .map(CartDate::to_canonical_string)
        .unwrap_or_default();
    let end_time_str = chunk
        .schedule
        .end_time
        .map(CartTime::to_canonical_string)
        .unwrap_or_default();

    write_fixed_string(&mut buf[452..462], &start_date_str, policy.padding_byte);
    write_fixed_string(&mut buf[462..470], &start_time_str, policy.padding_byte);
    write_fixed_string(&mut buf[470..480], &end_date_str, policy.padding_byte);
    write_fixed_string(&mut buf[480..488], &end_time_str, policy.padding_byte);

    write_fixed_string(
        &mut buf[488..552],
        &chunk.producer_app_id,
        policy.padding_byte,
    );
    write_fixed_string(
        &mut buf[552..616],
        &chunk.producer_app_version,
        policy.padding_byte,
    );
    write_fixed_string(&mut buf[616..680], &chunk.user_def, policy.padding_byte);

    buf[680..684].copy_from_slice(&chunk.level_reference.raw_value.to_le_bytes());

    for (idx, timer) in chunk.post_timers.iter().enumerate() {
        let base = 684 + idx * CART_POST_TIMER_ENTRY_BYTES;
        buf[base..base + 4].copy_from_slice(&timer.usage.to_fourcc());
        buf[base + 4..base + 8].copy_from_slice(&timer.sample_offset.to_le_bytes());
    }

    write_fixed_string(&mut buf[1024..2048], &chunk.url, policy.padding_byte);
    if !tag_bytes.is_empty() {
        buf[CART_FIXED_HEADER_BYTES..].copy_from_slice(&tag_bytes);
    }
    Ok(buf)
}

pub fn decode_cart_payload(
    payload: &[u8],
    policy: CartDecodePolicy,
    context: CartValidationContext,
) -> Result<CartChunk, CartChunkError> {
    if payload.len() < CART_FIXED_HEADER_BYTES {
        return Err(CartChunkError::ChunkTooShort {
            actual: payload.len(),
            minimum: CART_FIXED_HEADER_BYTES,
        });
    }
    let max_total = CART_FIXED_HEADER_BYTES.saturating_add(policy.max_tag_text_bytes);
    if payload.len() > max_total {
        return Err(CartChunkError::ChunkSizeExceedsLimit {
            actual: payload.len(),
            maximum: max_total,
        });
    }

    let strict = policy.mode == CartDecodeMode::Strict;
    let version = CartVersion::parse_bytes(&payload[0..4])?;
    let title = read_fixed_string(&payload[4..68], CartTextField::Title, strict)?;
    let artist = read_fixed_string(&payload[68..132], CartTextField::Artist, strict)?;
    let cut_id = read_fixed_string(&payload[132..196], CartTextField::CutId, strict)?;
    let client_id = read_fixed_string(&payload[196..260], CartTextField::ClientId, strict)?;
    let category_raw = read_fixed_string(&payload[260..324], CartTextField::Category, strict)?;
    let classification =
        read_fixed_string(&payload[324..388], CartTextField::Classification, strict)?;
    let out_cue = read_fixed_string(&payload[388..452], CartTextField::OutCue, strict)?;

    let start_date_raw = read_fixed_datetime_ascii(&payload[452..462]);
    let start_time_raw = read_fixed_datetime_ascii(&payload[462..470]);
    let end_date_raw = read_fixed_datetime_ascii(&payload[470..480]);
    let end_time_raw = read_fixed_datetime_ascii(&payload[480..488]);

    let start_date = CartDate::parse_str(&start_date_raw, CartDateField::StartDate, !strict)?;
    let start_time = CartTime::parse_str(&start_time_raw, CartTimeField::StartTime)?;
    let end_date = CartDate::parse_str(&end_date_raw, CartDateField::EndDate, !strict)?;
    let end_time = CartTime::parse_str(&end_time_raw, CartTimeField::EndTime)?;

    let schedule = BroadcastScheduleWindow {
        start_date,
        start_time,
        end_date,
        end_time,
    };
    if policy.validate_schedule_window {
        schedule.validate()?;
    }

    let producer_app_id =
        read_fixed_string(&payload[488..552], CartTextField::ProducerAppId, strict)?;
    let producer_app_version = read_fixed_string(
        &payload[552..616],
        CartTextField::ProducerAppVersion,
        strict,
    )?;
    let user_def = read_fixed_string(&payload[616..680], CartTextField::UserDef, strict)?;

    let level_ref_raw =
        u32::from_le_bytes([payload[680], payload[681], payload[682], payload[683]]);
    let level_reference = LevelReference::new(level_ref_raw);
    if let Some(bits) = context.pcm_bit_depth {
        let _ = level_reference.headroom_db_relative_to_full_scale(bits)?;
    }

    let mut post_timers = Vec::new();
    let mut seen_usages = BTreeSet::new();
    let mut usage_map = BTreeMap::new();
    for slot in 0..CART_POST_TIMER_COUNT {
        let base = 684 + slot * CART_POST_TIMER_ENTRY_BYTES;
        let fourcc = [
            payload[base],
            payload[base + 1],
            payload[base + 2],
            payload[base + 3],
        ];
        let sample_offset = u32::from_le_bytes([
            payload[base + 4],
            payload[base + 5],
            payload[base + 6],
            payload[base + 7],
        ]);
        if let Some(usage) = PostTimerUsage::from_fourcc(fourcc, slot)? {
            if policy.reject_duplicate_timers && !seen_usages.insert(usage) {
                return Err(CartChunkError::DuplicateTimerUsage {
                    usage: usage.canonical_code(),
                });
            }
            if let Some(total_samples) = context.total_audio_samples {
                if u64::from(sample_offset) > total_samples {
                    return Err(CartChunkError::TimerSampleOutOfRange {
                        usage: usage.canonical_code(),
                        sample_offset,
                        total_samples,
                    });
                }
            }
            usage_map.entry(usage).or_insert(sample_offset);
            post_timers.push(CartPostTimer::new(usage, sample_offset));
        }
    }
    if strict {
        validate_paired_timer_bounds(&usage_map)?;
    }

    let reserved_non_zero_count = payload[748..1024].iter().filter(|&&b| b != 0).count();
    if strict && reserved_non_zero_count > 0 {
        return Err(CartChunkError::NonZeroReservedBytes {
            non_zero_count: reserved_non_zero_count,
        });
    }

    let url = read_fixed_string(&payload[1024..2048], CartTextField::Url, strict)?;
    if strict {
        validate_url_syntax(&url)?;
    }

    let tag_text = CartTagText::parse_bytes(
        &payload[CART_FIXED_HEADER_BYTES..],
        strict,
        policy.max_tag_text_bytes,
    )?;

    Ok(CartChunk {
        version,
        title,
        artist,
        cut_id,
        client_id,
        category: CartCategory::parse_str(&category_raw),
        classification,
        out_cue,
        schedule,
        producer_app_id,
        producer_app_version,
        user_def,
        level_reference,
        post_timers,
        url,
        tag_text,
        reserved_non_zero_count,
    })
}

pub fn encode_riff_cart_chunk(
    chunk: &CartChunk,
    policy: CartEncodePolicy,
    context: CartValidationContext,
) -> Result<Vec<u8>, CartChunkError> {
    let payload = encode_cart_payload(chunk, policy, context)?;
    let declared_size =
        u32::try_from(payload.len()).map_err(|_| CartChunkError::ChunkSizeExceedsLimit {
            actual: payload.len(),
            maximum: u32::MAX as usize,
        })?;
    let pad = usize::from(policy.include_even_pad_byte && (payload.len() % 2 == 1));
    let mut out = Vec::with_capacity(RIFF_CHUNK_HEADER_BYTES + payload.len() + pad);
    out.extend_from_slice(b"cart");
    out.extend_from_slice(&declared_size.to_le_bytes());
    out.extend_from_slice(&payload);
    if pad == 1 {
        out.push(0x00);
    }
    Ok(out)
}

pub fn decode_riff_cart_chunk(
    bytes: &[u8],
    policy: CartDecodePolicy,
    context: CartValidationContext,
) -> Result<CartChunk, CartChunkError> {
    if bytes.len() < RIFF_CHUNK_HEADER_BYTES {
        return Err(CartChunkError::ChunkTooShort {
            actual: bytes.len(),
            minimum: RIFF_CHUNK_HEADER_BYTES,
        });
    }
    let fourcc = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if fourcc != *b"cart" {
        return Err(CartChunkError::InvalidFourCc {
            expected: *b"cart",
            actual: fourcc,
        });
    }
    let declared = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let body = &bytes[RIFF_CHUNK_HEADER_BYTES..];
    let expected_with_pad = declared + (declared % 2);
    if body.len() != declared && body.len() != expected_with_pad {
        return Err(CartChunkError::RiffChunkSizeMismatch {
            declared,
            actual: body.len(),
        });
    }
    decode_cart_payload(&body[..declared], policy, context)
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RiffChunkSpan {
    pub fourcc: [u8; 4],
    pub offset: usize,
    pub payload_size: usize,
    pub padded_total_size: usize,
}

pub fn scan_wav_riff_chunks(wav_bytes: &[u8]) -> Result<Vec<RiffChunkSpan>, CartChunkError> {
    if wav_bytes.len() < RIFF_HEADER_BYTES {
        return Err(CartChunkError::RiffContainerInvalid {
            reason: String::from("文件长度不足 12 字节，无法构成合法 RIFF WAVE 头"),
        });
    }
    if &wav_bytes[0..4] != b"RIFF" {
        return Err(CartChunkError::RiffContainerInvalid {
            reason: String::from("缺少 RIFF 魔数头标识"),
        });
    }
    if &wav_bytes[8..12] != b"WAVE" {
        return Err(CartChunkError::RiffContainerInvalid {
            reason: String::from("RIFF 表单类型不是 WAVE"),
        });
    }
    let riff_declared =
        u32::from_le_bytes([wav_bytes[4], wav_bytes[5], wav_bytes[6], wav_bytes[7]]) as usize;
    let available_after_header = wav_bytes.len() - RIFF_CHUNK_HEADER_BYTES;
    if riff_declared > available_after_header {
        return Err(CartChunkError::RiffContainerInvalid {
            reason: format!(
                "RIFF 声明总长度 {} 字节超出文件实际可用长度 {} 字节",
                riff_declared, available_after_header
            ),
        });
    }

    let limit = RIFF_CHUNK_HEADER_BYTES + riff_declared;
    let mut cursor = RIFF_HEADER_BYTES;
    let mut spans = Vec::new();
    while cursor < limit {
        if cursor + RIFF_CHUNK_HEADER_BYTES > limit {
            return Err(CartChunkError::RiffContainerInvalid {
                reason: format!("偏移 {} 处的子块头部被截断", cursor),
            });
        }
        let fourcc = [
            wav_bytes[cursor],
            wav_bytes[cursor + 1],
            wav_bytes[cursor + 2],
            wav_bytes[cursor + 3],
        ];
        let payload_size = u32::from_le_bytes([
            wav_bytes[cursor + 4],
            wav_bytes[cursor + 5],
            wav_bytes[cursor + 6],
            wav_bytes[cursor + 7],
        ]) as usize;
        let padded_payload = payload_size + (payload_size % 2);
        let padded_total_size = RIFF_CHUNK_HEADER_BYTES
            .checked_add(padded_payload)
            .ok_or_else(|| CartChunkError::RiffContainerInvalid {
                reason: String::from("子块总长度发生算术溢出"),
            })?;
        let end = cursor.checked_add(padded_total_size).ok_or_else(|| {
            CartChunkError::RiffContainerInvalid {
                reason: String::from("子块结束偏移发生算术溢出"),
            }
        })?;
        if end > limit {
            if cursor + RIFF_CHUNK_HEADER_BYTES + payload_size == limit {
                spans.push(RiffChunkSpan {
                    fourcc,
                    offset: cursor,
                    payload_size,
                    padded_total_size: RIFF_CHUNK_HEADER_BYTES + payload_size,
                });
                break;
            }
            return Err(CartChunkError::RiffContainerInvalid {
                reason: format!("偏移 {} 处的子块负载超出 RIFF 边界", cursor),
            });
        }
        spans.push(RiffChunkSpan {
            fourcc,
            offset: cursor,
            payload_size,
            padded_total_size,
        });
        cursor = end;
    }
    Ok(spans)
}

pub fn extract_cart_from_wav(
    wav_bytes: &[u8],
    policy: CartDecodePolicy,
    context: CartValidationContext,
) -> Result<CartChunk, CartChunkError> {
    let spans = scan_wav_riff_chunks(wav_bytes)?;
    for span in spans {
        if span.fourcc == *b"cart" {
            let start = span.offset + RIFF_CHUNK_HEADER_BYTES;
            let end = start + span.payload_size;
            return decode_cart_payload(&wav_bytes[start..end], policy, context);
        }
    }
    Err(CartChunkError::CartChunkNotFound)
}

pub fn upsert_cart_in_wav(
    wav_bytes: &[u8],
    chunk: &CartChunk,
    policy: CartEncodePolicy,
    context: CartValidationContext,
) -> Result<Vec<u8>, CartChunkError> {
    let spans = scan_wav_riff_chunks(wav_bytes)?;
    let encoded_chunk = encode_riff_cart_chunk(chunk, policy, context)?;
    let mut out = Vec::with_capacity(wav_bytes.len() + encoded_chunk.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(b"WAVE");

    let mut replaced = false;
    for span in spans {
        if span.fourcc == *b"cart" {
            if !replaced {
                out.extend_from_slice(&encoded_chunk);
                replaced = true;
            }
        } else {
            let slice = &wav_bytes[span.offset..span.offset + span.padded_total_size];
            out.extend_from_slice(slice);
            if slice.len() % 2 == 1 {
                out.push(0x00);
            }
        }
    }
    if !replaced {
        out.extend_from_slice(&encoded_chunk);
    }

    let new_riff_size = u32::try_from(out.len() - RIFF_CHUNK_HEADER_BYTES).map_err(|_| {
        CartChunkError::RiffContainerInvalid {
            reason: String::from("更新后的 RIFF WAVE 容器超过 4GiB 规范上限"),
        }
    })?;
    out[4..8].copy_from_slice(&new_riff_size.to_le_bytes());
    Ok(out)
}

pub fn strip_cart_from_wav(wav_bytes: &[u8]) -> Result<(Vec<u8>, usize), CartChunkError> {
    let spans = scan_wav_riff_chunks(wav_bytes)?;
    let mut out = Vec::with_capacity(wav_bytes.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(b"WAVE");

    let mut removed_count = 0usize;
    for span in spans {
        if span.fourcc == *b"cart" {
            removed_count += 1;
        } else {
            let slice = &wav_bytes[span.offset..span.offset + span.padded_total_size];
            out.extend_from_slice(slice);
            if slice.len() % 2 == 1 {
                out.push(0x00);
            }
        }
    }
    let new_riff_size = u32::try_from(out.len() - RIFF_CHUNK_HEADER_BYTES).map_err(|_| {
        CartChunkError::RiffContainerInvalid {
            reason: String::from("剥离后的 RIFF WAVE 容器大小溢出"),
        }
    })?;
    out[4..8].copy_from_slice(&new_riff_size.to_le_bytes());
    Ok((out, removed_count))
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CartCueMarker {
    pub usage: PostTimerUsage,
    pub sample_offset: u32,
    pub time_ms: u64,
    pub label_zh: &'static str,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CartCueSpan {
    pub kind_zh: &'static str,
    pub start_usage: PostTimerUsage,
    pub end_usage: PostTimerUsage,
    pub start_sample: u32,
    pub end_sample: u32,
    pub duration_samples: u32,
    pub duration_ms: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CartTimelineProjection {
    pub sample_rate_hz: u32,
    pub markers: Vec<CartCueMarker>,
    pub spans: Vec<CartCueSpan>,
    pub has_segue_cue: bool,
    pub has_intro_cue: bool,
}

pub fn project_cart_timeline(
    chunk: &CartChunk,
    sample_rate_hz: u32,
) -> Result<CartTimelineProjection, CartChunkError> {
    validate_sample_rate(sample_rate_hz)?;
    let mut ordered: BTreeMap<(u32, PostTimerUsage), CartPostTimer> = BTreeMap::new();
    let mut by_usage: BTreeMap<PostTimerUsage, u32> = BTreeMap::new();

    for &timer in &chunk.post_timers {
        ordered.insert((timer.sample_offset, timer.usage), timer);
        by_usage.entry(timer.usage).or_insert(timer.sample_offset);
    }
    validate_paired_timer_bounds(&by_usage)?;

    let mut markers = Vec::with_capacity(ordered.len());
    for timer in ordered.values() {
        markers.push(CartCueMarker {
            usage: timer.usage,
            sample_offset: timer.sample_offset,
            time_ms: timer.to_milliseconds(sample_rate_hz)?,
            label_zh: timer.usage.label_zh(),
        });
    }

    let pairs = [
        (
            "音频有效区间",
            PostTimerUsage::AudStart,
            PostTimerUsage::AudEnd,
        ),
        (
            "前奏渐变区间",
            PostTimerUsage::IntStart,
            PostTimerUsage::IntEnd,
        ),
        (
            "节目衔接区间",
            PostTimerUsage::SegStart,
            PostTimerUsage::SegEnd,
        ),
        (
            "高潮试听区间",
            PostTimerUsage::HookStart,
            PostTimerUsage::HookEnd,
        ),
    ];

    let mut spans = Vec::new();
    for (kind_zh, start_u, end_u) in pairs {
        if let (Some(&s), Some(&e)) = (by_usage.get(&start_u), by_usage.get(&end_u)) {
            let duration_samples = e - s;
            let duration_ms =
                (u128::from(duration_samples) * 1000 / u128::from(sample_rate_hz)) as u64;
            spans.push(CartCueSpan {
                kind_zh,
                start_usage: start_u,
                end_usage: end_u,
                start_sample: s,
                end_sample: e,
                duration_samples,
                duration_ms,
            });
        }
    }

    let has_segue_cue = by_usage.contains_key(&PostTimerUsage::Seg)
        || by_usage.contains_key(&PostTimerUsage::SegStart);
    let has_intro_cue = by_usage.contains_key(&PostTimerUsage::Int)
        || by_usage.contains_key(&PostTimerUsage::IntStart);

    Ok(CartTimelineProjection {
        sample_rate_hz,
        markers,
        spans,
        has_segue_cue,
        has_intro_cue,
    })
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CartAuditManifest {
    pub schema_id: String,
    pub version_code: String,
    pub cut_id: String,
    pub title: String,
    pub category_code: String,
    pub category_label_zh: String,
    pub active_timer_count: usize,
    pub tag_kv_count: usize,
    pub tag_extra_line_count: usize,
    pub encoded_payload_bytes: usize,
    pub reserved_non_zero_count: usize,
    pub schedule_open_ended: bool,
    pub fingerprint_fnv1a64: u64,
}

pub fn export_cart_audit_manifest(
    chunk: &CartChunk,
    policy: CartEncodePolicy,
    context: CartValidationContext,
) -> Result<CartAuditManifest, CartChunkError> {
    let payload = encode_cart_payload(chunk, policy, context)?;
    let fingerprint = fnv1a_64(&payload);
    Ok(CartAuditManifest {
        schema_id: cart_spec_schema_id().to_owned(),
        version_code: chunk.version.to_canonical_string(),
        cut_id: chunk.cut_id.clone(),
        title: chunk.title.clone(),
        category_code: chunk.category.as_code().to_owned(),
        category_label_zh: chunk.category.label_zh().to_owned(),
        active_timer_count: chunk.post_timers.len(),
        tag_kv_count: chunk.tag_text.key_values.len(),
        tag_extra_line_count: chunk.tag_text.extra_lines.len(),
        encoded_payload_bytes: payload.len(),
        reserved_non_zero_count: chunk.reserved_non_zero_count,
        schedule_open_ended: chunk.schedule.is_open_ended(),
        fingerprint_fnv1a64: fingerprint,
    })
}

pub fn verify_cart_audit_manifest(
    chunk: &CartChunk,
    manifest: &CartAuditManifest,
    policy: CartEncodePolicy,
    context: CartValidationContext,
) -> Result<(), CartChunkError> {
    let recomputed = export_cart_audit_manifest(chunk, policy, context)?;
    if recomputed.fingerprint_fnv1a64 != manifest.fingerprint_fnv1a64 {
        return Err(CartChunkError::ManifestIntegrityMismatch {
            expected: manifest.fingerprint_fnv1a64,
            actual: recomputed.fingerprint_fnv1a64,
        });
    }
    Ok(())
}

pub fn build_minimal_wav_container(
    sample_rate_hz: u32,
    channels: u16,
    bit_depth: u16,
    pcm_data: &[u8],
) -> Result<Vec<u8>, CartChunkError> {
    validate_sample_rate(sample_rate_hz)?;
    let _ = LevelReference::from_pcm_bit_depth(bit_depth)?;
    if channels == 0 || channels > 64 {
        return Err(CartChunkError::RiffContainerInvalid {
            reason: format!("声道数 {} 非法，必须在 1..=64 范围内", channels),
        });
    }
    let block_align = channels.checked_mul(bit_depth / 8).ok_or_else(|| {
        CartChunkError::RiffContainerInvalid {
            reason: String::from("块对齐字节数计算溢出"),
        }
    })?;
    let byte_rate = sample_rate_hz
        .checked_mul(u32::from(block_align))
        .ok_or_else(|| CartChunkError::RiffContainerInvalid {
            reason: String::from("字节率计算溢出"),
        })?;
    let data_len =
        u32::try_from(pcm_data.len()).map_err(|_| CartChunkError::RiffContainerInvalid {
            reason: String::from("PCM 音频数据超出 4GiB RIFF 限制"),
        })?;
    let data_pad = pcm_data.len() % 2;

    let mut out = Vec::with_capacity(RIFF_HEADER_BYTES + 24 + 8 + pcm_data.len() + data_pad);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(b"WAVE");

    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate_hz.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bit_depth.to_le_bytes());

    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm_data);
    if data_pad == 1 {
        out.push(0x00);
    }

    let riff_size = (out.len() - RIFF_CHUNK_HEADER_BYTES) as u32;
    out[4..8].copy_from_slice(&riff_size.to_le_bytes());
    Ok(out)
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), CartChunkError> {
    if sample_rate_hz == 0 || sample_rate_hz > 768_000 {
        return Err(CartChunkError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_text_field(
    field: CartTextField,
    value: &str,
    require_ascii: bool,
) -> Result<(), CartChunkError> {
    let bytes = value.as_bytes();
    let limit = field.byte_limit();
    if bytes.len() > limit {
        return Err(CartChunkError::FieldExceedsByteLimit {
            field,
            actual: bytes.len(),
            limit,
        });
    }
    for (offset, &b) in bytes.iter().enumerate() {
        if b == 0x00 || b == b'\r' || b == b'\n' {
            return Err(CartChunkError::FieldContainsForbiddenByte {
                field,
                byte: b,
                offset,
            });
        }
        if require_ascii && !b.is_ascii() {
            return Err(CartChunkError::FieldContainsNonAscii { field, offset });
        }
    }
    Ok(())
}

fn validate_url_syntax(url: &str) -> Result<(), CartChunkError> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if trimmed.bytes().any(|b| b.is_ascii_whitespace()) {
        return Err(CartChunkError::InvalidUrlFormat {
            reason: String::from("地址中禁止包含空白字符"),
        });
    }
    let Some((scheme, rest)) = trimmed.split_once(':') else {
        return Err(CartChunkError::InvalidUrlFormat {
            reason: String::from("缺少合法协议前缀（如 http、https 或 urn）"),
        });
    };
    if scheme.is_empty()
        || !scheme.as_bytes()[0].is_ascii_alphabetic()
        || !scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.')
    {
        return Err(CartChunkError::InvalidUrlFormat {
            reason: String::from("协议前缀包含非法字符"),
        });
    }
    if rest.is_empty() {
        return Err(CartChunkError::InvalidUrlFormat {
            reason: String::from("协议前缀后缺少目标路径内容"),
        });
    }
    Ok(())
}

fn validate_paired_timer_bounds(
    usage_map: &BTreeMap<PostTimerUsage, u32>,
) -> Result<(), CartChunkError> {
    let pairs = [
        (PostTimerUsage::AudStart, PostTimerUsage::AudEnd),
        (PostTimerUsage::IntStart, PostTimerUsage::IntEnd),
        (PostTimerUsage::SegStart, PostTimerUsage::SegEnd),
        (PostTimerUsage::HookStart, PostTimerUsage::HookEnd),
    ];
    for (start_u, end_u) in pairs {
        if let (Some(&s), Some(&e)) = (usage_map.get(&start_u), usage_map.get(&end_u)) {
            if s > e {
                return Err(CartChunkError::TimerPairInverted {
                    start_usage: start_u.canonical_code(),
                    start_sample: s,
                    end_usage: end_u.canonical_code(),
                    end_sample: e,
                });
            }
        }
    }
    Ok(())
}

fn write_fixed_string(dst: &mut [u8], value: &str, padding_byte: u8) {
    dst.fill(padding_byte);
    let src = value.as_bytes();
    let copy_len = src.len().min(dst.len());
    dst[..copy_len].copy_from_slice(&src[..copy_len]);
}

fn read_fixed_string(
    src: &[u8],
    field: CartTextField,
    strict: bool,
) -> Result<String, CartChunkError> {
    let nul_pos = src.iter().position(|&b| b == 0).unwrap_or(src.len());
    let mut trimmed = &src[..nul_pos];
    while let Some(&last) = trimmed.last() {
        if last == b' ' {
            trimmed = &trimmed[..trimmed.len() - 1];
        } else {
            break;
        }
    }
    for (offset, &b) in trimmed.iter().enumerate() {
        if b == b'\r' || b == b'\n' {
            return Err(CartChunkError::FieldContainsForbiddenByte {
                field,
                byte: b,
                offset,
            });
        }
        if strict && !b.is_ascii() {
            return Err(CartChunkError::FieldContainsNonAscii { field, offset });
        }
    }
    Ok(String::from_utf8_lossy(trimmed).into_owned())
}

fn read_fixed_datetime_ascii(src: &[u8]) -> String {
    let nul_pos = src.iter().position(|&b| b == 0).unwrap_or(src.len());
    String::from_utf8_lossy(&src[..nul_pos]).trim().to_owned()
}

fn is_leap_year(year: u16) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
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

fn parse_ascii_u16(bytes: &[u8]) -> Option<u16> {
    let mut acc: u16 = 0;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add(u16::from(b - b'0'))?;
    }
    Some(acc)
}

fn parse_ascii_u8(bytes: &[u8]) -> Option<u8> {
    let mut acc: u8 = 0;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add(b - b'0')?;
    }
    Some(acc)
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
