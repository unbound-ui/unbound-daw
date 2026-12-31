use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const BEXT_FIXED_LEN: usize = 602;
const BEXT_V2_RESERVED_START: usize = 422;
const CHNA_ENTRY_LEN: usize = 40;
const CHNA_HEADER_LEN: usize = 4;
const DS64_FIXED_LEN: usize = 28;
const DS64_TABLE_ENTRY_LEN: usize = 12;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const SECONDS_PER_DAY: u64 = 86_400;
const MAX_LOUDNESS_LUFS_CENTI: i16 = 0;
const MIN_LOUDNESS_LUFS_CENTI: i16 = -7_000;
const MAX_LOUDNESS_RANGE_CENTI: i16 = 7_000;
const MIN_TRUE_PEAK_CENTI: i16 = -9_900;
const MAX_TRUE_PEAK_CENTI: i16 = 1_200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdmBwfError {
    InvalidFourCc {
        fourcc: [u8; 4],
    },
    TruncatedChunk {
        fourcc: [u8; 4],
        declared_size: u64,
        available_bytes: u64,
    },
    ChunkSizeOverflow {
        fourcc: [u8; 4],
    },
    InvalidChunkAlignment {
        fourcc: [u8; 4],
        offset: u64,
    },
    OverlappingChunks {
        first: [u8; 4],
        second: [u8; 4],
    },
    DuplicateRequiredChunk {
        fourcc: [u8; 4],
    },
    MissingRequiredChunk {
        fourcc: [u8; 4],
    },
    InvalidBextVersion {
        version: u16,
    },
    InvalidBextLength {
        actual: usize,
        expected_min: usize,
    },
    InvalidBextText {
        field: &'static str,
    },
    InvalidOriginationDate {
        value: String,
    },
    InvalidOriginationTime {
        value: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTimeReference {
        time_reference: u64,
        sample_rate_hz: u32,
    },
    SampleRateMismatch {
        left_hz: u32,
        right_hz: u32,
    },
    InvalidFrameRate {
        fps: u32,
    },
    InvalidLoudnessValue {
        field: &'static str,
        raw: i16,
    },
    InvalidUmidLength {
        actual: usize,
    },
    InvalidChnaLayout {
        reason: &'static str,
    },
    DuplicateTrackIndex {
        track_index: u16,
    },
    InvalidTrackIndex {
        track_index: u16,
        max_tracks: u16,
    },
    InvalidAdmUid {
        field: &'static str,
        value: String,
    },
    InvalidAxmlDocument {
        reason: &'static str,
    },
    MissingAdmReference {
        kind: &'static str,
        id: String,
    },
    InvalidDs64Header {
        reason: &'static str,
    },
    InvalidChannelCount {
        num_channels: u16,
    },
}

fn format_fourcc_lossy(fourcc: &[u8; 4]) -> String {
    let mut out = String::with_capacity(4);
    for byte in fourcc {
        if (0x20..=0x7E).contains(byte) {
            out.push(*byte as char);
        } else {
            out.push('?');
        }
    }
    out
}

impl fmt::Display for AdmBwfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFourCc { fourcc } => {
                write!(f, "块标识 FourCC 非法（含非可打印 ASCII 字节）：{fourcc:?}")
            }
            Self::TruncatedChunk {
                fourcc,
                declared_size,
                available_bytes,
            } => write!(
                f,
                "块 `{}` 数据被截断：声明 {} 字节，实际仅剩 {} 字节",
                format_fourcc_lossy(fourcc),
                declared_size,
                available_bytes
            ),
            Self::ChunkSizeOverflow { fourcc } => write!(
                f,
                "块 `{}` 的偏移量或长度计算溢出",
                format_fourcc_lossy(fourcc)
            ),
            Self::InvalidChunkAlignment { fourcc, offset } => write!(
                f,
                "块 `{}` 起始偏移 {} 未按偶数字节对齐",
                format_fourcc_lossy(fourcc),
                offset
            ),
            Self::OverlappingChunks { first, second } => write!(
                f,
                "元数据块 `{}` 与 `{}` 的字节区间发生重叠",
                format_fourcc_lossy(first),
                format_fourcc_lossy(second)
            ),
            Self::DuplicateRequiredChunk { fourcc } => {
                write!(f, "必需元数据块 `{}` 重复出现", format_fourcc_lossy(fourcc))
            }
            Self::MissingRequiredChunk { fourcc } => {
                write!(f, "缺少必需元数据块 `{}`", format_fourcc_lossy(fourcc))
            }
            Self::InvalidBextVersion { version } => {
                write!(f, "不支持的 bext 版本号：{version}（仅支持 0、1、2）")
            }
            Self::InvalidBextLength {
                actual,
                expected_min,
            } => write!(
                f,
                "bext 块长度不足：实际 {actual} 字节，至少需要 {expected_min} 字节"
            ),
            Self::InvalidBextText { field } => {
                write!(f, "bext 文本字段 `{field}` 包含非法控制字符或非法编码")
            }
            Self::InvalidOriginationDate { value } => {
                write!(f, "起始日期 `{value}` 格式非法，应为 YYYY-MM-DD")
            }
            Self::InvalidOriginationTime { value } => {
                write!(f, "起始时间 `{value}` 格式非法，应为 HH:MM:SS")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 超出有效范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidTimeReference {
                time_reference,
                sample_rate_hz,
            } => write!(
                f,
                "时间参考值 {time_reference}（采样率 {sample_rate_hz} Hz）超出 24 小时广播日范围或计算溢出"
            ),
            Self::SampleRateMismatch { left_hz, right_hz } => {
                write!(f, "时间参考采样率不一致：{left_hz} Hz 与 {right_hz} Hz")
            }
            Self::InvalidFrameRate { fps } => {
                write!(f, "时间码帧率 {fps} 非法，必须大于 0 且不超过 120")
            }
            Self::InvalidLoudnessValue { field, raw } => {
                write!(f, "BWF v2 响度字段 `{field}` 原始值 {raw} 超出规范范围")
            }
            Self::InvalidUmidLength { actual } => {
                write!(f, "UMID 长度 {actual} 非法，非空时仅支持 32 或 64 字节")
            }
            Self::InvalidChnaLayout { reason } => {
                write!(f, "chna 块布局非法：{reason}")
            }
            Self::DuplicateTrackIndex { track_index } => {
                write!(f, "chna 轨道索引 {track_index} 重复")
            }
            Self::InvalidTrackIndex {
                track_index,
                max_tracks,
            } => write!(
                f,
                "chna 轨道索引 {track_index} 越界，应在 1..={max_tracks} 范围内"
            ),
            Self::InvalidAdmUid { field, value } => {
                write!(f, "ADM 标识字段 `{field}` 值 `{value}` 格式非法")
            }
            Self::InvalidAxmlDocument { reason } => {
                write!(f, "axml 文档校验失败：{reason}")
            }
            Self::MissingAdmReference { kind, id } => {
                write!(f, "chna 引用的 ADM {kind} 标识 `{id}` 在 axml 中不存在")
            }
            Self::InvalidDs64Header { reason } => {
                write!(f, "ds64 块校验失败：{reason}")
            }
            Self::InvalidChannelCount { num_channels } => {
                write!(f, "声道数 {num_channels} 非法，必须大于 0")
            }
        }
    }
}

impl Error for AdmBwfError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChunkFourCc([u8; 4]);

impl ChunkFourCc {
    pub fn from_bytes(bytes: [u8; 4]) -> Result<Self, AdmBwfError> {
        if bytes.iter().all(|b| (0x20..=0x7E).contains(b)) {
            Ok(Self(bytes))
        } else {
            Err(AdmBwfError::InvalidFourCc { fourcc: bytes })
        }
    }

    pub fn as_bytes(&self) -> &[u8; 4] {
        &self.0
    }

    pub fn as_str(&self) -> Result<&str, AdmBwfError> {
        std::str::from_utf8(&self.0).map_err(|_| AdmBwfError::InvalidFourCc { fourcc: self.0 })
    }

    pub fn bext() -> Self {
        Self(*b"bext")
    }

    pub fn axml() -> Self {
        Self(*b"axml")
    }

    pub fn chna() -> Self {
        Self(*b"chna")
    }

    pub fn fmt_() -> Self {
        Self(*b"fmt ")
    }

    pub fn data() -> Self {
        Self(*b"data")
    }

    pub fn ds64() -> Self {
        Self(*b"ds64")
    }

    pub fn junk() -> Self {
        Self(*b"JUNK")
    }

    pub fn riff() -> Self {
        Self(*b"RIFF")
    }

    pub fn rf64() -> Self {
        Self(*b"RF64")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkHeader {
    pub fourcc: ChunkFourCc,
    pub data_offset: u64,
    pub data_size: u64,
}

impl ChunkHeader {
    pub fn end_offset(&self) -> Result<u64, AdmBwfError> {
        self.data_offset
            .checked_add(self.data_size)
            .ok_or(AdmBwfError::ChunkSizeOverflow {
                fourcc: self.fourcc.0,
            })
    }

    pub fn padded_end_offset(&self) -> Result<u64, AdmBwfError> {
        let end = self.end_offset()?;
        let pad = self.data_size & 1;
        end.checked_add(pad).ok_or(AdmBwfError::ChunkSizeOverflow {
            fourcc: self.fourcc.0,
        })
    }

    pub fn validate_in_container(&self, container_size: u64) -> Result<(), AdmBwfError> {
        ChunkFourCc::from_bytes(self.fourcc.0)?;
        if self.data_offset % 2 != 0 {
            return Err(AdmBwfError::InvalidChunkAlignment {
                fourcc: self.fourcc.0,
                offset: self.data_offset,
            });
        }
        let end = self.end_offset()?;
        if end > container_size {
            let available_bytes = container_size.saturating_sub(self.data_offset);
            return Err(AdmBwfError::TruncatedChunk {
                fourcc: self.fourcc.0,
                declared_size: self.data_size,
                available_bytes,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimecodeParts {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BwfTimeReference {
    pub sample_offset: u64,
    pub sample_rate_hz: u32,
}

impl BwfTimeReference {
    pub fn new(sample_offset: u64, sample_rate_hz: u32) -> Result<Self, AdmBwfError> {
        validate_sample_rate(sample_rate_hz)?;
        let max_samples = u64::from(sample_rate_hz)
            .checked_mul(SECONDS_PER_DAY)
            .ok_or(AdmBwfError::InvalidTimeReference {
                time_reference: sample_offset,
                sample_rate_hz,
            })?;
        if sample_offset >= max_samples {
            return Err(AdmBwfError::InvalidTimeReference {
                time_reference: sample_offset,
                sample_rate_hz,
            });
        }
        Ok(Self {
            sample_offset,
            sample_rate_hz,
        })
    }

    pub fn to_seconds_f64(&self) -> f64 {
        self.sample_offset as f64 / f64::from(self.sample_rate_hz)
    }

    pub fn to_nanos(&self) -> Result<u128, AdmBwfError> {
        u128::from(self.sample_offset)
            .checked_mul(1_000_000_000u128)
            .map(|scaled| scaled / u128::from(self.sample_rate_hz))
            .ok_or(AdmBwfError::InvalidTimeReference {
                time_reference: self.sample_offset,
                sample_rate_hz: self.sample_rate_hz,
            })
    }

    pub fn from_seconds(seconds: f64, sample_rate_hz: u32) -> Result<Self, AdmBwfError> {
        validate_sample_rate(sample_rate_hz)?;
        if !seconds.is_finite() || seconds < 0.0 || seconds >= SECONDS_PER_DAY as f64 {
            return Err(AdmBwfError::InvalidTimeReference {
                time_reference: 0,
                sample_rate_hz,
            });
        }
        let sample_offset = (seconds * f64::from(sample_rate_hz)).round() as u64;
        Self::new(sample_offset, sample_rate_hz)
    }

    pub fn to_smpte_parts(&self, fps: u32) -> Result<TimecodeParts, AdmBwfError> {
        if fps == 0 || fps > 120 {
            return Err(AdmBwfError::InvalidFrameRate { fps });
        }
        let sr = u64::from(self.sample_rate_hz);
        let total_seconds = self.sample_offset / sr;
        let rem_samples = self.sample_offset % sr;
        let frames = ((u128::from(rem_samples) * u128::from(fps)) / u128::from(sr)) as u8;
        let hours = ((total_seconds / 3_600) % 24) as u8;
        let minutes = ((total_seconds / 60) % 60) as u8;
        let seconds = (total_seconds % 60) as u8;
        Ok(TimecodeParts {
            hours,
            minutes,
            seconds,
            frames,
        })
    }

    pub fn delta_samples(&self, other: &Self) -> Result<i128, AdmBwfError> {
        if self.sample_rate_hz != other.sample_rate_hz {
            return Err(AdmBwfError::SampleRateMismatch {
                left_hz: self.sample_rate_hz,
                right_hz: other.sample_rate_hz,
            });
        }
        Ok(i128::from(self.sample_offset) - i128::from(other.sample_offset))
    }
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), AdmBwfError> {
    if (MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        Ok(())
    } else {
        Err(AdmBwfError::InvalidSampleRate { sample_rate_hz })
    }
}

fn is_leap_year(year: u16) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BwfDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl BwfDate {
    pub fn parse(raw: &str) -> Result<Self, AdmBwfError> {
        let bytes = raw.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(AdmBwfError::InvalidOriginationDate {
                value: raw.to_string(),
            });
        }
        let year =
            parse_digits_u16(&bytes[0..4]).ok_or_else(|| AdmBwfError::InvalidOriginationDate {
                value: raw.to_string(),
            })?;
        let month =
            parse_digits_u8(&bytes[5..7]).ok_or_else(|| AdmBwfError::InvalidOriginationDate {
                value: raw.to_string(),
            })?;
        let day =
            parse_digits_u8(&bytes[8..10]).ok_or_else(|| AdmBwfError::InvalidOriginationDate {
                value: raw.to_string(),
            })?;
        if !(1900..=2999).contains(&year) || !(1..=12).contains(&month) {
            return Err(AdmBwfError::InvalidOriginationDate {
                value: raw.to_string(),
            });
        }
        let max_day = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if is_leap_year(year) => 29,
            2 => 28,
            _ => 0,
        };
        if day == 0 || day > max_day {
            return Err(AdmBwfError::InvalidOriginationDate {
                value: raw.to_string(),
            });
        }
        Ok(Self { year, month, day })
    }

    pub fn format_ascii(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BwfTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl BwfTime {
    pub fn parse(raw: &str) -> Result<Self, AdmBwfError> {
        let bytes = raw.as_bytes();
        if bytes.len() != 8 || bytes[2] != b':' || bytes[5] != b':' {
            return Err(AdmBwfError::InvalidOriginationTime {
                value: raw.to_string(),
            });
        }
        let hour =
            parse_digits_u8(&bytes[0..2]).ok_or_else(|| AdmBwfError::InvalidOriginationTime {
                value: raw.to_string(),
            })?;
        let minute =
            parse_digits_u8(&bytes[3..5]).ok_or_else(|| AdmBwfError::InvalidOriginationTime {
                value: raw.to_string(),
            })?;
        let second =
            parse_digits_u8(&bytes[6..8]).ok_or_else(|| AdmBwfError::InvalidOriginationTime {
                value: raw.to_string(),
            })?;
        if hour > 23 || minute > 59 || second > 59 {
            return Err(AdmBwfError::InvalidOriginationTime {
                value: raw.to_string(),
            });
        }
        Ok(Self {
            hour,
            minute,
            second,
        })
    }

    pub fn format_ascii(&self) -> String {
        format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

fn parse_digits_u8(slice: &[u8]) -> Option<u8> {
    let mut val: u8 = 0;
    for b in slice {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val.checked_mul(10)?.checked_add(b - b'0')?;
    }
    Some(val)
}

fn parse_digits_u16(slice: &[u8]) -> Option<u16> {
    let mut val: u16 = 0;
    for b in slice {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val.checked_mul(10)?.checked_add(u16::from(b - b'0'))?;
    }
    Some(val)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BextLoudness {
    pub loudness_value: i16,
    pub loudness_range: i16,
    pub max_true_peak_level: i16,
    pub max_momentary_loudness: i16,
    pub max_short_term_loudness: i16,
}

impl BextLoudness {
    pub fn validate(&self) -> Result<(), AdmBwfError> {
        if self.loudness_value != 0
            && !(MIN_LOUDNESS_LUFS_CENTI..=MAX_LOUDNESS_LUFS_CENTI).contains(&self.loudness_value)
        {
            return Err(AdmBwfError::InvalidLoudnessValue {
                field: "loudness_value",
                raw: self.loudness_value,
            });
        }
        if self.loudness_range != 0
            && !(0..=MAX_LOUDNESS_RANGE_CENTI).contains(&self.loudness_range)
        {
            return Err(AdmBwfError::InvalidLoudnessValue {
                field: "loudness_range",
                raw: self.loudness_range,
            });
        }
        if self.max_true_peak_level != 0
            && !(MIN_TRUE_PEAK_CENTI..=MAX_TRUE_PEAK_CENTI).contains(&self.max_true_peak_level)
        {
            return Err(AdmBwfError::InvalidLoudnessValue {
                field: "max_true_peak_level",
                raw: self.max_true_peak_level,
            });
        }
        if self.max_momentary_loudness != 0
            && !(MIN_LOUDNESS_LUFS_CENTI..=MAX_LOUDNESS_LUFS_CENTI)
                .contains(&self.max_momentary_loudness)
        {
            return Err(AdmBwfError::InvalidLoudnessValue {
                field: "max_momentary_loudness",
                raw: self.max_momentary_loudness,
            });
        }
        if self.max_short_term_loudness != 0
            && !(MIN_LOUDNESS_LUFS_CENTI..=MAX_LOUDNESS_LUFS_CENTI)
                .contains(&self.max_short_term_loudness)
        {
            return Err(AdmBwfError::InvalidLoudnessValue {
                field: "max_short_term_loudness",
                raw: self.max_short_term_loudness,
            });
        }
        Ok(())
    }

    pub fn is_within_ebu_r128(&self) -> bool {
        let integrated_ok = self.loudness_value >= -2_400 && self.loudness_value <= -2_200;
        let peak_ok = self.max_true_peak_level != 0 && self.max_true_peak_level <= -100;
        integrated_ok && peak_ok
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BextHeader {
    pub version: u16,
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: BwfDate,
    pub origination_time: BwfTime,
    pub time_reference: BwfTimeReference,
    pub umid: Vec<u8>,
    pub loudness: Option<BextLoudness>,
    pub coding_history: String,
}

fn read_fixed_ascii(slice: &[u8], field: &'static str) -> Result<String, AdmBwfError> {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    let content = &slice[..end];
    if content.iter().any(|&b| !(0x20..=0x7E).contains(&b)) {
        return Err(AdmBwfError::InvalidBextText { field });
    }
    std::str::from_utf8(content)
        .map(|s| s.trim_end().to_string())
        .map_err(|_| AdmBwfError::InvalidBextText { field })
}

fn write_fixed_ascii(dst: &mut [u8], value: &str, field: &'static str) -> Result<(), AdmBwfError> {
    let bytes = value.as_bytes();
    if bytes.len() > dst.len() || bytes.iter().any(|&b| !(0x20..=0x7E).contains(&b)) {
        return Err(AdmBwfError::InvalidBextText { field });
    }
    dst.fill(0);
    dst[..bytes.len()].copy_from_slice(bytes);
    Ok(())
}

impl BextHeader {
    pub fn parse_bytes(bytes: &[u8], sample_rate_hz: u32) -> Result<Self, AdmBwfError> {
        if bytes.len() < BEXT_FIXED_LEN {
            return Err(AdmBwfError::InvalidBextLength {
                actual: bytes.len(),
                expected_min: BEXT_FIXED_LEN,
            });
        }
        let description = read_fixed_ascii(&bytes[0..256], "description")?;
        let originator = read_fixed_ascii(&bytes[256..288], "originator")?;
        let originator_reference = read_fixed_ascii(&bytes[288..320], "originator_reference")?;
        let date_str = read_fixed_ascii(&bytes[320..330], "origination_date")?;
        let time_str = read_fixed_ascii(&bytes[330..338], "origination_time")?;
        let origination_date = BwfDate::parse(&date_str)?;
        let origination_time = BwfTime::parse(&time_str)?;

        let tr_low = u32::from_le_bytes([bytes[338], bytes[339], bytes[340], bytes[341]]);
        let tr_high = u32::from_le_bytes([bytes[342], bytes[343], bytes[344], bytes[345]]);
        let sample_offset = (u64::from(tr_high) << 32) | u64::from(tr_low);
        let time_reference = BwfTimeReference::new(sample_offset, sample_rate_hz)?;

        let version = u16::from_le_bytes([bytes[346], bytes[347]]);
        if version > 2 {
            return Err(AdmBwfError::InvalidBextVersion { version });
        }

        let umid_raw = &bytes[348..412];
        let umid = if version >= 1 && umid_raw.iter().any(|&b| b != 0) {
            if umid_raw[32..].iter().all(|&b| b == 0) {
                umid_raw[..32].to_vec()
            } else {
                umid_raw.to_vec()
            }
        } else {
            Vec::new()
        };

        let loudness = if version >= 2 {
            let lv = i16::from_le_bytes([bytes[412], bytes[413]]);
            let lr = i16::from_le_bytes([bytes[414], bytes[415]]);
            let mtp = i16::from_le_bytes([bytes[416], bytes[417]]);
            let mml = i16::from_le_bytes([bytes[418], bytes[419]]);
            let mstl = i16::from_le_bytes([bytes[420], bytes[421]]);
            let block = BextLoudness {
                loudness_value: lv,
                loudness_range: lr,
                max_true_peak_level: mtp,
                max_momentary_loudness: mml,
                max_short_term_loudness: mstl,
            };
            block.validate()?;
            Some(block)
        } else {
            None
        };

        let coding_slice = &bytes[BEXT_FIXED_LEN..];
        let coding_end = coding_slice
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(coding_slice.len());
        let coding_history = std::str::from_utf8(&coding_slice[..coding_end])
            .map(|s| s.to_string())
            .map_err(|_| AdmBwfError::InvalidBextText {
                field: "coding_history",
            })?;

        let header = Self {
            version,
            description,
            originator,
            originator_reference,
            origination_date,
            origination_time,
            time_reference,
            umid,
            loudness,
            coding_history,
        };
        header.validate()?;
        Ok(header)
    }

    pub fn validate(&self) -> Result<(), AdmBwfError> {
        if self.version > 2 {
            return Err(AdmBwfError::InvalidBextVersion {
                version: self.version,
            });
        }
        BwfTimeReference::new(
            self.time_reference.sample_offset,
            self.time_reference.sample_rate_hz,
        )?;
        if !self.umid.is_empty() && self.umid.len() != 32 && self.umid.len() != 64 {
            return Err(AdmBwfError::InvalidUmidLength {
                actual: self.umid.len(),
            });
        }
        if let Some(loudness) = &self.loudness {
            loudness.validate()?;
        }
        Ok(())
    }

    pub fn encode_bytes(&self) -> Result<Vec<u8>, AdmBwfError> {
        self.validate()?;
        let mut buf = vec![0u8; BEXT_FIXED_LEN];
        write_fixed_ascii(&mut buf[0..256], &self.description, "description")?;
        write_fixed_ascii(&mut buf[256..288], &self.originator, "originator")?;
        write_fixed_ascii(
            &mut buf[288..320],
            &self.originator_reference,
            "originator_reference",
        )?;
        let date_str = self.origination_date.format_ascii();
        let time_str = self.origination_time.format_ascii();
        write_fixed_ascii(&mut buf[320..330], &date_str, "origination_date")?;
        write_fixed_ascii(&mut buf[330..338], &time_str, "origination_time")?;

        let tr_low = (self.time_reference.sample_offset & 0xFFFF_FFFF) as u32;
        let tr_high = (self.time_reference.sample_offset >> 32) as u32;
        buf[338..342].copy_from_slice(&tr_low.to_le_bytes());
        buf[342..346].copy_from_slice(&tr_high.to_le_bytes());
        buf[346..348].copy_from_slice(&self.version.to_le_bytes());

        if !self.umid.is_empty() {
            buf[348..348 + self.umid.len()].copy_from_slice(&self.umid);
        }
        if let Some(loudness) = &self.loudness {
            buf[412..414].copy_from_slice(&loudness.loudness_value.to_le_bytes());
            buf[414..416].copy_from_slice(&loudness.loudness_range.to_le_bytes());
            buf[416..418].copy_from_slice(&loudness.max_true_peak_level.to_le_bytes());
            buf[418..420].copy_from_slice(&loudness.max_momentary_loudness.to_le_bytes());
            buf[420..422].copy_from_slice(&loudness.max_short_term_loudness.to_le_bytes());
        }
        buf[BEXT_V2_RESERVED_START..BEXT_FIXED_LEN].fill(0);
        if !self.coding_history.is_empty() {
            buf.extend_from_slice(self.coding_history.as_bytes());
        }
        Ok(buf)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChnaTrackEntry {
    pub track_index: u16,
    pub uid: String,
    pub track_format_id: String,
    pub pack_format_id: String,
}

fn validate_adm_id(
    value: &str,
    prefix: &str,
    expected_len: usize,
    field: &'static str,
) -> Result<(), AdmBwfError> {
    if value.len() != expected_len || !value.starts_with(prefix) {
        return Err(AdmBwfError::InvalidAdmUid {
            field,
            value: value.to_string(),
        });
    }
    if !value[prefix.len()..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AdmBwfError::InvalidAdmUid {
            field,
            value: value.to_string(),
        });
    }
    Ok(())
}

fn validate_track_format_id(value: &str) -> Result<(), AdmBwfError> {
    let bytes = value.as_bytes();
    if bytes.len() != 14 || &bytes[0..3] != b"AT_" || bytes[11] != b'_' {
        return Err(AdmBwfError::InvalidAdmUid {
            field: "track_format_id",
            value: value.to_string(),
        });
    }
    let main_ok = bytes[3..11].iter().all(|b| b.is_ascii_hexdigit());
    let sub_ok = bytes[12..14].iter().all(|b| b.is_ascii_hexdigit());
    if !main_ok || !sub_ok {
        return Err(AdmBwfError::InvalidAdmUid {
            field: "track_format_id",
            value: value.to_string(),
        });
    }
    Ok(())
}

impl ChnaTrackEntry {
    pub fn validate(&self, max_tracks: u16) -> Result<(), AdmBwfError> {
        if self.track_index == 0 || self.track_index > max_tracks {
            return Err(AdmBwfError::InvalidTrackIndex {
                track_index: self.track_index,
                max_tracks,
            });
        }
        validate_adm_id(&self.uid, "ATU_", 12, "uid")?;
        validate_track_format_id(&self.track_format_id)?;
        validate_adm_id(&self.pack_format_id, "AP_", 11, "pack_format_id")?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChnaChunk {
    pub num_tracks: u16,
    pub num_uids: u16,
    pub entries: Vec<ChnaTrackEntry>,
}

impl ChnaChunk {
    pub fn parse_bytes(bytes: &[u8], max_tracks: u16) -> Result<Self, AdmBwfError> {
        if bytes.len() < CHNA_HEADER_LEN {
            return Err(AdmBwfError::InvalidChnaLayout {
                reason: "块长度小于 4 字节头部",
            });
        }
        let num_tracks = u16::from_le_bytes([bytes[0], bytes[1]]);
        let num_uids = u16::from_le_bytes([bytes[2], bytes[3]]);
        let expected_len = CHNA_HEADER_LEN
            .checked_add(usize::from(num_uids) * CHNA_ENTRY_LEN)
            .ok_or(AdmBwfError::InvalidChnaLayout {
                reason: "条目总数导致长度溢出",
            })?;
        if bytes.len() < expected_len {
            return Err(AdmBwfError::InvalidChnaLayout {
                reason: "实际字节数不足以容纳声明的 UID 条目",
            });
        }
        let mut entries = Vec::with_capacity(usize::from(num_uids));
        for idx in 0..usize::from(num_uids) {
            let start = CHNA_HEADER_LEN + idx * CHNA_ENTRY_LEN;
            let raw = &bytes[start..start + CHNA_ENTRY_LEN];
            let track_index = u16::from_le_bytes([raw[0], raw[1]]);
            let uid = read_fixed_ascii(&raw[2..14], "uid")?;
            let track_format_id = read_fixed_ascii(&raw[14..28], "track_format_id")?;
            let pack_format_id = read_fixed_ascii(&raw[28..39], "pack_format_id")?;
            entries.push(ChnaTrackEntry {
                track_index,
                uid,
                track_format_id,
                pack_format_id,
            });
        }
        let chunk = Self {
            num_tracks,
            num_uids,
            entries,
        };
        chunk.validate(max_tracks)?;
        Ok(chunk)
    }

    pub fn validate(&self, max_tracks: u16) -> Result<(), AdmBwfError> {
        if max_tracks == 0 {
            return Err(AdmBwfError::InvalidChannelCount { num_channels: 0 });
        }
        if usize::from(self.num_uids) != self.entries.len() {
            return Err(AdmBwfError::InvalidChnaLayout {
                reason: "声明的 UID 数量与条目数不一致",
            });
        }
        if self.num_tracks > max_tracks {
            return Err(AdmBwfError::InvalidChnaLayout {
                reason: "声明的轨道数超过文件声道数",
            });
        }
        let mut seen = BTreeSet::new();
        for entry in &self.entries {
            entry.validate(max_tracks)?;
            if !seen.insert(entry.track_index) {
                return Err(AdmBwfError::DuplicateTrackIndex {
                    track_index: entry.track_index,
                });
            }
        }
        if seen.len() != usize::from(self.num_tracks) {
            return Err(AdmBwfError::InvalidChnaLayout {
                reason: "去重后的轨道索引数量与声明的 num_tracks 不一致",
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ds64Chunk {
    pub riff_size: u64,
    pub data_size: u64,
    pub sample_count: u64,
    pub table_entries: Vec<(ChunkFourCc, u64)>,
}

impl Ds64Chunk {
    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, AdmBwfError> {
        if bytes.len() < DS64_FIXED_LEN {
            return Err(AdmBwfError::InvalidDs64Header {
                reason: "ds64 块长度不足 28 字节",
            });
        }
        let riff_size = u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]);
        let data_size = u64::from_le_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]);
        let sample_count = u64::from_le_bytes([
            bytes[16], bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22], bytes[23],
        ]);
        let table_len = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]) as usize;
        let expected_len = DS64_FIXED_LEN
            .checked_add(table_len * DS64_TABLE_ENTRY_LEN)
            .ok_or(AdmBwfError::InvalidDs64Header {
                reason: "ds64 扩展尺寸表长度溢出",
            })?;
        if bytes.len() < expected_len {
            return Err(AdmBwfError::InvalidDs64Header {
                reason: "ds64 块字节数不足以容纳扩展尺寸表",
            });
        }
        let mut table_entries = Vec::with_capacity(table_len);
        for idx in 0..table_len {
            let start = DS64_FIXED_LEN + idx * DS64_TABLE_ENTRY_LEN;
            let fourcc = ChunkFourCc::from_bytes([
                bytes[start],
                bytes[start + 1],
                bytes[start + 2],
                bytes[start + 3],
            ])?;
            let size = u64::from_le_bytes([
                bytes[start + 4],
                bytes[start + 5],
                bytes[start + 6],
                bytes[start + 7],
                bytes[start + 8],
                bytes[start + 9],
                bytes[start + 10],
                bytes[start + 11],
            ]);
            table_entries.push((fourcc, size));
        }
        Ok(Self {
            riff_size,
            data_size,
            sample_count,
            table_entries,
        })
    }

    pub fn validate(&self, file_size: u64) -> Result<(), AdmBwfError> {
        if self.riff_size == 0 || self.riff_size > file_size {
            return Err(AdmBwfError::InvalidDs64Header {
                reason: "ds64 riff_size 为零或超过实际文件大小",
            });
        }
        if self.data_size > self.riff_size {
            return Err(AdmBwfError::InvalidDs64Header {
                reason: "ds64 data_size 大于 riff_size",
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdmXmlSummary {
    pub programme_ids: BTreeSet<String>,
    pub content_ids: BTreeSet<String>,
    pub object_ids: BTreeSet<String>,
    pub pack_format_ids: BTreeSet<String>,
    pub track_format_ids: BTreeSet<String>,
    pub track_uid_ids: BTreeSet<String>,
}

fn collect_attr_values(xml: &str, attr_name: &str) -> BTreeSet<String> {
    let pattern = format!("{attr_name}=\"");
    let mut result = BTreeSet::new();
    let mut rest = xml;
    while let Some(pos) = rest.find(&pattern) {
        let after = &rest[pos + pattern.len()..];
        if let Some(end) = after.find('"') {
            let value = after[..end].trim();
            if !value.is_empty() {
                result.insert(value.to_string());
            }
            rest = &after[end + 1..];
        } else {
            break;
        }
    }
    result
}

pub fn parse_axml_summary(xml: &str) -> Result<AdmXmlSummary, AdmBwfError> {
    let trimmed = xml.trim();
    if trimmed.is_empty() {
        return Err(AdmBwfError::InvalidAxmlDocument {
            reason: "axml 内容为空",
        });
    }
    if !trimmed.starts_with("<?xml") {
        return Err(AdmBwfError::InvalidAxmlDocument {
            reason: "缺少 XML 声明头",
        });
    }
    if !trimmed.contains("<ebuCoreMain") && !trimmed.contains("<audioFormatExtended") {
        return Err(AdmBwfError::InvalidAxmlDocument {
            reason: "缺少 ADM 根节点 ebuCoreMain 或 audioFormatExtended",
        });
    }
    Ok(AdmXmlSummary {
        programme_ids: collect_attr_values(trimmed, "audioProgrammeID"),
        content_ids: collect_attr_values(trimmed, "audioContentID"),
        object_ids: collect_attr_values(trimmed, "audioObjectID"),
        pack_format_ids: collect_attr_values(trimmed, "audioPackFormatID"),
        track_format_ids: collect_attr_values(trimmed, "audioTrackFormatID"),
        track_uid_ids: collect_attr_values(trimmed, "UID"),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdmBwfContainerReport {
    pub is_rf64: bool,
    pub chunk_count: usize,
    pub sample_rate_hz: u32,
    pub num_channels: u16,
    pub has_bext: bool,
    pub has_adm: bool,
    pub ebu_r128_compliant: Option<bool>,
    pub total_adm_tracks: usize,
}

#[allow(clippy::too_many_arguments)]
pub fn validate_adm_bwf_container(
    file_size: u64,
    is_rf64: bool,
    sample_rate_hz: u32,
    num_channels: u16,
    chunks: &[ChunkHeader],
    bext: Option<&BextHeader>,
    chna: Option<&ChnaChunk>,
    ds64: Option<&Ds64Chunk>,
    axml: Option<&AdmXmlSummary>,
) -> Result<AdmBwfContainerReport, AdmBwfError> {
    validate_sample_rate(sample_rate_hz)?;
    if num_channels == 0 {
        return Err(AdmBwfError::InvalidChannelCount { num_channels });
    }

    let mut seen_required = BTreeSet::new();
    let mut ranges: Vec<(u64, u64, ChunkFourCc)> = Vec::with_capacity(chunks.len());
    let required_set = [
        ChunkFourCc::fmt_(),
        ChunkFourCc::data(),
        ChunkFourCc::bext(),
        ChunkFourCc::ds64(),
        ChunkFourCc::chna(),
        ChunkFourCc::axml(),
    ];

    for chunk in chunks {
        chunk.validate_in_container(file_size)?;
        let padded_end = chunk.padded_end_offset()?;
        ranges.push((chunk.data_offset, padded_end, chunk.fourcc));
        if required_set.contains(&chunk.fourcc) && !seen_required.insert(chunk.fourcc) {
            return Err(AdmBwfError::DuplicateRequiredChunk {
                fourcc: chunk.fourcc.0,
            });
        }
    }

    ranges.sort_by_key(|item| (item.0, item.1));
    for pair in ranges.windows(2) {
        if pair[0].1 > pair[1].0 {
            return Err(AdmBwfError::OverlappingChunks {
                first: pair[0].2.0,
                second: pair[1].2.0,
            });
        }
    }

    for must in [
        ChunkFourCc::fmt_(),
        ChunkFourCc::data(),
        ChunkFourCc::bext(),
    ] {
        if !seen_required.contains(&must) {
            return Err(AdmBwfError::MissingRequiredChunk { fourcc: must.0 });
        }
    }
    if is_rf64 {
        if !seen_required.contains(&ChunkFourCc::ds64()) {
            return Err(AdmBwfError::MissingRequiredChunk {
                fourcc: ChunkFourCc::ds64().0,
            });
        }
        if let Some(ds64_chunk) = ds64 {
            ds64_chunk.validate(file_size)?;
        }
    }

    let ebu_r128_compliant = if let Some(bext_header) = bext {
        bext_header.validate()?;
        if bext_header.time_reference.sample_rate_hz != sample_rate_hz {
            return Err(AdmBwfError::SampleRateMismatch {
                left_hz: bext_header.time_reference.sample_rate_hz,
                right_hz: sample_rate_hz,
            });
        }
        bext_header.loudness.map(|l| l.is_within_ebu_r128())
    } else {
        None
    };

    let has_adm = seen_required.contains(&ChunkFourCc::chna())
        || seen_required.contains(&ChunkFourCc::axml());
    let mut total_adm_tracks = 0usize;
    if has_adm {
        for must in [ChunkFourCc::chna(), ChunkFourCc::axml()] {
            if !seen_required.contains(&must) {
                return Err(AdmBwfError::MissingRequiredChunk { fourcc: must.0 });
            }
        }
        if let Some(chna_chunk) = chna {
            chna_chunk.validate(num_channels)?;
            total_adm_tracks = chna_chunk.entries.len();
            if let Some(summary) = axml {
                for entry in &chna_chunk.entries {
                    if !summary.track_uid_ids.contains(&entry.uid) {
                        return Err(AdmBwfError::MissingAdmReference {
                            kind: "trackUID",
                            id: entry.uid.clone(),
                        });
                    }
                    if !summary.track_format_ids.contains(&entry.track_format_id) {
                        return Err(AdmBwfError::MissingAdmReference {
                            kind: "trackFormat",
                            id: entry.track_format_id.clone(),
                        });
                    }
                    if !summary.pack_format_ids.contains(&entry.pack_format_id) {
                        return Err(AdmBwfError::MissingAdmReference {
                            kind: "packFormat",
                            id: entry.pack_format_id.clone(),
                        });
                    }
                }
            }
        }
    }

    Ok(AdmBwfContainerReport {
        is_rf64,
        chunk_count: chunks.len(),
        sample_rate_hz,
        num_channels,
        has_bext: seen_required.contains(&ChunkFourCc::bext()),
        has_adm,
        ebu_r128_compliant,
        total_adm_tracks,
    })
}
