use std::error::Error;
use std::fmt;

const BEXT_FOURCC: [u8; 4] = *b"bext";
const BEXT_FIXED_HEADER_LEN: usize = 602;
const DESC_OFFSET: usize = 0;
const DESC_LEN: usize = 256;
const ORIGINATOR_OFFSET: usize = 256;
const ORIGINATOR_LEN: usize = 32;
const ORIGINATOR_REF_OFFSET: usize = 288;
const ORIGINATOR_REF_LEN: usize = 32;
const ORIG_DATE_OFFSET: usize = 320;
const ORIG_DATE_LEN: usize = 10;
const ORIG_TIME_OFFSET: usize = 330;
const ORIG_TIME_LEN: usize = 8;
const TIME_REF_LOW_OFFSET: usize = 338;
const TIME_REF_HIGH_OFFSET: usize = 342;
const VERSION_OFFSET: usize = 346;
const UMID_OFFSET: usize = 348;
const UMID_LEN: usize = 64;
const LOUDNESS_VALUE_OFFSET: usize = 412;
const LOUDNESS_RANGE_OFFSET: usize = 414;
const MAX_TRUE_PEAK_OFFSET: usize = 416;
const MAX_MOMENTARY_OFFSET: usize = 418;
const MAX_SHORT_TERM_OFFSET: usize = 420;
const RESERVED_OFFSET: usize = 422;
const RESERVED_LEN: usize = 180;
const LOUDNESS_UNDEFINED: i16 = 0x7FFF;
const LOUDNESS_SCALE: f64 = 100.0;
const LOUDNESS_LUFS_MIN_RAW: i16 = -9999;
const LOUDNESS_LUFS_MAX_RAW: i16 = 0;
const LOUDNESS_RANGE_MIN_RAW: i16 = 0;
const LOUDNESS_RANGE_MAX_RAW: i16 = 9999;
const TRUE_PEAK_MIN_RAW: i16 = -9999;
const TRUE_PEAK_MAX_RAW: i16 = 9999;
const MAX_CODING_HISTORY_LEN: usize = 65536;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BextErrorKind {
    InvalidLength,
    InvalidFourCc,
    InvalidChunkPadding,
    InvalidAscii,
    FieldTooLong,
    InvalidDate,
    InvalidTime,
    InvalidSampleRate,
    InvalidVersion,
    VersionFieldViolation,
    InvalidLoudnessRange,
    NonZeroReserved,
    CodingHistoryTooLong,
    ArithmeticOverflow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextError {
    pub kind: BextErrorKind,
    pub message: String,
}

impl BextError {
    fn new(kind: BextErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub fn message_zh(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for BextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for BextError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BextDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl BextDate {
    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, BextError> {
        if !(1..=9999).contains(&year) {
            return Err(BextError::new(
                BextErrorKind::InvalidDate,
                format!("年份超出有效范围（1..=9999）：{year}"),
            ));
        }
        if !(1..=12).contains(&month) {
            return Err(BextError::new(
                BextErrorKind::InvalidDate,
                format!("月份超出有效范围（1..=12）：{month}"),
            ));
        }
        let max_day = days_in_month(year, month);
        if day < 1 || day > max_day {
            return Err(BextError::new(
                BextErrorKind::InvalidDate,
                format!("日期超出当月天数范围（1..={max_day}）：{year:04}-{month:02}-{day:02}"),
            ));
        }
        Ok(Self { year, month, day })
    }

    pub fn parse_ascii(raw: &[u8; ORIG_DATE_LEN]) -> Result<Self, BextError> {
        if raw[4] != b'-' || raw[7] != b'-' {
            return Err(BextError::new(
                BextErrorKind::InvalidDate,
                "起源日期分隔符必须为 YYYY-MM-DD 格式",
            ));
        }
        let year = parse_ascii_digits(&raw[0..4], BextErrorKind::InvalidDate, "年份")? as u16;
        let month = parse_ascii_digits(&raw[5..7], BextErrorKind::InvalidDate, "月份")? as u8;
        let day = parse_ascii_digits(&raw[8..10], BextErrorKind::InvalidDate, "日期")? as u8;
        Self::new(year, month, day)
    }

    pub fn to_ascii_bytes(self) -> [u8; ORIG_DATE_LEN] {
        let mut out = [b'0'; ORIG_DATE_LEN];
        write_decimal_digits(&mut out[0..4], self.year as u32);
        out[4] = b'-';
        write_decimal_digits(&mut out[5..7], self.month as u32);
        out[7] = b'-';
        write_decimal_digits(&mut out[8..10], self.day as u32);
        out
    }

    pub fn format_ascii(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BextTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl BextTime {
    pub fn new(hour: u8, minute: u8, second: u8) -> Result<Self, BextError> {
        if hour > 23 {
            return Err(BextError::new(
                BextErrorKind::InvalidTime,
                format!("小时超出有效范围（0..=23）：{hour}"),
            ));
        }
        if minute > 59 {
            return Err(BextError::new(
                BextErrorKind::InvalidTime,
                format!("分钟超出有效范围（0..=59）：{minute}"),
            ));
        }
        if second > 59 {
            return Err(BextError::new(
                BextErrorKind::InvalidTime,
                format!("秒数超出有效范围（0..=59）：{second}"),
            ));
        }
        Ok(Self {
            hour,
            minute,
            second,
        })
    }

    pub fn parse_ascii(raw: &[u8; ORIG_TIME_LEN]) -> Result<Self, BextError> {
        if raw[2] != b':' || raw[5] != b':' {
            return Err(BextError::new(
                BextErrorKind::InvalidTime,
                "起源时间分隔符必须为 HH:MM:SS 格式",
            ));
        }
        let hour = parse_ascii_digits(&raw[0..2], BextErrorKind::InvalidTime, "小时")? as u8;
        let minute = parse_ascii_digits(&raw[3..5], BextErrorKind::InvalidTime, "分钟")? as u8;
        let second = parse_ascii_digits(&raw[6..8], BextErrorKind::InvalidTime, "秒数")? as u8;
        Self::new(hour, minute, second)
    }

    pub fn to_ascii_bytes(self) -> [u8; ORIG_TIME_LEN] {
        let mut out = [b'0'; ORIG_TIME_LEN];
        write_decimal_digits(&mut out[0..2], self.hour as u32);
        out[2] = b':';
        write_decimal_digits(&mut out[3..5], self.minute as u32);
        out[5] = b':';
        write_decimal_digits(&mut out[6..8], self.second as u32);
        out
    }

    pub fn format_ascii(self) -> String {
        format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }

    pub fn to_seconds_of_day(self) -> u32 {
        (self.hour as u32) * 3600 + (self.minute as u32) * 60 + (self.second as u32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeReference {
    pub low: u32,
    pub high: u32,
}

impl TimeReference {
    pub fn from_u64(samples: u64) -> Self {
        Self {
            low: (samples & 0xFFFF_FFFF) as u32,
            high: (samples >> 32) as u32,
        }
    }

    pub fn to_u64(self) -> u64 {
        ((self.high as u64) << 32) | (self.low as u64)
    }

    pub fn from_seconds(seconds: f64, sample_rate_hz: u32) -> Result<Self, BextError> {
        if sample_rate_hz == 0 {
            return Err(BextError::new(
                BextErrorKind::InvalidSampleRate,
                "采样率必须大于零",
            ));
        }
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(BextError::new(
                BextErrorKind::InvalidTime,
                "时间偏移必须为非负有限数值",
            ));
        }
        let samples_f64 = seconds * (sample_rate_hz as f64);
        if samples_f64 > (u64::MAX as f64) {
            return Err(BextError::new(
                BextErrorKind::ArithmeticOverflow,
                "采样偏移换算结果超出 u64 上限",
            ));
        }
        Ok(Self::from_u64(samples_f64.round() as u64))
    }

    pub fn to_seconds(self, sample_rate_hz: u32) -> Result<f64, BextError> {
        if sample_rate_hz == 0 {
            return Err(BextError::new(
                BextErrorKind::InvalidSampleRate,
                "采样率必须大于零",
            ));
        }
        Ok((self.to_u64() as f64) / (sample_rate_hz as f64))
    }

    pub fn to_millis(self, sample_rate_hz: u32) -> Result<u64, BextError> {
        if sample_rate_hz == 0 {
            return Err(BextError::new(
                BextErrorKind::InvalidSampleRate,
                "采样率必须大于零",
            ));
        }
        let samples = self.to_u64() as u128;
        let scaled = samples
            .checked_mul(1000)
            .ok_or_else(|| BextError::new(BextErrorKind::ArithmeticOverflow, "毫秒换算溢出"))?;
        let sr = sample_rate_hz as u128;
        let millis = (scaled + sr / 2) / sr;
        u64::try_from(millis)
            .map_err(|_| BextError::new(BextErrorKind::ArithmeticOverflow, "毫秒偏移超出 u64 上限"))
    }

    pub fn to_hms_millis_string(self, sample_rate_hz: u32) -> Result<String, BextError> {
        let total_ms = self.to_millis(sample_rate_hz)?;
        let ms = total_ms % 1000;
        let total_sec = total_ms / 1000;
        let sec = total_sec % 60;
        let total_min = total_sec / 60;
        let min = total_min % 60;
        let hours = total_min / 60;
        Ok(format!("{hours:02}:{min:02}:{sec:02}.{ms:03}"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BextVersion {
    V0,
    V1,
    V2,
}

impl BextVersion {
    pub fn from_u16(raw: u16) -> Result<Self, BextError> {
        match raw {
            0 => Ok(Self::V0),
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),
            other => Err(BextError::new(
                BextErrorKind::InvalidVersion,
                format!("不支持的 bext 版本号：{other}（仅支持 0、1、2）"),
            )),
        }
    }

    pub fn to_u16(self) -> u16 {
        match self {
            Self::V0 => 0,
            Self::V1 => 1,
            Self::V2 => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoudnessTriple {
    pub loudness_value: i16,
    pub loudness_range: i16,
    pub max_true_peak_level: i16,
}

impl LoudnessTriple {
    pub fn undefined() -> Self {
        Self {
            loudness_value: LOUDNESS_UNDEFINED,
            loudness_range: LOUDNESS_UNDEFINED,
            max_true_peak_level: LOUDNESS_UNDEFINED,
        }
    }

    pub fn zero() -> Self {
        Self {
            loudness_value: 0,
            loudness_range: 0,
            max_true_peak_level: 0,
        }
    }

    pub fn is_all_zero(self) -> bool {
        self.loudness_value == 0 && self.loudness_range == 0 && self.max_true_peak_level == 0
    }

    pub fn validate(self) -> Result<(), BextError> {
        validate_raw_loudness(
            self.loudness_value,
            LOUDNESS_LUFS_MIN_RAW,
            LOUDNESS_LUFS_MAX_RAW,
            "综合响度（LoudnessValue）",
        )?;
        validate_raw_loudness(
            self.loudness_range,
            LOUDNESS_RANGE_MIN_RAW,
            LOUDNESS_RANGE_MAX_RAW,
            "响度范围（LoudnessRange）",
        )?;
        validate_raw_loudness(
            self.max_true_peak_level,
            TRUE_PEAK_MIN_RAW,
            TRUE_PEAK_MAX_RAW,
            "最大真峰值（MaxTruePeakLevel）",
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BextLoudness {
    pub triple: LoudnessTriple,
    pub max_momentary_loudness: i16,
    pub max_short_term_loudness: i16,
}

impl BextLoudness {
    pub fn zero() -> Self {
        Self {
            triple: LoudnessTriple::zero(),
            max_momentary_loudness: 0,
            max_short_term_loudness: 0,
        }
    }

    pub fn undefined() -> Self {
        Self {
            triple: LoudnessTriple::undefined(),
            max_momentary_loudness: LOUDNESS_UNDEFINED,
            max_short_term_loudness: LOUDNESS_UNDEFINED,
        }
    }

    pub fn is_all_zero(self) -> bool {
        self.triple.is_all_zero()
            && self.max_momentary_loudness == 0
            && self.max_short_term_loudness == 0
    }

    pub fn validate_for_version(self, version: BextVersion) -> Result<(), BextError> {
        match version {
            BextVersion::V0 | BextVersion::V1 => {
                if !self.is_all_zero() {
                    return Err(BextError::new(
                        BextErrorKind::VersionFieldViolation,
                        format!("bext 版本 {} 的响度字段必须全部清零", version.to_u16()),
                    ));
                }
                Ok(())
            }
            BextVersion::V2 => {
                self.triple.validate()?;
                validate_raw_loudness(
                    self.max_momentary_loudness,
                    LOUDNESS_LUFS_MIN_RAW,
                    LOUDNESS_LUFS_MAX_RAW,
                    "最大瞬时响度（MaxMomentaryLoudness）",
                )?;
                validate_raw_loudness(
                    self.max_short_term_loudness,
                    LOUDNESS_LUFS_MIN_RAW,
                    LOUDNESS_LUFS_MAX_RAW,
                    "最大短时响度（MaxShortTermLoudness）",
                )?;
                Ok(())
            }
        }
    }
}

pub fn loudness_raw_to_units(raw: i16) -> Option<f64> {
    if raw == LOUDNESS_UNDEFINED {
        return None;
    }
    Some((raw as f64) / LOUDNESS_SCALE)
}

pub fn loudness_units_to_raw(
    value: Option<f64>,
    min_raw: i16,
    max_raw: i16,
) -> Result<i16, BextError> {
    let Some(v) = value else {
        return Ok(LOUDNESS_UNDEFINED);
    };
    if !v.is_finite() {
        return Err(BextError::new(
            BextErrorKind::InvalidLoudnessRange,
            "响度数值必须为有限浮点数",
        ));
    }
    let scaled = (v * LOUDNESS_SCALE).round();
    if scaled < (i16::MIN as f64) || scaled > (i16::MAX as f64) {
        return Err(BextError::new(
            BextErrorKind::InvalidLoudnessRange,
            format!("响度定点数换算超出 i16 范围：{v}"),
        ));
    }
    let raw = scaled as i16;
    if raw == LOUDNESS_UNDEFINED || raw < min_raw || raw > max_raw {
        return Err(BextError::new(
            BextErrorKind::InvalidLoudnessRange,
            format!("响度定点数 {raw} 超出允许范围（{min_raw}..={max_raw}）"),
        ));
    }
    Ok(raw)
}

pub fn lufs_to_raw(lufs: Option<f64>) -> Result<i16, BextError> {
    loudness_units_to_raw(lufs, LOUDNESS_LUFS_MIN_RAW, LOUDNESS_LUFS_MAX_RAW)
}

pub fn lu_range_to_raw(lu: Option<f64>) -> Result<i16, BextError> {
    loudness_units_to_raw(lu, LOUDNESS_RANGE_MIN_RAW, LOUDNESS_RANGE_MAX_RAW)
}

pub fn true_peak_db_to_raw(db: Option<f64>) -> Result<i16, BextError> {
    loudness_units_to_raw(db, TRUE_PEAK_MIN_RAW, TRUE_PEAK_MAX_RAW)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextHeader {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: BextDate,
    pub origination_time: BextTime,
    pub time_reference: TimeReference,
    pub version: BextVersion,
    pub umid: [u8; UMID_LEN],
    pub loudness: BextLoudness,
    pub coding_history: String,
}

impl BextHeader {
    pub fn encode_payload(&self) -> Result<Vec<u8>, BextError> {
        self.validate()?;
        let history_bytes = self.coding_history.as_bytes();
        let mut out = vec![0u8; BEXT_FIXED_HEADER_LEN + history_bytes.len()];
        write_ascii_slot(
            &mut out[DESC_OFFSET..DESC_OFFSET + DESC_LEN],
            &self.description,
            "Description",
        )?;
        write_ascii_slot(
            &mut out[ORIGINATOR_OFFSET..ORIGINATOR_OFFSET + ORIGINATOR_LEN],
            &self.originator,
            "Originator",
        )?;
        write_ascii_slot(
            &mut out[ORIGINATOR_REF_OFFSET..ORIGINATOR_REF_OFFSET + ORIGINATOR_REF_LEN],
            &self.originator_reference,
            "OriginatorReference",
        )?;
        let date_bytes = self.origination_date.to_ascii_bytes();
        out[ORIG_DATE_OFFSET..ORIG_DATE_OFFSET + ORIG_DATE_LEN].copy_from_slice(&date_bytes);
        let time_bytes = self.origination_time.to_ascii_bytes();
        out[ORIG_TIME_OFFSET..ORIG_TIME_OFFSET + ORIG_TIME_LEN].copy_from_slice(&time_bytes);
        out[TIME_REF_LOW_OFFSET..TIME_REF_LOW_OFFSET + 4]
            .copy_from_slice(&self.time_reference.low.to_le_bytes());
        out[TIME_REF_HIGH_OFFSET..TIME_REF_HIGH_OFFSET + 4]
            .copy_from_slice(&self.time_reference.high.to_le_bytes());
        out[VERSION_OFFSET..VERSION_OFFSET + 2]
            .copy_from_slice(&self.version.to_u16().to_le_bytes());
        out[UMID_OFFSET..UMID_OFFSET + UMID_LEN].copy_from_slice(&self.umid);
        out[LOUDNESS_VALUE_OFFSET..LOUDNESS_VALUE_OFFSET + 2]
            .copy_from_slice(&self.loudness.triple.loudness_value.to_le_bytes());
        out[LOUDNESS_RANGE_OFFSET..LOUDNESS_RANGE_OFFSET + 2]
            .copy_from_slice(&self.loudness.triple.loudness_range.to_le_bytes());
        out[MAX_TRUE_PEAK_OFFSET..MAX_TRUE_PEAK_OFFSET + 2]
            .copy_from_slice(&self.loudness.triple.max_true_peak_level.to_le_bytes());
        out[MAX_MOMENTARY_OFFSET..MAX_MOMENTARY_OFFSET + 2]
            .copy_from_slice(&self.loudness.max_momentary_loudness.to_le_bytes());
        out[MAX_SHORT_TERM_OFFSET..MAX_SHORT_TERM_OFFSET + 2]
            .copy_from_slice(&self.loudness.max_short_term_loudness.to_le_bytes());
        out[BEXT_FIXED_HEADER_LEN..].copy_from_slice(history_bytes);
        Ok(out)
    }

    pub fn decode_payload(payload: &[u8]) -> Result<Self, BextError> {
        if payload.len() < BEXT_FIXED_HEADER_LEN {
            return Err(BextError::new(
                BextErrorKind::InvalidLength,
                format!(
                    "bext 载荷长度不足：需要至少 {BEXT_FIXED_HEADER_LEN} 字节，实际 {} 字节",
                    payload.len()
                ),
            ));
        }
        let reserved = &payload[RESERVED_OFFSET..RESERVED_OFFSET + RESERVED_LEN];
        if reserved.iter().any(|&b| b != 0) {
            return Err(BextError::new(
                BextErrorKind::NonZeroReserved,
                "bext 保留区（180 字节）必须全部清零",
            ));
        }
        let description =
            read_trimmed_ascii(&payload[DESC_OFFSET..DESC_OFFSET + DESC_LEN], "Description")?;
        let originator = read_trimmed_ascii(
            &payload[ORIGINATOR_OFFSET..ORIGINATOR_OFFSET + ORIGINATOR_LEN],
            "Originator",
        )?;
        let originator_reference = read_trimmed_ascii(
            &payload[ORIGINATOR_REF_OFFSET..ORIGINATOR_REF_OFFSET + ORIGINATOR_REF_LEN],
            "OriginatorReference",
        )?;
        let date_raw: [u8; ORIG_DATE_LEN] =
            copy_fixed_array(&payload[ORIG_DATE_OFFSET..ORIG_DATE_OFFSET + ORIG_DATE_LEN])?;
        let time_raw: [u8; ORIG_TIME_LEN] =
            copy_fixed_array(&payload[ORIG_TIME_OFFSET..ORIG_TIME_OFFSET + ORIG_TIME_LEN])?;
        let origination_date = BextDate::parse_ascii(&date_raw)?;
        let origination_time = BextTime::parse_ascii(&time_raw)?;
        let low = read_u32_le(&payload[TIME_REF_LOW_OFFSET..TIME_REF_LOW_OFFSET + 4])?;
        let high = read_u32_le(&payload[TIME_REF_HIGH_OFFSET..TIME_REF_HIGH_OFFSET + 4])?;
        let version =
            BextVersion::from_u16(read_u16_le(&payload[VERSION_OFFSET..VERSION_OFFSET + 2])?)?;
        let umid: [u8; UMID_LEN] = copy_fixed_array(&payload[UMID_OFFSET..UMID_OFFSET + UMID_LEN])?;
        let loudness = BextLoudness {
            triple: LoudnessTriple {
                loudness_value: read_i16_le(
                    &payload[LOUDNESS_VALUE_OFFSET..LOUDNESS_VALUE_OFFSET + 2],
                )?,
                loudness_range: read_i16_le(
                    &payload[LOUDNESS_RANGE_OFFSET..LOUDNESS_RANGE_OFFSET + 2],
                )?,
                max_true_peak_level: read_i16_le(
                    &payload[MAX_TRUE_PEAK_OFFSET..MAX_TRUE_PEAK_OFFSET + 2],
                )?,
            },
            max_momentary_loudness: read_i16_le(
                &payload[MAX_MOMENTARY_OFFSET..MAX_MOMENTARY_OFFSET + 2],
            )?,
            max_short_term_loudness: read_i16_le(
                &payload[MAX_SHORT_TERM_OFFSET..MAX_SHORT_TERM_OFFSET + 2],
            )?,
        };
        let coding_history = decode_coding_history(&payload[BEXT_FIXED_HEADER_LEN..])?;
        let header = Self {
            description,
            originator,
            originator_reference,
            origination_date,
            origination_time,
            time_reference: TimeReference { low, high },
            version,
            umid,
            loudness,
            coding_history,
        };
        header.validate()?;
        Ok(header)
    }

    pub fn encode_riff_chunk(&self) -> Result<Vec<u8>, BextError> {
        let payload = self.encode_payload()?;
        let payload_len_u32 = u32::try_from(payload.len()).map_err(|_| {
            BextError::new(
                BextErrorKind::CodingHistoryTooLong,
                "bext 块载荷超出 RIFF u32 长度上限",
            )
        })?;
        let pad_len = payload.len() % 2;
        let mut chunk = Vec::with_capacity(8 + payload.len() + pad_len);
        chunk.extend_from_slice(&BEXT_FOURCC);
        chunk.extend_from_slice(&payload_len_u32.to_le_bytes());
        chunk.extend_from_slice(&payload);
        if pad_len == 1 {
            chunk.push(0);
        }
        Ok(chunk)
    }

    pub fn decode_riff_chunk(chunk: &[u8]) -> Result<Self, BextError> {
        if chunk.len() < 8 {
            return Err(BextError::new(
                BextErrorKind::InvalidLength,
                "RIFF bext 块头长度不足 8 字节",
            ));
        }
        let fourcc = &chunk[0..4];
        if fourcc != BEXT_FOURCC {
            return Err(BextError::new(
                BextErrorKind::InvalidFourCc,
                "RIFF 块标识必须为 bext",
            ));
        }
        let declared_len = read_u32_le(&chunk[4..8])? as usize;
        let pad_len = declared_len % 2;
        let expected_total = 8usize
            .checked_add(declared_len)
            .and_then(|v| v.checked_add(pad_len))
            .ok_or_else(|| {
                BextError::new(BextErrorKind::ArithmeticOverflow, "bext 块总长度计算溢出")
            })?;
        if chunk.len() != expected_total {
            return Err(BextError::new(
                BextErrorKind::InvalidLength,
                format!(
                    "RIFF bext 块总长度不匹配：预期 {expected_total} 字节，实际 {} 字节",
                    chunk.len()
                ),
            ));
        }
        if pad_len == 1 && chunk[expected_total - 1] != 0 {
            return Err(BextError::new(
                BextErrorKind::InvalidChunkPadding,
                "RIFF bext 奇数字节补齐位必须为零",
            ));
        }
        Self::decode_payload(&chunk[8..8 + declared_len])
    }

    pub fn validate(&self) -> Result<(), BextError> {
        BextDate::new(
            self.origination_date.year,
            self.origination_date.month,
            self.origination_date.day,
        )?;
        BextTime::new(
            self.origination_time.hour,
            self.origination_time.minute,
            self.origination_time.second,
        )?;
        if self.version == BextVersion::V0 && self.umid.iter().any(|&b| b != 0) {
            return Err(BextError::new(
                BextErrorKind::VersionFieldViolation,
                "bext 版本 0 不允许写入非零 UMID 字段",
            ));
        }
        self.loudness.validate_for_version(self.version)?;
        if self.coding_history.len() > MAX_CODING_HISTORY_LEN {
            return Err(BextError::new(
                BextErrorKind::CodingHistoryTooLong,
                format!(
                    "CodingHistory 长度超出上限：{} > {MAX_CODING_HISTORY_LEN}",
                    self.coding_history.len()
                ),
            ));
        }
        for b in self.coding_history.bytes() {
            if !is_allowed_coding_history_byte(b) {
                return Err(BextError::new(
                    BextErrorKind::InvalidAscii,
                    format!("CodingHistory 包含非法字节值：0x{b:02X}"),
                ));
            }
        }
        Ok(())
    }
}

pub fn trim_ascii_slot(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 0 && (bytes[end - 1] == 0 || bytes[end - 1] == b' ') {
        end -= 1;
    }
    let slice = &bytes[..end];
    let mut nul_pos = slice.len();
    for (idx, &b) in slice.iter().enumerate() {
        if b == 0 {
            nul_pos = idx;
            break;
        }
    }
    let mut trimmed = &slice[..nul_pos];
    while let Some(&last) = trimmed.last() {
        if last == b' ' {
            trimmed = &trimmed[..trimmed.len() - 1];
        } else {
            break;
        }
    }
    trimmed
}

pub fn clamp_ascii_to_slot(input: &str, max_bytes: usize) -> Result<String, BextError> {
    if !input.is_ascii() {
        return Err(BextError::new(
            BextErrorKind::InvalidAscii,
            "文本字段必须仅包含 ASCII 字符",
        ));
    }
    let bytes = input.as_bytes();
    let end = bytes.len().min(max_bytes);
    let sliced = trim_ascii_slot(&bytes[..end]);
    std::str::from_utf8(sliced)
        .map(str::to_string)
        .map_err(|_| BextError::new(BextErrorKind::InvalidAscii, "ASCII 裁剪后 UTF-8 校验失败"))
}

fn read_trimmed_ascii(slot: &[u8], field_name: &str) -> Result<String, BextError> {
    let trimmed = trim_ascii_slot(slot);
    for &b in trimmed {
        if b < 0x20 || b > 0x7E {
            return Err(BextError::new(
                BextErrorKind::InvalidAscii,
                format!("字段 {field_name} 包含非可打印 ASCII 字节：0x{b:02X}"),
            ));
        }
    }
    std::str::from_utf8(trimmed)
        .map(str::to_string)
        .map_err(|_| {
            BextError::new(
                BextErrorKind::InvalidAscii,
                format!("字段 {field_name} 解码失败"),
            )
        })
}

fn write_ascii_slot(slot: &mut [u8], value: &str, field_name: &str) -> Result<(), BextError> {
    let bytes = value.as_bytes();
    if bytes.len() > slot.len() {
        return Err(BextError::new(
            BextErrorKind::FieldTooLong,
            format!(
                "字段 {field_name} 长度超出上限：{} > {} 字节",
                bytes.len(),
                slot.len()
            ),
        ));
    }
    for &b in bytes {
        if b < 0x20 || b > 0x7E {
            return Err(BextError::new(
                BextErrorKind::InvalidAscii,
                format!("字段 {field_name} 包含非可打印 ASCII 字节：0x{b:02X}"),
            ));
        }
    }
    slot.fill(0);
    slot[..bytes.len()].copy_from_slice(bytes);
    Ok(())
}

fn decode_coding_history(raw: &[u8]) -> Result<String, BextError> {
    let mut end = raw.len();
    while end > 0 && raw[end - 1] == 0 {
        end -= 1;
    }
    let slice = &raw[..end];
    if slice.len() > MAX_CODING_HISTORY_LEN {
        return Err(BextError::new(
            BextErrorKind::CodingHistoryTooLong,
            format!(
                "CodingHistory 长度超出上限：{} > {MAX_CODING_HISTORY_LEN}",
                slice.len()
            ),
        ));
    }
    for &b in slice {
        if !is_allowed_coding_history_byte(b) {
            return Err(BextError::new(
                BextErrorKind::InvalidAscii,
                format!("CodingHistory 包含非法字节值：0x{b:02X}"),
            ));
        }
    }
    std::str::from_utf8(slice)
        .map(str::to_string)
        .map_err(|_| BextError::new(BextErrorKind::InvalidAscii, "CodingHistory ASCII 解码失败"))
}

fn is_allowed_coding_history_byte(b: u8) -> bool {
    (0x20..=0x7E).contains(&b) || b == b'\r' || b == b'\n' || b == b'\t'
}

fn validate_raw_loudness(
    raw: i16,
    min_raw: i16,
    max_raw: i16,
    label: &str,
) -> Result<(), BextError> {
    if raw == LOUDNESS_UNDEFINED {
        return Ok(());
    }
    if raw < min_raw || raw > max_raw {
        return Err(BextError::new(
            BextErrorKind::InvalidLoudnessRange,
            format!("{label} 超出有效范围（{min_raw}..={max_raw}）：{raw}"),
        ));
    }
    Ok(())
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
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn parse_ascii_digits(bytes: &[u8], kind: BextErrorKind, label: &str) -> Result<u32, BextError> {
    let mut acc = 0u32;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return Err(BextError::new(
                kind,
                format!("{label} 包含非数字 ASCII 字节：0x{b:02X}"),
            ));
        }
        acc = acc
            .checked_mul(10)
            .and_then(|v| v.checked_add((b - b'0') as u32))
            .ok_or_else(|| BextError::new(BextErrorKind::ArithmeticOverflow, "数字解析溢出"))?;
    }
    Ok(acc)
}

fn write_decimal_digits(dst: &mut [u8], mut value: u32) {
    for idx in (0..dst.len()).rev() {
        dst[idx] = b'0' + (value % 10) as u8;
        value /= 10;
    }
}

fn copy_fixed_array<const N: usize>(slice: &[u8]) -> Result<[u8; N], BextError> {
    slice.try_into().map_err(|_| {
        BextError::new(
            BextErrorKind::InvalidLength,
            format!(
                "固定字节数组长度不匹配：预期 {N} 字节，实际 {} 字节",
                slice.len()
            ),
        )
    })
}

fn read_u16_le(slice: &[u8]) -> Result<u16, BextError> {
    let arr: [u8; 2] = copy_fixed_array(slice)?;
    Ok(u16::from_le_bytes(arr))
}

fn read_i16_le(slice: &[u8]) -> Result<i16, BextError> {
    let arr: [u8; 2] = copy_fixed_array(slice)?;
    Ok(i16::from_le_bytes(arr))
}

fn read_u32_le(slice: &[u8]) -> Result<u32, BextError> {
    let arr: [u8; 4] = copy_fixed_array(slice)?;
    Ok(u32::from_le_bytes(arr))
}

#[cfg(test)]
mod tests;
