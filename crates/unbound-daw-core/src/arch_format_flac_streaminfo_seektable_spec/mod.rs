use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const STREAMINFO_PAYLOAD_LEN: usize = 34;
const SEEKPOINT_LEN: usize = 18;
const MD5_SIGNATURE_LEN: usize = 16;
const MIN_BLOCK_SIZE_LOWER: u16 = 16;
const MAX_SAMPLE_RATE_HZ: u32 = 655_350;
const MIN_CHANNELS: u8 = 1;
const MAX_CHANNELS: u8 = 8;
const MIN_BITS_PER_SAMPLE: u8 = 4;
const MAX_BITS_PER_SAMPLE: u8 = 32;
const MAX_TOTAL_SAMPLES: u64 = (1_u64 << 36) - 1;
const PLACEHOLDER_SAMPLE_NUMBER: u64 = u64::MAX;
const BLOCK_TYPE_STREAMINFO: u8 = 0;
const BLOCK_TYPE_SEEKTABLE: u8 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlacMetadataError {
    InvalidStreamInfoLength {
        actual: usize,
    },
    InvalidBlockSizeRange {
        min_block_size: u16,
        max_block_size: u16,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannels {
        channels: u8,
    },
    InvalidBitsPerSample {
        bits_per_sample: u8,
    },
    TotalSamplesOverflow {
        total_samples: u64,
    },
    InvalidMd5Length {
        actual: usize,
    },
    InvalidSeekTableLength {
        actual: usize,
    },
    NonMonotonicSeekSample {
        index: usize,
        previous: u64,
        current: u64,
    },
    NonMonotonicSeekOffset {
        index: usize,
        previous: u64,
        current: u64,
    },
    InvalidPlaceholderPlacement {
        index: usize,
    },
    ZeroFrameSamples {
        index: usize,
    },
    SeekSampleExceedsTotal {
        index: usize,
        sample_number: u64,
        total_samples: u64,
    },
    SeekRangeExceedsTotal {
        index: usize,
        end_sample: u64,
        total_samples: u64,
    },
    DuplicateStreamInfo,
    MissingStreamInfo,
    StreamInfoNotFirst,
    DuplicateSeekTable,
}

impl fmt::Display for FlacMetadataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStreamInfoLength { actual } => {
                write!(
                    f,
                    "STREAMINFO 载荷长度无效：期望 34 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidBlockSizeRange {
                min_block_size,
                max_block_size,
            } => write!(
                f,
                "采样块大小范围无效：最小值 {min_block_size}，最大值 {max_block_size}"
            ),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，必须在 1 至 655350 Hz 之间"
                )
            }
            Self::InvalidChannels { channels } => {
                write!(f, "声道数无效：{channels}，必须在 1 至 8 之间")
            }
            Self::InvalidBitsPerSample { bits_per_sample } => {
                write!(f, "位深度无效：{bits_per_sample} 位，必须在 4 至 32 位之间")
            }
            Self::TotalSamplesOverflow { total_samples } => {
                write!(f, "总采样数越界：{total_samples} 超出 36 位无符号上限")
            }
            Self::InvalidMd5Length { actual } => {
                write!(f, "MD5 签名长度无效：期望 16 字节，实际 {actual} 字节")
            }
            Self::InvalidSeekTableLength { actual } => {
                write!(
                    f,
                    "SEEKTABLE 载荷长度无效：{actual} 字节不是 18 字节的整数倍"
                )
            }
            Self::NonMonotonicSeekSample {
                index,
                previous,
                current,
            } => write!(
                f,
                "SEEKTABLE 第 {index} 项采样编号非严格递增：前项 {previous}，当前 {current}"
            ),
            Self::NonMonotonicSeekOffset {
                index,
                previous,
                current,
            } => write!(
                f,
                "SEEKTABLE 第 {index} 项帧偏移非单调递增：前项 {previous}，当前 {current}"
            ),
            Self::InvalidPlaceholderPlacement { index } => {
                write!(f, "SEEKTABLE 第 {index} 项在占位符之后出现有效索引点")
            }
            Self::ZeroFrameSamples { index } => {
                write!(f, "SEEKTABLE 第 {index} 项目标帧采样数为 0")
            }
            Self::SeekSampleExceedsTotal {
                index,
                sample_number,
                total_samples,
            } => write!(
                f,
                "SEEKTABLE 第 {index} 项起始采样点 {sample_number} 超过总采样数 {total_samples}"
            ),
            Self::SeekRangeExceedsTotal {
                index,
                end_sample,
                total_samples,
            } => write!(
                f,
                "SEEKTABLE 第 {index} 项结束采样点 {end_sample} 超过总采样数 {total_samples}"
            ),
            Self::DuplicateStreamInfo => write!(f, "检测到重复的 STREAMINFO 元数据块"),
            Self::MissingStreamInfo => write!(f, "缺少必需的 STREAMINFO 元数据块"),
            Self::StreamInfoNotFirst => write!(f, "STREAMINFO 必须为首个元数据块"),
            Self::DuplicateSeekTable => write!(f, "检测到重复的 SEEKTABLE 元数据块"),
        }
    }
}

impl core::error::Error for FlacMetadataError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamInfoSpec {
    pub min_block_size: u16,
    pub max_block_size: u16,
    pub min_frame_size: u32,
    pub max_frame_size: u32,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub bits_per_sample: u8,
    pub total_samples: u64,
    pub md5_signature: Vec<u8>,
}

impl StreamInfoSpec {
    pub fn parse(payload: &[u8]) -> Result<Self, FlacMetadataError> {
        if payload.len() != STREAMINFO_PAYLOAD_LEN {
            return Err(FlacMetadataError::InvalidStreamInfoLength {
                actual: payload.len(),
            });
        }
        let min_block_size = u16::from_be_bytes([payload[0], payload[1]]);
        let max_block_size = u16::from_be_bytes([payload[2], payload[3]]);
        let min_frame_size = u32::from_be_bytes([0, payload[4], payload[5], payload[6]]);
        let max_frame_size = u32::from_be_bytes([0, payload[7], payload[8], payload[9]]);
        let packed = u64::from_be_bytes([
            payload[10],
            payload[11],
            payload[12],
            payload[13],
            payload[14],
            payload[15],
            payload[16],
            payload[17],
        ]);
        let sample_rate_hz = (packed >> 44) as u32;
        let channels = (((packed >> 41) & 0x07) as u8) + 1;
        let bits_per_sample = (((packed >> 36) & 0x1F) as u8) + 1;
        let total_samples = packed & MAX_TOTAL_SAMPLES;
        let md5_signature = payload[18..34].to_vec();
        let spec = Self {
            min_block_size,
            max_block_size,
            min_frame_size,
            max_frame_size,
            sample_rate_hz,
            channels,
            bits_per_sample,
            total_samples,
            md5_signature,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), FlacMetadataError> {
        if self.min_block_size < MIN_BLOCK_SIZE_LOWER || self.min_block_size > self.max_block_size {
            return Err(FlacMetadataError::InvalidBlockSizeRange {
                min_block_size: self.min_block_size,
                max_block_size: self.max_block_size,
            });
        }
        if self.sample_rate_hz == 0 || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(FlacMetadataError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&self.channels) {
            return Err(FlacMetadataError::InvalidChannels {
                channels: self.channels,
            });
        }
        if !(MIN_BITS_PER_SAMPLE..=MAX_BITS_PER_SAMPLE).contains(&self.bits_per_sample) {
            return Err(FlacMetadataError::InvalidBitsPerSample {
                bits_per_sample: self.bits_per_sample,
            });
        }
        if self.total_samples > MAX_TOTAL_SAMPLES {
            return Err(FlacMetadataError::TotalSamplesOverflow {
                total_samples: self.total_samples,
            });
        }
        validate_md5_length(&self.md5_signature)?;
        Ok(())
    }

    pub fn has_known_total_samples(&self) -> bool {
        self.total_samples > 0
    }

    pub fn is_md5_unset(&self) -> bool {
        self.md5_signature.iter().all(|byte| *byte == 0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeekPointSpec {
    pub sample_number: u64,
    pub stream_offset: u64,
    pub frame_samples: u16,
}

impl SeekPointSpec {
    pub fn is_placeholder(&self) -> bool {
        self.sample_number == PLACEHOLDER_SAMPLE_NUMBER
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeekTableSpec {
    pub points: Vec<SeekPointSpec>,
}

impl SeekTableSpec {
    pub fn parse(payload: &[u8]) -> Result<Self, FlacMetadataError> {
        if !payload.len().is_multiple_of(SEEKPOINT_LEN) {
            return Err(FlacMetadataError::InvalidSeekTableLength {
                actual: payload.len(),
            });
        }
        let mut points = Vec::with_capacity(payload.len() / SEEKPOINT_LEN);
        let mut offset = 0_usize;
        while offset < payload.len() {
            let chunk = &payload[offset..offset + SEEKPOINT_LEN];
            let sample_number = u64::from_be_bytes([
                chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
            ]);
            let stream_offset = u64::from_be_bytes([
                chunk[8], chunk[9], chunk[10], chunk[11], chunk[12], chunk[13], chunk[14],
                chunk[15],
            ]);
            let frame_samples = u16::from_be_bytes([chunk[16], chunk[17]]);
            points.push(SeekPointSpec {
                sample_number,
                stream_offset,
                frame_samples,
            });
            offset += SEEKPOINT_LEN;
        }
        validate_seek_monotonicity(&points)?;
        Ok(Self { points })
    }

    pub fn validate(&self, stream_info: &StreamInfoSpec) -> Result<(), FlacMetadataError> {
        stream_info.validate()?;
        validate_seek_monotonicity(&self.points)?;
        if stream_info.has_known_total_samples() {
            for (index, point) in self.points.iter().enumerate() {
                if point.is_placeholder() {
                    continue;
                }
                if point.sample_number >= stream_info.total_samples {
                    return Err(FlacMetadataError::SeekSampleExceedsTotal {
                        index,
                        sample_number: point.sample_number,
                        total_samples: stream_info.total_samples,
                    });
                }
                let end_sample = point
                    .sample_number
                    .saturating_add(u64::from(point.frame_samples));
                if end_sample > stream_info.total_samples {
                    return Err(FlacMetadataError::SeekRangeExceedsTotal {
                        index,
                        end_sample,
                        total_samples: stream_info.total_samples,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn active_point_count(&self) -> usize {
        self.points
            .iter()
            .filter(|point| !point.is_placeholder())
            .count()
    }

    pub fn placeholder_count(&self) -> usize {
        self.points
            .iter()
            .filter(|point| point.is_placeholder())
            .count()
    }

    pub fn sample_to_offset_index(&self) -> BTreeMap<u64, u64> {
        let mut index = BTreeMap::new();
        for point in &self.points {
            if !point.is_placeholder() {
                index.insert(point.sample_number, point.stream_offset);
            }
        }
        index
    }

    pub fn unique_offsets(&self) -> BTreeSet<u64> {
        self.points
            .iter()
            .filter(|point| !point.is_placeholder())
            .map(|point| point.stream_offset)
            .collect()
    }

    pub fn lookup_floor(&self, target_sample: u64) -> Option<&SeekPointSpec> {
        let mut best: Option<&SeekPointSpec> = None;
        for point in &self.points {
            if point.is_placeholder() {
                continue;
            }
            if point.sample_number <= target_sample {
                best = Some(point);
            } else {
                break;
            }
        }
        best
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlacAuditReport {
    pub stream_info: StreamInfoSpec,
    pub seek_table: Option<SeekTableSpec>,
    pub total_blocks: usize,
    pub active_seek_points: usize,
    pub placeholder_seek_points: usize,
    pub md5_length_valid: bool,
    pub total_samples_known: bool,
    pub block_type_counts: BTreeMap<u8, usize>,
}

pub fn validate_md5_length(md5: &[u8]) -> Result<(), FlacMetadataError> {
    if md5.len() != MD5_SIGNATURE_LEN {
        return Err(FlacMetadataError::InvalidMd5Length { actual: md5.len() });
    }
    Ok(())
}

pub fn validate_seek_monotonicity(points: &[SeekPointSpec]) -> Result<(), FlacMetadataError> {
    let mut seen_placeholder = false;
    let mut previous_active: Option<(u64, u64)> = None;
    for (index, point) in points.iter().enumerate() {
        if point.is_placeholder() {
            seen_placeholder = true;
            continue;
        }
        if seen_placeholder {
            return Err(FlacMetadataError::InvalidPlaceholderPlacement { index });
        }
        if point.frame_samples == 0 {
            return Err(FlacMetadataError::ZeroFrameSamples { index });
        }
        if let Some((prev_sample, prev_offset)) = previous_active {
            if point.sample_number <= prev_sample {
                return Err(FlacMetadataError::NonMonotonicSeekSample {
                    index,
                    previous: prev_sample,
                    current: point.sample_number,
                });
            }
            if point.stream_offset < prev_offset {
                return Err(FlacMetadataError::NonMonotonicSeekOffset {
                    index,
                    previous: prev_offset,
                    current: point.stream_offset,
                });
            }
        }
        previous_active = Some((point.sample_number, point.stream_offset));
    }
    Ok(())
}

pub fn audit_flac_metadata_blocks(
    blocks: &[(u8, &[u8])],
) -> Result<FlacAuditReport, FlacMetadataError> {
    if blocks.is_empty() {
        return Err(FlacMetadataError::MissingStreamInfo);
    }
    if blocks[0].0 != BLOCK_TYPE_STREAMINFO {
        return Err(FlacMetadataError::StreamInfoNotFirst);
    }

    let mut block_type_counts = BTreeMap::new();
    let mut stream_info: Option<StreamInfoSpec> = None;
    let mut seek_table: Option<SeekTableSpec> = None;

    for (index, (block_type, payload)) in blocks.iter().enumerate() {
        *block_type_counts.entry(*block_type).or_insert(0) += 1;
        match *block_type {
            BLOCK_TYPE_STREAMINFO => {
                if index != 0 {
                    return Err(FlacMetadataError::DuplicateStreamInfo);
                }
                stream_info = Some(StreamInfoSpec::parse(payload)?);
            }
            BLOCK_TYPE_SEEKTABLE => {
                if seek_table.is_some() {
                    return Err(FlacMetadataError::DuplicateSeekTable);
                }
                seek_table = Some(SeekTableSpec::parse(payload)?);
            }
            _ => {}
        }
    }

    let Some(info) = stream_info else {
        return Err(FlacMetadataError::MissingStreamInfo);
    };

    let (active_seek_points, placeholder_seek_points) = if let Some(ref table) = seek_table {
        table.validate(&info)?;
        (table.active_point_count(), table.placeholder_count())
    } else {
        (0, 0)
    };

    Ok(FlacAuditReport {
        md5_length_valid: info.md5_signature.len() == MD5_SIGNATURE_LEN,
        total_samples_known: info.has_known_total_samples(),
        stream_info: info,
        seek_table,
        total_blocks: blocks.len(),
        active_seek_points,
        placeholder_seek_points,
        block_type_counts,
    })
}

#[cfg(test)]
mod tests;
