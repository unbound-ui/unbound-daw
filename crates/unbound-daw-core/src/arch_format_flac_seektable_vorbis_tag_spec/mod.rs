use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FLAC_METADATA_BLOCK_SEEKTABLE: u8 = 3;
const FLAC_METADATA_BLOCK_VORBIS_COMMENT: u8 = 4;
const SEEK_POINT_BYTE_LEN: usize = 18;
const PLACEHOLDER_SAMPLE_NUMBER: u64 = u64::MAX;
const MAX_METADATA_BLOCK_LEN: usize = 0x00FF_FFFF;
const MAX_VORBIS_FIELD_NAME_LEN: usize = 128;
const MAX_VORBIS_COMMENT_COUNT: usize = 65_536;
const MAX_VORBIS_ENTRY_BYTES: usize = 1_048_576;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlacSpecError {
    InvalidBlockLength {
        expected_multiple: usize,
        actual: usize,
    },
    BlockTooLarge {
        limit: usize,
        actual: usize,
    },
    UnsortedSeekPoints {
        prev_sample: u64,
        current_sample: u64,
        index: usize,
    },
    DuplicateSeekSample {
        sample_number: u64,
        index: usize,
    },
    NonMonotonicStreamOffset {
        prev_offset: u64,
        current_offset: u64,
        index: usize,
    },
    PlaceholderBeforeValidPoint {
        index: usize,
    },
    ZeroFrameSamples {
        index: usize,
    },
    SeekSampleOutOfRange {
        sample_number: u64,
        total_samples: u64,
        index: usize,
    },
    SeekOffsetOutOfRange {
        stream_offset: u64,
        audio_bytes_len: u64,
        index: usize,
    },
    UnexpectedEof {
        needed: usize,
        remaining: usize,
    },
    TrailingBytes {
        remaining: usize,
    },
    InvalidUtf8Field {
        field: &'static str,
    },
    InvalidFieldName {
        name: String,
    },
    EmptyFieldName,
    MissingEqualsSeparator {
        index: usize,
    },
    CommentCountExceeded {
        limit: usize,
        actual: usize,
    },
    EntryTooLarge {
        limit: usize,
        actual: usize,
    },
    DuplicateUniqueTag {
        name: String,
    },
    InvalidNumericTag {
        name: String,
        value: String,
    },
}

impl fmt::Display for FlacSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBlockLength {
                expected_multiple,
                actual,
            } => write!(
                f,
                "元数据块长度非法：期望为 {expected_multiple} 的整数倍，实际为 {actual} 字节"
            ),
            Self::BlockTooLarge { limit, actual } => {
                write!(f, "元数据块超出上限：上限 {limit} 字节，实际 {actual} 字节")
            }
            Self::UnsortedSeekPoints {
                prev_sample,
                current_sample,
                index,
            } => write!(
                f,
                "定位点采样序号未严格递增：索引 {index}，前值 {prev_sample}，当前值 {current_sample}"
            ),
            Self::DuplicateSeekSample {
                sample_number,
                index,
            } => write!(
                f,
                "定位点存在重复采样序号：索引 {index}，采样序号 {sample_number}"
            ),
            Self::NonMonotonicStreamOffset {
                prev_offset,
                current_offset,
                index,
            } => write!(
                f,
                "定位点流偏移未单调递增：索引 {index}，前偏移 {prev_offset}，当前偏移 {current_offset}"
            ),
            Self::PlaceholderBeforeValidPoint { index } => {
                write!(
                    f,
                    "占位定位点只能出现在表尾：索引 {index} 之后存在有效定位点"
                )
            }
            Self::ZeroFrameSamples { index } => {
                write!(f, "定位点帧采样数不能为零：索引 {index}")
            }
            Self::SeekSampleOutOfRange {
                sample_number,
                total_samples,
                index,
            } => write!(
                f,
                "定位点采样序号越界：索引 {index}，采样序号 {sample_number}，总采样数 {total_samples}"
            ),
            Self::SeekOffsetOutOfRange {
                stream_offset,
                audio_bytes_len,
                index,
            } => write!(
                f,
                "定位点流偏移越界：索引 {index}，流偏移 {stream_offset}，音频数据长度 {audio_bytes_len}"
            ),
            Self::UnexpectedEof { needed, remaining } => {
                write!(f, "数据意外截断：需要 {needed} 字节，仅剩 {remaining} 字节")
            }
            Self::TrailingBytes { remaining } => {
                write!(f, "元数据块末尾存在多余字节：剩余 {remaining} 字节")
            }
            Self::InvalidUtf8Field { field } => {
                write!(f, "字段编码不是有效 UTF-8：{field}")
            }
            Self::InvalidFieldName { name } => {
                write!(f, "标签字段名包含非法字符或超出长度限制：{name}")
            }
            Self::EmptyFieldName => write!(f, "标签字段名不能为空"),
            Self::MissingEqualsSeparator { index } => {
                write!(f, "标签条目缺少等号分隔符：索引 {index}")
            }
            Self::CommentCountExceeded { limit, actual } => {
                write!(f, "标签条目数量超出上限：上限 {limit}，实际 {actual}")
            }
            Self::EntryTooLarge { limit, actual } => {
                write!(
                    f,
                    "单条标签或厂商字段超出长度上限：上限 {limit} 字节，实际 {actual} 字节"
                )
            }
            Self::DuplicateUniqueTag { name } => {
                write!(f, "唯一标签字段重复出现：{name}")
            }
            Self::InvalidNumericTag { name, value } => {
                write!(f, "数值型标准标签格式非法：{name}={value}")
            }
        }
    }
}

impl Error for FlacSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeekPoint {
    pub sample_number: u64,
    pub stream_offset: u64,
    pub frame_samples: u16,
}

impl SeekPoint {
    pub fn placeholder() -> Self {
        Self {
            sample_number: PLACEHOLDER_SAMPLE_NUMBER,
            stream_offset: 0,
            frame_samples: 0,
        }
    }

    pub fn is_placeholder(&self) -> bool {
        self.sample_number == PLACEHOLDER_SAMPLE_NUMBER
    }

    pub fn encode(&self) -> [u8; SEEK_POINT_BYTE_LEN] {
        let mut out = [0u8; SEEK_POINT_BYTE_LEN];
        out[0..8].copy_from_slice(&self.sample_number.to_be_bytes());
        out[8..16].copy_from_slice(&self.stream_offset.to_be_bytes());
        out[16..18].copy_from_slice(&self.frame_samples.to_be_bytes());
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, FlacSpecError> {
        if bytes.len() < SEEK_POINT_BYTE_LEN {
            return Err(FlacSpecError::UnexpectedEof {
                needed: SEEK_POINT_BYTE_LEN,
                remaining: bytes.len(),
            });
        }
        let sample_number = u64::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]);
        let stream_offset = u64::from_be_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]);
        let frame_samples = u16::from_be_bytes([bytes[16], bytes[17]]);
        Ok(Self {
            sample_number,
            stream_offset,
            frame_samples,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SeekTable {
    pub points: Vec<SeekPoint>,
}

impl SeekTable {
    pub fn block_type() -> u8 {
        FLAC_METADATA_BLOCK_SEEKTABLE
    }

    pub fn new(points: Vec<SeekPoint>) -> Self {
        Self { points }
    }

    pub fn parse(payload: &[u8]) -> Result<Self, FlacSpecError> {
        if payload.len() > MAX_METADATA_BLOCK_LEN {
            return Err(FlacSpecError::BlockTooLarge {
                limit: MAX_METADATA_BLOCK_LEN,
                actual: payload.len(),
            });
        }
        if !payload.len().is_multiple_of(SEEK_POINT_BYTE_LEN) {
            return Err(FlacSpecError::InvalidBlockLength {
                expected_multiple: SEEK_POINT_BYTE_LEN,
                actual: payload.len(),
            });
        }
        let count = payload.len() / SEEK_POINT_BYTE_LEN;
        let mut points = Vec::with_capacity(count);
        for chunk in payload.chunks_exact(SEEK_POINT_BYTE_LEN) {
            points.push(SeekPoint::decode(chunk)?);
        }
        Ok(Self { points })
    }

    pub fn encode(&self) -> Result<Vec<u8>, FlacSpecError> {
        let byte_len = self.points.len().checked_mul(SEEK_POINT_BYTE_LEN).ok_or(
            FlacSpecError::BlockTooLarge {
                limit: MAX_METADATA_BLOCK_LEN,
                actual: usize::MAX,
            },
        )?;
        if byte_len > MAX_METADATA_BLOCK_LEN {
            return Err(FlacSpecError::BlockTooLarge {
                limit: MAX_METADATA_BLOCK_LEN,
                actual: byte_len,
            });
        }
        let mut buf = Vec::with_capacity(byte_len);
        for point in &self.points {
            buf.extend_from_slice(&point.encode());
        }
        Ok(buf)
    }

    pub fn validate(
        &self,
        total_samples: Option<u64>,
        audio_bytes_len: Option<u64>,
    ) -> Result<(), FlacSpecError> {
        let mut seen_placeholder = false;
        let mut prev_valid: Option<SeekPoint> = None;

        for (index, point) in self.points.iter().enumerate() {
            if point.is_placeholder() {
                seen_placeholder = true;
                continue;
            }
            if seen_placeholder {
                return Err(FlacSpecError::PlaceholderBeforeValidPoint { index });
            }
            if point.frame_samples == 0 {
                return Err(FlacSpecError::ZeroFrameSamples { index });
            }
            if let Some(prev) = prev_valid {
                if point.sample_number == prev.sample_number {
                    return Err(FlacSpecError::DuplicateSeekSample {
                        sample_number: point.sample_number,
                        index,
                    });
                }
                if point.sample_number < prev.sample_number {
                    return Err(FlacSpecError::UnsortedSeekPoints {
                        prev_sample: prev.sample_number,
                        current_sample: point.sample_number,
                        index,
                    });
                }
                if point.stream_offset <= prev.stream_offset {
                    return Err(FlacSpecError::NonMonotonicStreamOffset {
                        prev_offset: prev.stream_offset,
                        current_offset: point.stream_offset,
                        index,
                    });
                }
            }
            if let Some(total) = total_samples
                && point.sample_number >= total
            {
                return Err(FlacSpecError::SeekSampleOutOfRange {
                    sample_number: point.sample_number,
                    total_samples: total,
                    index,
                });
            }
            if let Some(audio_len) = audio_bytes_len
                && point.stream_offset >= audio_len
            {
                return Err(FlacSpecError::SeekOffsetOutOfRange {
                    stream_offset: point.stream_offset,
                    audio_bytes_len: audio_len,
                    index,
                });
            }
            prev_valid = Some(*point);
        }
        Ok(())
    }

    pub fn lookup_floor(&self, target_sample: u64) -> Option<SeekPoint> {
        let valid_len = self
            .points
            .iter()
            .position(SeekPoint::is_placeholder)
            .unwrap_or(self.points.len());
        let valid = &self.points[..valid_len];
        if valid.is_empty() {
            return None;
        }
        let idx = valid.partition_point(|p| p.sample_number <= target_sample);
        if idx == 0 { None } else { Some(valid[idx - 1]) }
    }

    pub fn build_uniform(
        total_samples: u64,
        interval_samples: u64,
        frame_positions: &[(u64, u64, u16)],
    ) -> Result<Self, FlacSpecError> {
        if interval_samples == 0 || frame_positions.is_empty() {
            return Ok(Self::default());
        }
        let mut points = Vec::new();
        let mut next_target = 0u64;
        for &(sample_number, stream_offset, frame_samples) in frame_positions {
            if sample_number >= next_target && sample_number < total_samples {
                points.push(SeekPoint {
                    sample_number,
                    stream_offset,
                    frame_samples,
                });
                let steps = (sample_number / interval_samples).saturating_add(1);
                next_target = steps.saturating_mul(interval_samples);
            }
        }
        let table = Self { points };
        table.validate(Some(total_samples), None)?;
        Ok(table)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VorbisCommentBlock {
    pub vendor: String,
    tags: BTreeMap<String, Vec<String>>,
}

impl VorbisCommentBlock {
    pub fn block_type() -> u8 {
        FLAC_METADATA_BLOCK_VORBIS_COMMENT
    }

    pub fn new(vendor: &str) -> Result<Self, FlacSpecError> {
        if vendor.len() > MAX_VORBIS_ENTRY_BYTES {
            return Err(FlacSpecError::EntryTooLarge {
                limit: MAX_VORBIS_ENTRY_BYTES,
                actual: vendor.len(),
            });
        }
        Ok(Self {
            vendor: vendor.to_owned(),
            tags: BTreeMap::new(),
        })
    }

    pub fn insert(&mut self, name: &str, value: &str) -> Result<(), FlacSpecError> {
        let normalized = validate_and_normalize_field_name(name)?;
        let entry_len = normalized
            .len()
            .saturating_add(1)
            .saturating_add(value.len());
        if entry_len > MAX_VORBIS_ENTRY_BYTES {
            return Err(FlacSpecError::EntryTooLarge {
                limit: MAX_VORBIS_ENTRY_BYTES,
                actual: entry_len,
            });
        }
        let next_count = self.entry_count().saturating_add(1);
        if next_count > MAX_VORBIS_COMMENT_COUNT {
            return Err(FlacSpecError::CommentCountExceeded {
                limit: MAX_VORBIS_COMMENT_COUNT,
                actual: next_count,
            });
        }
        self.tags
            .entry(normalized)
            .or_default()
            .push(value.to_owned());
        Ok(())
    }

    pub fn set_unique(&mut self, name: &str, value: &str) -> Result<(), FlacSpecError> {
        let normalized = validate_and_normalize_field_name(name)?;
        let entry_len = normalized
            .len()
            .saturating_add(1)
            .saturating_add(value.len());
        if entry_len > MAX_VORBIS_ENTRY_BYTES {
            return Err(FlacSpecError::EntryTooLarge {
                limit: MAX_VORBIS_ENTRY_BYTES,
                actual: entry_len,
            });
        }
        self.tags.insert(normalized, vec![value.to_owned()]);
        Ok(())
    }

    pub fn get_all(&self, name: &str) -> Option<&[String]> {
        let normalized = name.to_ascii_uppercase();
        self.tags.get(&normalized).map(Vec::as_slice)
    }

    pub fn get_first(&self, name: &str) -> Option<&str> {
        self.get_all(name)
            .and_then(|values| values.first().map(String::as_str))
    }

    pub fn remove(&mut self, name: &str) -> Option<Vec<String>> {
        let normalized = name.to_ascii_uppercase();
        self.tags.remove(&normalized)
    }

    pub fn keys(&self) -> Vec<&str> {
        self.tags.keys().map(String::as_str).collect()
    }

    pub fn entry_count(&self) -> usize {
        self.tags.values().map(Vec::len).sum()
    }

    pub fn validate_standard_keys(
        &self,
        unique_keys: &BTreeSet<String>,
    ) -> Result<(), FlacSpecError> {
        for key in unique_keys {
            let normalized = key.to_ascii_uppercase();
            if let Some(values) = self.tags.get(&normalized)
                && values.len() > 1
            {
                return Err(FlacSpecError::DuplicateUniqueTag { name: normalized });
            }
        }
        let numeric_keys = ["TRACKNUMBER", "DISCNUMBER", "TRACKTOTAL", "DISCTOTAL"];
        for key in numeric_keys {
            if let Some(values) = self.tags.get(key) {
                for value in values {
                    if !is_valid_positive_counter(value) {
                        return Err(FlacSpecError::InvalidNumericTag {
                            name: key.to_owned(),
                            value: value.clone(),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, FlacSpecError> {
        let vendor_bytes = self.vendor.as_bytes();
        if vendor_bytes.len() > MAX_VORBIS_ENTRY_BYTES {
            return Err(FlacSpecError::EntryTooLarge {
                limit: MAX_VORBIS_ENTRY_BYTES,
                actual: vendor_bytes.len(),
            });
        }
        let count = self.entry_count();
        if count > MAX_VORBIS_COMMENT_COUNT {
            return Err(FlacSpecError::CommentCountExceeded {
                limit: MAX_VORBIS_COMMENT_COUNT,
                actual: count,
            });
        }
        let mut total_bytes = 4usize.saturating_add(vendor_bytes.len()).saturating_add(4);
        for (name, values) in &self.tags {
            for value in values {
                let entry_len = name.len().saturating_add(1).saturating_add(value.len());
                if entry_len > MAX_VORBIS_ENTRY_BYTES {
                    return Err(FlacSpecError::EntryTooLarge {
                        limit: MAX_VORBIS_ENTRY_BYTES,
                        actual: entry_len,
                    });
                }
                total_bytes = total_bytes.saturating_add(4).saturating_add(entry_len);
            }
        }
        if total_bytes > MAX_METADATA_BLOCK_LEN {
            return Err(FlacSpecError::BlockTooLarge {
                limit: MAX_METADATA_BLOCK_LEN,
                actual: total_bytes,
            });
        }
        let mut out = Vec::with_capacity(total_bytes);
        out.extend_from_slice(&(vendor_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(vendor_bytes);
        out.extend_from_slice(&(count as u32).to_le_bytes());
        for (name, values) in &self.tags {
            for value in values {
                let entry_len = name.len() + 1 + value.len();
                out.extend_from_slice(&(entry_len as u32).to_le_bytes());
                out.extend_from_slice(name.as_bytes());
                out.push(b'=');
                out.extend_from_slice(value.as_bytes());
            }
        }
        Ok(out)
    }

    pub fn parse(payload: &[u8]) -> Result<Self, FlacSpecError> {
        if payload.len() > MAX_METADATA_BLOCK_LEN {
            return Err(FlacSpecError::BlockTooLarge {
                limit: MAX_METADATA_BLOCK_LEN,
                actual: payload.len(),
            });
        }
        let mut cursor = 0usize;
        let vendor_len = read_u32_le(payload, &mut cursor)? as usize;
        if vendor_len > MAX_VORBIS_ENTRY_BYTES {
            return Err(FlacSpecError::EntryTooLarge {
                limit: MAX_VORBIS_ENTRY_BYTES,
                actual: vendor_len,
            });
        }
        let vendor_raw = read_bytes(payload, &mut cursor, vendor_len)?;
        let vendor =
            std::str::from_utf8(vendor_raw).map_err(|_| FlacSpecError::InvalidUtf8Field {
                field: "厂商标识",
            })?;
        let comment_count = read_u32_le(payload, &mut cursor)? as usize;
        if comment_count > MAX_VORBIS_COMMENT_COUNT {
            return Err(FlacSpecError::CommentCountExceeded {
                limit: MAX_VORBIS_COMMENT_COUNT,
                actual: comment_count,
            });
        }
        let mut block = Self::new(vendor)?;
        for index in 0..comment_count {
            let entry_len = read_u32_le(payload, &mut cursor)? as usize;
            if entry_len > MAX_VORBIS_ENTRY_BYTES {
                return Err(FlacSpecError::EntryTooLarge {
                    limit: MAX_VORBIS_ENTRY_BYTES,
                    actual: entry_len,
                });
            }
            let entry_raw = read_bytes(payload, &mut cursor, entry_len)?;
            let entry =
                std::str::from_utf8(entry_raw).map_err(|_| FlacSpecError::InvalidUtf8Field {
                    field: "用户标签条目",
                })?;
            let (raw_name, value) = entry
                .split_once('=')
                .ok_or(FlacSpecError::MissingEqualsSeparator { index })?;
            block.insert(raw_name, value)?;
        }
        if cursor < payload.len() {
            return Err(FlacSpecError::TrailingBytes {
                remaining: payload.len() - cursor,
            });
        }
        Ok(block)
    }
}

fn validate_and_normalize_field_name(name: &str) -> Result<String, FlacSpecError> {
    if name.is_empty() {
        return Err(FlacSpecError::EmptyFieldName);
    }
    if name.len() > MAX_VORBIS_FIELD_NAME_LEN {
        return Err(FlacSpecError::InvalidFieldName {
            name: name.to_owned(),
        });
    }
    for byte in name.bytes() {
        if !(0x20..=0x7D).contains(&byte) || byte == b'=' {
            return Err(FlacSpecError::InvalidFieldName {
                name: name.to_owned(),
            });
        }
    }
    Ok(name.to_ascii_uppercase())
}

fn is_valid_positive_counter(value: &str) -> bool {
    if let Some((left, right)) = value.split_once('/') {
        parse_positive_u32(left).is_some() && parse_positive_u32(right).is_some()
    } else {
        parse_positive_u32(value).is_some()
    }
}

fn parse_positive_u32(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let parsed = text.parse::<u32>().ok()?;
    if parsed == 0 { None } else { Some(parsed) }
}

fn read_u32_le(data: &[u8], cursor: &mut usize) -> Result<u32, FlacSpecError> {
    let bytes = read_bytes(data, cursor, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_bytes<'a>(
    data: &'a [u8],
    cursor: &mut usize,
    len: usize,
) -> Result<&'a [u8], FlacSpecError> {
    let remaining = data.len().saturating_sub(*cursor);
    if len > remaining {
        return Err(FlacSpecError::UnexpectedEof {
            needed: len,
            remaining,
        });
    }
    let start = *cursor;
    let end = start + len;
    *cursor = end;
    Ok(&data[start..end])
}

#[cfg(test)]
mod tests;
