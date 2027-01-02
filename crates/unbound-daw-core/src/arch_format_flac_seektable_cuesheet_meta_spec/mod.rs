use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const BLOCK_TYPE_SEEKTABLE: u8 = 3;
const BLOCK_TYPE_CUESHEET: u8 = 5;
const SEEK_POINT_SIZE: usize = 18;
const PLACEHOLDER_SAMPLE: u64 = u64::MAX;
const CUE_HEADER_SIZE: usize = 396;
const CUE_MCN_LEN: usize = 128;
const CUE_RESERVED_HEADER_LEN: usize = 258;
const CUE_TRACK_HEADER_SIZE: usize = 36;
const CUE_ISRC_LEN: usize = 12;
const CUE_TRACK_RESERVED_LEN: usize = 13;
const CUE_INDEX_SIZE: usize = 12;
const CD_SAMPLE_RATE: u32 = 44_100;
const CD_LEAD_IN_MIN_SAMPLES: u64 = 88_200;
const CD_SECTOR_SAMPLES: u64 = 588;
const CD_MAX_TRACKS: usize = 100;
const CD_MAX_REGULAR_TRACK: u8 = 99;
const CD_LEAD_OUT_TRACK: u8 = 170;
const NON_CD_LEAD_OUT_TRACK: u8 = 255;
const CD_MAX_INDICES: usize = 100;
const BASIS_POINTS_FULL: u32 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetadataBlockKind {
    SeekTable,
    CueSheet,
    Other(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetadataBlockHeader {
    pub is_last: bool,
    pub block_type: u8,
    pub length: u32,
}

impl MetadataBlockHeader {
    pub fn kind(&self) -> MetadataBlockKind {
        match self.block_type {
            BLOCK_TYPE_SEEKTABLE => MetadataBlockKind::SeekTable,
            BLOCK_TYPE_CUESHEET => MetadataBlockKind::CueSheet,
            other => MetadataBlockKind::Other(other),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlacStreamContext {
    pub sample_rate: u32,
    pub total_samples: u64,
    pub min_block_size: u16,
    pub max_block_size: u16,
    pub audio_data_len: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeekPoint {
    pub sample_number: u64,
    pub stream_offset: u64,
    pub frame_samples: u16,
}

impl SeekPoint {
    pub fn is_placeholder(&self) -> bool {
        self.sample_number == PLACEHOLDER_SAMPLE
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeekTableBlock {
    pub points: Vec<SeekPoint>,
    pub placeholder_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CueSheetIndexPoint {
    pub offset: u64,
    pub number: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CueSheetTrack {
    pub track_offset: u64,
    pub track_number: u8,
    pub isrc: String,
    pub is_non_audio: bool,
    pub pre_emphasis: bool,
    pub indices: Vec<CueSheetIndexPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CueSheetBlock {
    pub media_catalog_number: String,
    pub lead_in_samples: u64,
    pub is_compact_disc: bool,
    pub tracks: Vec<CueSheetTrack>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeekTableAuditSummary {
    pub total_points: usize,
    pub valid_points: usize,
    pub placeholder_count: usize,
    pub first_sample: Option<u64>,
    pub last_sample: Option<u64>,
    pub max_frame_samples: u16,
    pub coverage_ratio_bps: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CueSheetAuditSummary {
    pub is_compact_disc: bool,
    pub track_count: usize,
    pub audio_track_count: usize,
    pub index_point_count: usize,
    pub lead_out_offset: Option<u64>,
    pub track_numbers: BTreeSet<u8>,
    pub indices_per_track: BTreeMap<u8, usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombinedMetaAuditReport {
    pub seek_table: SeekTableAuditSummary,
    pub cue_sheet: CueSheetAuditSummary,
    pub nearest_seek_by_track: BTreeMap<u8, Option<u64>>,
    pub aligned_tracks: BTreeSet<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FlacMetaSpecError {
    HeaderTruncated {
        actual: usize,
    },
    UnexpectedBlockType {
        expected: u8,
        actual: u8,
    },
    SeekTableLengthInvalid {
        actual: usize,
    },
    SeekPointAfterPlaceholder {
        index: usize,
    },
    SeekSampleNotIncreasing {
        index: usize,
        prev: u64,
        curr: u64,
    },
    SeekOffsetNotIncreasing {
        index: usize,
        prev: u64,
        curr: u64,
    },
    SeekFrameSamplesZero {
        index: usize,
    },
    SeekFrameSamplesExceedsMax {
        index: usize,
        frame_samples: u16,
        max_block_size: u16,
    },
    SeekSampleOutOfRange {
        index: usize,
        sample_number: u64,
        total_samples: u64,
    },
    SeekFrameEndOutOfRange {
        index: usize,
        sample_end: u64,
        total_samples: u64,
    },
    SeekOffsetOutOfRange {
        index: usize,
        stream_offset: u64,
        audio_data_len: u64,
    },
    SeekOverflow {
        index: usize,
    },
    CueHeaderTruncated {
        actual: usize,
    },
    CueCatalogInvalid {
        offset: usize,
        byte: u8,
    },
    CueCatalogTrailingNonZero {
        offset: usize,
    },
    CueReservedHeaderNonZero {
        offset: usize,
    },
    CueTrackCountEmpty,
    CueTrackCountExceedsCdLimit {
        actual: usize,
    },
    CueTrackTruncated {
        track_index: usize,
        remaining: usize,
    },
    CueTrackIsrcInvalid {
        track_number: u8,
        offset: usize,
        byte: u8,
    },
    CueTrackFlagsReservedNonZero {
        track_number: u8,
        flags: u8,
    },
    CueTrackReservedNonZero {
        track_number: u8,
        offset: usize,
    },
    CueIndexTruncated {
        track_number: u8,
        index_pos: usize,
        remaining: usize,
    },
    CueIndexReservedNonZero {
        track_number: u8,
        index_pos: usize,
        offset: usize,
    },
    CueTrailingBytes {
        count: usize,
    },
    CueCdSampleRateInvalid {
        actual: u32,
    },
    CueCdLeadInTooShort {
        actual: u64,
    },
    CueCdOffsetNotAligned {
        track_number: u8,
        offset: u64,
    },
    CueCdIndexOffsetNotAligned {
        track_number: u8,
        index_number: u8,
        offset: u64,
    },
    CueDuplicateTrackNumber {
        track_number: u8,
    },
    CueTrackNumberOutOfRange {
        track_number: u8,
    },
    CueLeadOutMissingOrNotLast {
        expected: u8,
    },
    CueLeadOutHasIndices {
        track_number: u8,
        count: usize,
    },
    CueLeadOutOffsetMismatch {
        actual: u64,
        total_samples: u64,
    },
    CueTrackOffsetNotIncreasing {
        track_number: u8,
        prev: u64,
        curr: u64,
    },
    CueTrackHasNoIndices {
        track_number: u8,
    },
    CueCdIndexCountExceedsLimit {
        track_number: u8,
        count: usize,
    },
    CueDuplicateIndexNumber {
        track_number: u8,
        index_number: u8,
    },
    CueIndexNumberNotIncreasing {
        track_number: u8,
        prev: u8,
        curr: u8,
    },
    CueIndexOffsetNotIncreasing {
        track_number: u8,
        prev: u64,
        curr: u64,
    },
    CueCdFirstIndexInvalid {
        track_number: u8,
        index_number: u8,
    },
    CueIndexEndOutOfRange {
        track_number: u8,
        index_number: u8,
        sample_pos: u64,
        total_samples: u64,
    },
    CueSampleOverflow {
        track_number: u8,
        index_number: u8,
    },
    CueLeadOutIsrcNotEmpty {
        track_number: u8,
    },
}

impl fmt::Display for FlacMetaSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HeaderTruncated { actual } => {
                write!(f, "元数据块头部长度不足，期望 4 字节，实际 {actual} 字节")
            }
            Self::UnexpectedBlockType { expected, actual } => {
                write!(f, "元数据块类型不匹配，期望 {expected}，实际 {actual}")
            }
            Self::SeekTableLengthInvalid { actual } => {
                write!(f, "SEEKTABLE 负载长度 {actual} 不是 18 字节的整数倍")
            }
            Self::SeekPointAfterPlaceholder { index } => {
                write!(f, "SEEKTABLE 第 {index} 项在占位符之后出现有效定位点")
            }
            Self::SeekSampleNotIncreasing { index, prev, curr } => {
                write!(
                    f,
                    "SEEKTABLE 第 {index} 项采样位置未严格递增：{prev} -> {curr}"
                )
            }
            Self::SeekOffsetNotIncreasing { index, prev, curr } => {
                write!(
                    f,
                    "SEEKTABLE 第 {index} 项字节偏移未严格递增：{prev} -> {curr}"
                )
            }
            Self::SeekFrameSamplesZero { index } => {
                write!(f, "SEEKTABLE 第 {index} 项帧采样数不能为 0")
            }
            Self::SeekFrameSamplesExceedsMax {
                index,
                frame_samples,
                max_block_size,
            } => {
                write!(
                    f,
                    "SEEKTABLE 第 {index} 项帧采样数 {frame_samples} 超过最大块大小 {max_block_size}"
                )
            }
            Self::SeekSampleOutOfRange {
                index,
                sample_number,
                total_samples,
            } => {
                write!(
                    f,
                    "SEEKTABLE 第 {index} 项采样位置 {sample_number} 超出总采样数 {total_samples}"
                )
            }
            Self::SeekFrameEndOutOfRange {
                index,
                sample_end,
                total_samples,
            } => {
                write!(
                    f,
                    "SEEKTABLE 第 {index} 项帧结束采样 {sample_end} 超出总采样数 {total_samples}"
                )
            }
            Self::SeekOffsetOutOfRange {
                index,
                stream_offset,
                audio_data_len,
            } => {
                write!(
                    f,
                    "SEEKTABLE 第 {index} 项字节偏移 {stream_offset} 超出音频流长度 {audio_data_len}"
                )
            }
            Self::SeekOverflow { index } => {
                write!(f, "SEEKTABLE 第 {index} 项采样区间计算溢出")
            }
            Self::CueHeaderTruncated { actual } => {
                write!(
                    f,
                    "CUESHEET 头部长度不足，期望至少 {CUE_HEADER_SIZE} 字节，实际 {actual} 字节"
                )
            }
            Self::CueCatalogInvalid { offset, byte } => {
                write!(
                    f,
                    "CUESHEET 媒体目录号偏移 {offset} 包含非法字符字节 0x{byte:02X}"
                )
            }
            Self::CueCatalogTrailingNonZero { offset } => {
                write!(
                    f,
                    "CUESHEET 媒体目录号在终止空字节后存在非零字节，偏移 {offset}"
                )
            }
            Self::CueReservedHeaderNonZero { offset } => {
                write!(f, "CUESHEET 头部保留字段存在非零字节，偏移 {offset}")
            }
            Self::CueTrackCountEmpty => write!(f, "CUESHEET 音轨数量不能为 0"),
            Self::CueTrackCountExceedsCdLimit { actual } => {
                write!(
                    f,
                    "CD 规格 CUESHEET 音轨数量 {actual} 超过上限 {CD_MAX_TRACKS}"
                )
            }
            Self::CueTrackTruncated {
                track_index,
                remaining,
            } => {
                write!(
                    f,
                    "CUESHEET 第 {track_index} 条音轨头部数据被截断，剩余 {remaining} 字节"
                )
            }
            Self::CueTrackIsrcInvalid {
                track_number,
                offset,
                byte,
            } => {
                write!(
                    f,
                    "CUESHEET 音轨 {track_number} 的 ISRC 偏移 {offset} 包含非法字节 0x{byte:02X}"
                )
            }
            Self::CueTrackFlagsReservedNonZero {
                track_number,
                flags,
            } => {
                write!(
                    f,
                    "CUESHEET 音轨 {track_number} 标志位保留位非零：0x{flags:02X}"
                )
            }
            Self::CueTrackReservedNonZero {
                track_number,
                offset,
            } => {
                write!(
                    f,
                    "CUESHEET 音轨 {track_number} 保留字段存在非零字节，偏移 {offset}"
                )
            }
            Self::CueIndexTruncated {
                track_number,
                index_pos,
                remaining,
            } => {
                write!(
                    f,
                    "CUESHEET 音轨 {track_number} 第 {index_pos} 个索引点数据截断，剩余 {remaining} 字节"
                )
            }
            Self::CueIndexReservedNonZero {
                track_number,
                index_pos,
                offset,
            } => {
                write!(
                    f,
                    "CUESHEET 音轨 {track_number} 第 {index_pos} 个索引点保留字段非零，偏移 {offset}"
                )
            }
            Self::CueTrailingBytes { count } => {
                write!(f, "CUESHEET 负载末尾存在 {count} 字节未解析数据")
            }
            Self::CueCdSampleRateInvalid { actual } => {
                write!(
                    f,
                    "CD 规格 CUESHEET 要求采样率为 {CD_SAMPLE_RATE} Hz，实际 {actual} Hz"
                )
            }
            Self::CueCdLeadInTooShort { actual } => {
                write!(
                    f,
                    "CD 规格 CUESHEET 前导区采样数 {actual} 低于最小值 {CD_LEAD_IN_MIN_SAMPLES}"
                )
            }
            Self::CueCdOffsetNotAligned {
                track_number,
                offset,
            } => {
                write!(
                    f,
                    "CD 规格音轨 {track_number} 采样偏移 {offset} 未按 {CD_SECTOR_SAMPLES} 对齐"
                )
            }
            Self::CueCdIndexOffsetNotAligned {
                track_number,
                index_number,
                offset,
            } => {
                write!(
                    f,
                    "CD 规格音轨 {track_number} 索引 {index_number} 采样偏移 {offset} 未按 {CD_SECTOR_SAMPLES} 对齐"
                )
            }
            Self::CueDuplicateTrackNumber { track_number } => {
                write!(f, "CUESHEET 存在重复音轨号 {track_number}")
            }
            Self::CueTrackNumberOutOfRange { track_number } => {
                write!(f, "CD 规格 CUESHEET 音轨号 {track_number} 超出合法范围")
            }
            Self::CueLeadOutMissingOrNotLast { expected } => {
                write!(f, "CUESHEET 末尾缺少引出音轨，期望音轨号 {expected}")
            }
            Self::CueLeadOutHasIndices {
                track_number,
                count,
            } => {
                write!(
                    f,
                    "CUESHEET 引出音轨 {track_number} 不应包含索引点，实际 {count} 个"
                )
            }
            Self::CueLeadOutOffsetMismatch {
                actual,
                total_samples,
            } => {
                write!(
                    f,
                    "CUESHEET 引出音轨偏移 {actual} 与总采样数 {total_samples} 不一致"
                )
            }
            Self::CueTrackOffsetNotIncreasing {
                track_number,
                prev,
                curr,
            } => {
                write!(
                    f,
                    "CUESHEET 音轨 {track_number} 采样偏移未严格递增：{prev} -> {curr}"
                )
            }
            Self::CueTrackHasNoIndices { track_number } => {
                write!(f, "CUESHEET 常规音轨 {track_number} 至少需要 1 个索引点")
            }
            Self::CueCdIndexCountExceedsLimit {
                track_number,
                count,
            } => {
                write!(
                    f,
                    "CD 规格音轨 {track_number} 索引点数量 {count} 超过上限 {CD_MAX_INDICES}"
                )
            }
            Self::CueDuplicateIndexNumber {
                track_number,
                index_number,
            } => {
                write!(
                    f,
                    "CUESHEET 音轨 {track_number} 存在重复索引号 {index_number}"
                )
            }
            Self::CueIndexNumberNotIncreasing {
                track_number,
                prev,
                curr,
            } => {
                write!(
                    f,
                    "CUESHEET 音轨 {track_number} 索引号未严格递增：{prev} -> {curr}"
                )
            }
            Self::CueIndexOffsetNotIncreasing {
                track_number,
                prev,
                curr,
            } => {
                write!(
                    f,
                    "CUESHEET 音轨 {track_number} 索引偏移未严格递增：{prev} -> {curr}"
                )
            }
            Self::CueCdFirstIndexInvalid {
                track_number,
                index_number,
            } => {
                write!(
                    f,
                    "CD 规格音轨 {track_number} 首个索引号必须为 0 或 1，实际 {index_number}"
                )
            }
            Self::CueIndexEndOutOfRange {
                track_number,
                index_number,
                sample_pos,
                total_samples,
            } => {
                write!(
                    f,
                    "CUESHEET 音轨 {track_number} 索引 {index_number} 位置 {sample_pos} 超出总采样数 {total_samples}"
                )
            }
            Self::CueSampleOverflow {
                track_number,
                index_number,
            } => {
                write!(
                    f,
                    "CUESHEET 音轨 {track_number} 索引 {index_number} 采样偏移计算溢出"
                )
            }
            Self::CueLeadOutIsrcNotEmpty { track_number } => {
                write!(f, "CUESHEET 引出音轨 {track_number} 的 ISRC 必须为空")
            }
        }
    }
}

pub fn parse_metadata_block_header(bytes: &[u8]) -> Result<MetadataBlockHeader, FlacMetaSpecError> {
    if bytes.len() < 4 {
        return Err(FlacMetaSpecError::HeaderTruncated {
            actual: bytes.len(),
        });
    }
    let is_last = (bytes[0] & 0x80) != 0;
    let block_type = bytes[0] & 0x7F;
    let length = ((bytes[1] as u32) << 16) | ((bytes[2] as u32) << 8) | (bytes[3] as u32);
    Ok(MetadataBlockHeader {
        is_last,
        block_type,
        length,
    })
}

pub fn parse_seektable(payload: &[u8]) -> Result<SeekTableBlock, FlacMetaSpecError> {
    if !payload.len().is_multiple_of(SEEK_POINT_SIZE) {
        return Err(FlacMetaSpecError::SeekTableLengthInvalid {
            actual: payload.len(),
        });
    }
    let count = payload.len() / SEEK_POINT_SIZE;
    let mut points = Vec::with_capacity(count);
    let mut placeholder_count = 0usize;
    let mut cursor = 0usize;
    while cursor < payload.len() {
        let sample_number = read_u64_be(payload, cursor);
        let stream_offset = read_u64_be(payload, cursor + 8);
        let frame_samples = read_u16_be(payload, cursor + 16);
        let point = SeekPoint {
            sample_number,
            stream_offset,
            frame_samples,
        };
        if point.is_placeholder() {
            placeholder_count += 1;
        }
        points.push(point);
        cursor += SEEK_POINT_SIZE;
    }
    Ok(SeekTableBlock {
        points,
        placeholder_count,
    })
}

pub fn validate_seektable(
    table: &SeekTableBlock,
    ctx: &FlacStreamContext,
) -> Result<SeekTableAuditSummary, FlacMetaSpecError> {
    let mut seen_placeholder = false;
    let mut prev_sample: Option<u64> = None;
    let mut prev_offset: Option<u64> = None;
    let mut first_sample: Option<u64> = None;
    let mut last_sample: Option<u64> = None;
    let mut valid_points = 0usize;
    let mut placeholder_count = 0usize;
    let mut max_frame_samples = 0u16;

    for (index, point) in table.points.iter().enumerate() {
        if point.is_placeholder() {
            seen_placeholder = true;
            placeholder_count += 1;
            continue;
        }
        if seen_placeholder {
            return Err(FlacMetaSpecError::SeekPointAfterPlaceholder { index });
        }
        if point.frame_samples == 0 {
            return Err(FlacMetaSpecError::SeekFrameSamplesZero { index });
        }
        if ctx.max_block_size > 0 && point.frame_samples > ctx.max_block_size {
            return Err(FlacMetaSpecError::SeekFrameSamplesExceedsMax {
                index,
                frame_samples: point.frame_samples,
                max_block_size: ctx.max_block_size,
            });
        }
        if let Some(prev) = prev_sample
            && point.sample_number <= prev
        {
            return Err(FlacMetaSpecError::SeekSampleNotIncreasing {
                index,
                prev,
                curr: point.sample_number,
            });
        }
        if let Some(prev) = prev_offset
            && point.stream_offset <= prev
        {
            return Err(FlacMetaSpecError::SeekOffsetNotIncreasing {
                index,
                prev,
                curr: point.stream_offset,
            });
        }
        if ctx.total_samples > 0 {
            if point.sample_number >= ctx.total_samples {
                return Err(FlacMetaSpecError::SeekSampleOutOfRange {
                    index,
                    sample_number: point.sample_number,
                    total_samples: ctx.total_samples,
                });
            }
            let sample_end = point
                .sample_number
                .checked_add(point.frame_samples as u64)
                .ok_or(FlacMetaSpecError::SeekOverflow { index })?;
            if sample_end > ctx.total_samples {
                return Err(FlacMetaSpecError::SeekFrameEndOutOfRange {
                    index,
                    sample_end,
                    total_samples: ctx.total_samples,
                });
            }
        }
        if let Some(audio_data_len) = ctx.audio_data_len
            && point.stream_offset >= audio_data_len
        {
            return Err(FlacMetaSpecError::SeekOffsetOutOfRange {
                index,
                stream_offset: point.stream_offset,
                audio_data_len,
            });
        }
        if first_sample.is_none() {
            first_sample = Some(point.sample_number);
        }
        last_sample = Some(point.sample_number);
        prev_sample = Some(point.sample_number);
        prev_offset = Some(point.stream_offset);
        if point.frame_samples > max_frame_samples {
            max_frame_samples = point.frame_samples;
        }
        valid_points += 1;
    }

    let coverage_ratio_bps = match (ctx.total_samples, first_sample, last_sample) {
        (total, Some(first), Some(last)) if total > 0 && last >= first => {
            let span = last.saturating_sub(first);
            let scaled = (span as u128).saturating_mul(BASIS_POINTS_FULL as u128) / (total as u128);
            scaled.min(BASIS_POINTS_FULL as u128) as u32
        }
        _ => 0,
    };

    Ok(SeekTableAuditSummary {
        total_points: table.points.len(),
        valid_points,
        placeholder_count,
        first_sample,
        last_sample,
        max_frame_samples,
        coverage_ratio_bps,
    })
}

pub fn locate_seek_point(table: &SeekTableBlock, target_sample: u64) -> Option<SeekPoint> {
    let mut best: Option<SeekPoint> = None;
    for point in &table.points {
        if point.is_placeholder() {
            break;
        }
        if point.sample_number <= target_sample {
            best = Some(*point);
        } else {
            break;
        }
    }
    best
}

pub fn parse_cuesheet(payload: &[u8]) -> Result<CueSheetBlock, FlacMetaSpecError> {
    if payload.len() < CUE_HEADER_SIZE {
        return Err(FlacMetaSpecError::CueHeaderTruncated {
            actual: payload.len(),
        });
    }
    let media_catalog_number = parse_mcn(&payload[0..CUE_MCN_LEN])?;
    let lead_in_samples = read_u64_be(payload, 128);
    let flags_byte = payload[136];
    let is_compact_disc = (flags_byte & 0x80) != 0;
    if (flags_byte & 0x7F) != 0 {
        return Err(FlacMetaSpecError::CueReservedHeaderNonZero { offset: 136 });
    }
    for (rel, byte) in payload[137..137 + CUE_RESERVED_HEADER_LEN]
        .iter()
        .enumerate()
    {
        if *byte != 0 {
            return Err(FlacMetaSpecError::CueReservedHeaderNonZero { offset: 137 + rel });
        }
    }
    let track_count = payload[395] as usize;
    if track_count == 0 {
        return Err(FlacMetaSpecError::CueTrackCountEmpty);
    }
    if is_compact_disc && track_count > CD_MAX_TRACKS {
        return Err(FlacMetaSpecError::CueTrackCountExceedsCdLimit {
            actual: track_count,
        });
    }

    let mut cursor = CUE_HEADER_SIZE;
    let mut tracks = Vec::with_capacity(track_count);
    for track_index in 0..track_count {
        let remaining = payload.len().saturating_sub(cursor);
        if remaining < CUE_TRACK_HEADER_SIZE {
            return Err(FlacMetaSpecError::CueTrackTruncated {
                track_index,
                remaining,
            });
        }
        let track_offset = read_u64_be(payload, cursor);
        let track_number = payload[cursor + 8];
        let isrc = parse_isrc(
            track_number,
            &payload[cursor + 9..cursor + 9 + CUE_ISRC_LEN],
        )?;
        let track_flags = payload[cursor + 21];
        if (track_flags & 0x3F) != 0 {
            return Err(FlacMetaSpecError::CueTrackFlagsReservedNonZero {
                track_number,
                flags: track_flags,
            });
        }
        let is_non_audio = (track_flags & 0x80) != 0;
        let pre_emphasis = (track_flags & 0x40) != 0;
        for (rel, byte) in payload[cursor + 22..cursor + 22 + CUE_TRACK_RESERVED_LEN]
            .iter()
            .enumerate()
        {
            if *byte != 0 {
                return Err(FlacMetaSpecError::CueTrackReservedNonZero {
                    track_number,
                    offset: rel,
                });
            }
        }
        let num_indices = payload[cursor + 35] as usize;
        cursor += CUE_TRACK_HEADER_SIZE;

        let mut indices = Vec::with_capacity(num_indices);
        for index_pos in 0..num_indices {
            let rem = payload.len().saturating_sub(cursor);
            if rem < CUE_INDEX_SIZE {
                return Err(FlacMetaSpecError::CueIndexTruncated {
                    track_number,
                    index_pos,
                    remaining: rem,
                });
            }
            let offset = read_u64_be(payload, cursor);
            let number = payload[cursor + 8];
            for (rel, byte) in payload[cursor + 9..cursor + 12].iter().enumerate() {
                if *byte != 0 {
                    return Err(FlacMetaSpecError::CueIndexReservedNonZero {
                        track_number,
                        index_pos,
                        offset: rel,
                    });
                }
            }
            indices.push(CueSheetIndexPoint { offset, number });
            cursor += CUE_INDEX_SIZE;
        }
        tracks.push(CueSheetTrack {
            track_offset,
            track_number,
            isrc,
            is_non_audio,
            pre_emphasis,
            indices,
        });
    }

    if cursor != payload.len() {
        return Err(FlacMetaSpecError::CueTrailingBytes {
            count: payload.len() - cursor,
        });
    }

    Ok(CueSheetBlock {
        media_catalog_number,
        lead_in_samples,
        is_compact_disc,
        tracks,
    })
}

pub fn validate_cuesheet(
    sheet: &CueSheetBlock,
    ctx: &FlacStreamContext,
) -> Result<CueSheetAuditSummary, FlacMetaSpecError> {
    if sheet.tracks.is_empty() {
        return Err(FlacMetaSpecError::CueTrackCountEmpty);
    }
    if sheet.is_compact_disc {
        if ctx.sample_rate > 0 && ctx.sample_rate != CD_SAMPLE_RATE {
            return Err(FlacMetaSpecError::CueCdSampleRateInvalid {
                actual: ctx.sample_rate,
            });
        }
        if sheet.lead_in_samples < CD_LEAD_IN_MIN_SAMPLES {
            return Err(FlacMetaSpecError::CueCdLeadInTooShort {
                actual: sheet.lead_in_samples,
            });
        }
        if sheet.tracks.len() > CD_MAX_TRACKS {
            return Err(FlacMetaSpecError::CueTrackCountExceedsCdLimit {
                actual: sheet.tracks.len(),
            });
        }
    }

    let expected_lead_out = if sheet.is_compact_disc {
        CD_LEAD_OUT_TRACK
    } else {
        NON_CD_LEAD_OUT_TRACK
    };

    let mut seen_tracks = BTreeSet::new();
    let mut indices_per_track = BTreeMap::new();
    let mut prev_track_offset: Option<u64> = None;
    let mut audio_track_count = 0usize;
    let mut index_point_count = 0usize;
    let mut lead_out_offset = None;

    for (pos, track) in sheet.tracks.iter().enumerate() {
        let is_last = pos + 1 == sheet.tracks.len();
        if !seen_tracks.insert(track.track_number) {
            return Err(FlacMetaSpecError::CueDuplicateTrackNumber {
                track_number: track.track_number,
            });
        }
        if sheet.is_compact_disc && !track.track_offset.is_multiple_of(CD_SECTOR_SAMPLES) {
            return Err(FlacMetaSpecError::CueCdOffsetNotAligned {
                track_number: track.track_number,
                offset: track.track_offset,
            });
        }
        if let Some(prev) = prev_track_offset
            && track.track_offset <= prev
        {
            return Err(FlacMetaSpecError::CueTrackOffsetNotIncreasing {
                track_number: track.track_number,
                prev,
                curr: track.track_offset,
            });
        }
        prev_track_offset = Some(track.track_offset);

        if is_last {
            if track.track_number != expected_lead_out {
                return Err(FlacMetaSpecError::CueLeadOutMissingOrNotLast {
                    expected: expected_lead_out,
                });
            }
            if !track.indices.is_empty() {
                return Err(FlacMetaSpecError::CueLeadOutHasIndices {
                    track_number: track.track_number,
                    count: track.indices.len(),
                });
            }
            if !track.isrc.is_empty() {
                return Err(FlacMetaSpecError::CueLeadOutIsrcNotEmpty {
                    track_number: track.track_number,
                });
            }
            if ctx.total_samples > 0 && track.track_offset != ctx.total_samples {
                return Err(FlacMetaSpecError::CueLeadOutOffsetMismatch {
                    actual: track.track_offset,
                    total_samples: ctx.total_samples,
                });
            }
            lead_out_offset = Some(track.track_offset);
            indices_per_track.insert(track.track_number, 0);
            continue;
        }

        if sheet.is_compact_disc
            && (track.track_number == 0 || track.track_number > CD_MAX_REGULAR_TRACK)
        {
            return Err(FlacMetaSpecError::CueTrackNumberOutOfRange {
                track_number: track.track_number,
            });
        }
        if track.indices.is_empty() {
            return Err(FlacMetaSpecError::CueTrackHasNoIndices {
                track_number: track.track_number,
            });
        }
        if sheet.is_compact_disc && track.indices.len() > CD_MAX_INDICES {
            return Err(FlacMetaSpecError::CueCdIndexCountExceedsLimit {
                track_number: track.track_number,
                count: track.indices.len(),
            });
        }

        let mut seen_indices = BTreeSet::new();
        let mut prev_index_number: Option<u8> = None;
        let mut prev_index_offset: Option<u64> = None;

        for (idx_pos, idx) in track.indices.iter().enumerate() {
            if sheet.is_compact_disc && idx_pos == 0 && idx.number > 1 {
                return Err(FlacMetaSpecError::CueCdFirstIndexInvalid {
                    track_number: track.track_number,
                    index_number: idx.number,
                });
            }
            if sheet.is_compact_disc && !idx.offset.is_multiple_of(CD_SECTOR_SAMPLES) {
                return Err(FlacMetaSpecError::CueCdIndexOffsetNotAligned {
                    track_number: track.track_number,
                    index_number: idx.number,
                    offset: idx.offset,
                });
            }
            if !seen_indices.insert(idx.number) {
                return Err(FlacMetaSpecError::CueDuplicateIndexNumber {
                    track_number: track.track_number,
                    index_number: idx.number,
                });
            }
            if let Some(prev) = prev_index_number
                && idx.number <= prev
            {
                return Err(FlacMetaSpecError::CueIndexNumberNotIncreasing {
                    track_number: track.track_number,
                    prev,
                    curr: idx.number,
                });
            }
            if let Some(prev) = prev_index_offset
                && idx.offset <= prev
            {
                return Err(FlacMetaSpecError::CueIndexOffsetNotIncreasing {
                    track_number: track.track_number,
                    prev,
                    curr: idx.offset,
                });
            }
            let sample_pos = track.track_offset.checked_add(idx.offset).ok_or(
                FlacMetaSpecError::CueSampleOverflow {
                    track_number: track.track_number,
                    index_number: idx.number,
                },
            )?;
            if ctx.total_samples > 0 && sample_pos > ctx.total_samples {
                return Err(FlacMetaSpecError::CueIndexEndOutOfRange {
                    track_number: track.track_number,
                    index_number: idx.number,
                    sample_pos,
                    total_samples: ctx.total_samples,
                });
            }
            prev_index_number = Some(idx.number);
            prev_index_offset = Some(idx.offset);
        }

        if !track.is_non_audio {
            audio_track_count += 1;
        }
        index_point_count += track.indices.len();
        indices_per_track.insert(track.track_number, track.indices.len());
    }

    Ok(CueSheetAuditSummary {
        is_compact_disc: sheet.is_compact_disc,
        track_count: sheet.tracks.len(),
        audio_track_count,
        index_point_count,
        lead_out_offset,
        track_numbers: seen_tracks,
        indices_per_track,
    })
}

pub fn audit_seektable_and_cuesheet(
    seek_payload: &[u8],
    cue_payload: &[u8],
    ctx: &FlacStreamContext,
) -> Result<CombinedMetaAuditReport, FlacMetaSpecError> {
    let seek_block = parse_seektable(seek_payload)?;
    let seek_table = validate_seektable(&seek_block, ctx)?;
    let cue_block = parse_cuesheet(cue_payload)?;
    let cue_sheet = validate_cuesheet(&cue_block, ctx)?;

    let mut nearest_seek_by_track = BTreeMap::new();
    let mut aligned_tracks = BTreeSet::new();
    for track in &cue_block.tracks {
        if track.indices.is_empty() {
            continue;
        }
        let located = locate_seek_point(&seek_block, track.track_offset).map(|p| p.sample_number);
        if located == Some(track.track_offset) {
            aligned_tracks.insert(track.track_number);
        }
        nearest_seek_by_track.insert(track.track_number, located);
    }

    Ok(CombinedMetaAuditReport {
        seek_table,
        cue_sheet,
        nearest_seek_by_track,
        aligned_tracks,
    })
}

fn read_u16_be(buf: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([buf[offset], buf[offset + 1]])
}

fn read_u64_be(buf: &[u8], offset: usize) -> u64 {
    u64::from_be_bytes([
        buf[offset],
        buf[offset + 1],
        buf[offset + 2],
        buf[offset + 3],
        buf[offset + 4],
        buf[offset + 5],
        buf[offset + 6],
        buf[offset + 7],
    ])
}

fn parse_mcn(bytes: &[u8]) -> Result<String, FlacMetaSpecError> {
    let mut terminated = false;
    let mut out = String::new();
    for (offset, &byte) in bytes.iter().enumerate() {
        if byte == 0 {
            terminated = true;
            continue;
        }
        if terminated {
            return Err(FlacMetaSpecError::CueCatalogTrailingNonZero { offset });
        }
        if !(0x20..=0x7E).contains(&byte) {
            return Err(FlacMetaSpecError::CueCatalogInvalid { offset, byte });
        }
        out.push(byte as char);
    }
    Ok(out)
}

fn parse_isrc(track_number: u8, bytes: &[u8]) -> Result<String, FlacMetaSpecError> {
    if bytes.iter().all(|&b| b == 0) {
        return Ok(String::new());
    }
    let mut out = String::with_capacity(CUE_ISRC_LEN);
    for (offset, &byte) in bytes.iter().enumerate() {
        let valid = byte.is_ascii_digit() || byte.is_ascii_uppercase();
        if !valid {
            return Err(FlacMetaSpecError::CueTrackIsrcInvalid {
                track_number,
                offset,
                byte,
            });
        }
        out.push(byte as char);
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
