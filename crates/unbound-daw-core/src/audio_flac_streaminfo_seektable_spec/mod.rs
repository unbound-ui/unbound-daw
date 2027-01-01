use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FLAC_STREAM_MAGIC: [u8; 4] = *b"fLaC";
const STREAMINFO_PAYLOAD_LEN: usize = 34;
const SEEKPOINT_LEN: usize = 18;
const SEEKPOINT_PLACEHOLDER_SAMPLE: u64 = u64::MAX;
const MAX_U24: u32 = 0x00FF_FFFF;
const MAX_SAMPLE_RATE_HZ: u32 = 655_350;
const MAX_U36: u64 = 0x000F_FFFF_FFFF;
const CUESHEET_CATALOG_LEN: usize = 128;
const CUESHEET_RESERVED_LEN: usize = 258;
const CUESHEET_ISRC_LEN: usize = 12;
const CUESHEET_TRACK_RESERVED_LEN: usize = 13;
const CUESHEET_INDEX_RESERVED_LEN: usize = 3;

pub fn flac_stream_magic() -> [u8; 4] {
    FLAC_STREAM_MAGIC
}

pub fn seekpoint_placeholder_sample() -> u64 {
    SEEKPOINT_PLACEHOLDER_SAMPLE
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlacSpecError {
    InvalidMagic,
    TruncatedHeader {
        actual: usize,
    },
    InvalidBlockType {
        raw: u8,
    },
    PayloadLengthOverflow {
        length: u32,
    },
    TruncatedBlockPayload {
        needed: usize,
        remaining: usize,
    },
    MissingStreamInfoFirst,
    DuplicateStreamInfo,
    MissingLastMetadataBlock,
    InvalidStreamInfoLength {
        actual: usize,
    },
    InvalidBlockSizeRange {
        min: u16,
        max: u16,
    },
    InvalidFrameSizeRange {
        min: u32,
        max: u32,
    },
    InvalidSampleRate {
        rate: u32,
    },
    InvalidChannels {
        channels: u8,
    },
    InvalidBitsPerSample {
        bits: u8,
    },
    InvalidTotalSamples {
        total_samples: u64,
    },
    InvalidSeekTableLength {
        actual: usize,
    },
    InvalidSeekPointLength {
        actual: usize,
    },
    SeekTableNotMonotonic {
        index: usize,
    },
    SeekTablePlaceholderBeforeData {
        index: usize,
    },
    InvalidStreamByteRange {
        first_frame_offset: u64,
        total_stream_bytes: u64,
    },
    TruncatedVorbisComment,
    InvalidUtf8 {
        context: &'static str,
    },
    InvalidVorbisCommentEntry {
        entry: String,
    },
    InvalidVorbisFieldName {
        name: String,
    },
    VorbisCommentCountOverflow,
    VorbisCommentTrailingBytes {
        remaining: usize,
    },
    TruncatedCueSheet,
    InvalidCueSheetReservedBits,
    InvalidCueSheetCatalog,
    InvalidCueSheetTrackCount,
    InvalidCueSheetTrackNumber {
        track_number: u8,
    },
    InvalidCueSheetIsrc,
    CueSheetTracksNotMonotonic {
        index: usize,
    },
    CueSheetIndicesNotMonotonic {
        track_number: u8,
        index: usize,
    },
    CueSheetTrailingBytes {
        remaining: usize,
    },
    TruncatedFrameHeader,
    InvalidFrameSyncCode,
    InvalidFrameReservedBit,
    InvalidFrameBlockSizeCode {
        code: u8,
    },
    InvalidFrameSampleRateCode {
        code: u8,
    },
    InvalidFrameChannelAssignment {
        code: u8,
    },
    InvalidFrameSampleSizeCode {
        code: u8,
    },
    InvalidUtf8CodedNumber,
    FrameHeaderCrc8Mismatch {
        computed: u8,
        stored: u8,
    },
    TruncatedFrameForCrc16 {
        actual: usize,
    },
}

impl fmt::Display for FlacSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagic => write!(f, "FLAC 流魔数无效，头部前 4 字节必须为 fLaC"),
            Self::TruncatedHeader { actual } => {
                write!(
                    f,
                    "元数据块头部长度不足，至少需要 4 字节，实际仅 {} 字节",
                    actual
                )
            }
            Self::InvalidBlockType { raw } => {
                write!(f, "元数据块类型非法，不允许使用保留禁用类型码 {}", raw)
            }
            Self::PayloadLengthOverflow { length } => {
                write!(f, "元数据块负载长度 {} 超出 24 位无符号整数上限", length)
            }
            Self::TruncatedBlockPayload { needed, remaining } => write!(
                f,
                "元数据块负载越界，声明需要 {} 字节但剩余仅 {} 字节",
                needed, remaining
            ),
            Self::MissingStreamInfoFirst => {
                write!(f, "FLAC 元数据流的首个元数据块必须为 STREAMINFO")
            }
            Self::DuplicateStreamInfo => {
                write!(f, "FLAC 元数据流中不允许出现重复的 STREAMINFO 块")
            }
            Self::MissingLastMetadataBlock => {
                write!(f, "FLAC 元数据流未找到带有结束标记的最后一个元数据块")
            }
            Self::InvalidStreamInfoLength { actual } => {
                write!(
                    f,
                    "STREAMINFO 块长度必须固定为 34 字节，实际为 {} 字节",
                    actual
                )
            }
            Self::InvalidBlockSizeRange { min, max } => write!(
                f,
                "STREAMINFO 块大小范围非法：最小 {} 采样，最大 {} 采样（须满足 16 <= 最小 <= 最大）",
                min, max
            ),
            Self::InvalidFrameSizeRange { min, max } => write!(
                f,
                "STREAMINFO 帧大小范围非法：最小 {} 字节，最大 {} 字节",
                min, max
            ),
            Self::InvalidSampleRate { rate } => {
                write!(
                    f,
                    "STREAMINFO 采样率 {} Hz 非法，有效范围为 1 至 655350 Hz",
                    rate
                )
            }
            Self::InvalidChannels { channels } => {
                write!(
                    f,
                    "STREAMINFO 声道数 {} 非法，有效范围为 1 至 8 声道",
                    channels
                )
            }
            Self::InvalidBitsPerSample { bits } => {
                write!(f, "STREAMINFO 位深 {} 位非法，有效范围为 4 至 32 位", bits)
            }
            Self::InvalidTotalSamples { total_samples } => write!(
                f,
                "STREAMINFO 总采样数 {} 超出 36 位无符号整数上限",
                total_samples
            ),
            Self::InvalidSeekTableLength { actual } => write!(
                f,
                "SEEKTABLE 块长度 {} 字节不是单个定位点 18 字节的整数倍",
                actual
            ),
            Self::InvalidSeekPointLength { actual } => {
                write!(
                    f,
                    "单个定位点长度不足，需要 18 字节，实际为 {} 字节",
                    actual
                )
            }
            Self::SeekTableNotMonotonic { index } => write!(
                f,
                "SEEKTABLE 第 {} 个定位点破坏了采样号严格递增或偏移非递减约束",
                index
            ),
            Self::SeekTablePlaceholderBeforeData { index } => write!(
                f,
                "SEEKTABLE 第 {} 个定位点无效：占位定位点之后不允许出现有效定位点",
                index
            ),
            Self::InvalidStreamByteRange {
                first_frame_offset,
                total_stream_bytes,
            } => write!(
                f,
                "流字节范围非法：首帧偏移 {} 大于总流字节数 {}",
                first_frame_offset, total_stream_bytes
            ),
            Self::TruncatedVorbisComment => {
                write!(f, "VORBIS_COMMENT 块数据截断或长度字段越界")
            }
            Self::InvalidUtf8 { context } => write!(f, "{}包含无效的 UTF-8 字节序列", context),
            Self::InvalidVorbisCommentEntry { entry } => {
                write!(
                    f,
                    "VORBIS_COMMENT 标签条目格式非法，缺少键值分隔等号：{}",
                    entry
                )
            }
            Self::InvalidVorbisFieldName { name } => {
                write!(
                    f,
                    "VORBIS_COMMENT 字段名非法（仅允许可打印 ASCII 且不含等号）：{}",
                    name
                )
            }
            Self::VorbisCommentCountOverflow => {
                write!(
                    f,
                    "VORBIS_COMMENT 字段长度或条目数量超出 32 位无符号整数上限"
                )
            }
            Self::VorbisCommentTrailingBytes { remaining } => {
                write!(
                    f,
                    "VORBIS_COMMENT 块末尾存在 {} 字节未解析的多余数据",
                    remaining
                )
            }
            Self::TruncatedCueSheet => write!(f, "CUESHEET 块数据截断或长度不足"),
            Self::InvalidCueSheetReservedBits => {
                write!(f, "CUESHEET 块保留位或保留字节必须全部为零")
            }
            Self::InvalidCueSheetCatalog => {
                write!(f, "CUESHEET 媒体目录号必须为可打印 ASCII 且不超过 128 字节")
            }
            Self::InvalidCueSheetTrackCount => {
                write!(f, "CUESHEET 音轨数量非法，至少需要包含 1 条音轨")
            }
            Self::InvalidCueSheetTrackNumber { track_number } => {
                write!(f, "CUESHEET 音轨编号 {} 非法", track_number)
            }
            Self::InvalidCueSheetIsrc => {
                write!(f, "CUESHEET 音轨 ISRC 编码必须为 ASCII 且不超过 12 字节")
            }
            Self::CueSheetTracksNotMonotonic { index } => {
                write!(f, "CUESHEET 第 {} 条音轨偏移未按非递减顺序排列", index)
            }
            Self::CueSheetIndicesNotMonotonic {
                track_number,
                index,
            } => write!(
                f,
                "CUESHEET 音轨 {} 的第 {} 个索引点偏移未按非递减顺序排列",
                track_number, index
            ),
            Self::CueSheetTrailingBytes { remaining } => {
                write!(f, "CUESHEET 块末尾存在 {} 字节未解析的多余数据", remaining)
            }
            Self::TruncatedFrameHeader => write!(f, "FLAC 音频帧头长度不足或数据截断"),
            Self::InvalidFrameSyncCode => {
                write!(f, "FLAC 音频帧同步码无效，前 14 位必须为 0x3FFE")
            }
            Self::InvalidFrameReservedBit => write!(f, "FLAC 音频帧头保留位必须为零"),
            Self::InvalidFrameBlockSizeCode { code } => {
                write!(f, "FLAC 音频帧头块大小编码 {} 为保留无效值", code)
            }
            Self::InvalidFrameSampleRateCode { code } => {
                write!(f, "FLAC 音频帧头采样率编码 {} 为无效值", code)
            }
            Self::InvalidFrameChannelAssignment { code } => {
                write!(f, "FLAC 音频帧头声道分配编码 {} 为保留无效值", code)
            }
            Self::InvalidFrameSampleSizeCode { code } => {
                write!(f, "FLAC 音频帧头位深编码 {} 为保留无效值", code)
            }
            Self::InvalidUtf8CodedNumber => {
                write!(f, "FLAC 音频帧头 UTF-8 扩展编号编码非法或截断")
            }
            Self::FrameHeaderCrc8Mismatch { computed, stored } => write!(
                f,
                "FLAC 音频帧头 CRC-8 校验失败：计算值为 0x{:02X}，存储值为 0x{:02X}",
                computed, stored
            ),
            Self::TruncatedFrameForCrc16 { actual } => write!(
                f,
                "FLAC 音频帧长度不足，校验 CRC-16 至少需要 3 字节，实际仅 {} 字节",
                actual
            ),
        }
    }
}

impl std::error::Error for FlacSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FlacMetadataBlockType {
    StreamInfo,
    Padding,
    Application,
    SeekTable,
    VorbisComment,
    CueSheet,
    Picture,
    Reserved(u8),
}

impl FlacMetadataBlockType {
    pub fn from_raw(raw: u8) -> Result<Self, FlacSpecError> {
        match raw {
            0 => Ok(Self::StreamInfo),
            1 => Ok(Self::Padding),
            2 => Ok(Self::Application),
            3 => Ok(Self::SeekTable),
            4 => Ok(Self::VorbisComment),
            5 => Ok(Self::CueSheet),
            6 => Ok(Self::Picture),
            7..=126 => Ok(Self::Reserved(raw)),
            _ => Err(FlacSpecError::InvalidBlockType { raw }),
        }
    }

    pub fn to_raw(self) -> Result<u8, FlacSpecError> {
        match self {
            Self::StreamInfo => Ok(0),
            Self::Padding => Ok(1),
            Self::Application => Ok(2),
            Self::SeekTable => Ok(3),
            Self::VorbisComment => Ok(4),
            Self::CueSheet => Ok(5),
            Self::Picture => Ok(6),
            Self::Reserved(raw) if (7..=126).contains(&raw) => Ok(raw),
            Self::Reserved(raw) => Err(FlacSpecError::InvalidBlockType { raw }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlacMetadataBlockHeader {
    pub is_last: bool,
    pub block_type: FlacMetadataBlockType,
    pub payload_length: u32,
}

impl FlacMetadataBlockHeader {
    pub fn decode(bytes: &[u8]) -> Result<Self, FlacSpecError> {
        if bytes.len() < 4 {
            return Err(FlacSpecError::TruncatedHeader {
                actual: bytes.len(),
            });
        }
        let is_last = (bytes[0] & 0x80) != 0;
        let block_type = FlacMetadataBlockType::from_raw(bytes[0] & 0x7F)?;
        let payload_length =
            ((bytes[1] as u32) << 16) | ((bytes[2] as u32) << 8) | (bytes[3] as u32);
        Ok(Self {
            is_last,
            block_type,
            payload_length,
        })
    }

    pub fn encode(&self) -> Result<[u8; 4], FlacSpecError> {
        if self.payload_length > MAX_U24 {
            return Err(FlacSpecError::PayloadLengthOverflow {
                length: self.payload_length,
            });
        }
        let raw_type = self.block_type.to_raw()?;
        let first_byte = if self.is_last {
            0x80 | raw_type
        } else {
            raw_type
        };
        Ok([
            first_byte,
            ((self.payload_length >> 16) & 0xFF) as u8,
            ((self.payload_length >> 8) & 0xFF) as u8,
            (self.payload_length & 0xFF) as u8,
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlacStreamInfo {
    pub min_block_size: u16,
    pub max_block_size: u16,
    pub min_frame_size: u32,
    pub max_frame_size: u32,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub bits_per_sample: u8,
    pub total_samples: u64,
    pub md5_signature: [u8; 16],
}

impl FlacStreamInfo {
    pub fn validate(&self) -> Result<(), FlacSpecError> {
        if self.min_block_size < 16 || self.max_block_size < self.min_block_size {
            return Err(FlacSpecError::InvalidBlockSizeRange {
                min: self.min_block_size,
                max: self.max_block_size,
            });
        }
        if self.min_frame_size > MAX_U24
            || self.max_frame_size > MAX_U24
            || (self.min_frame_size > 0
                && self.max_frame_size > 0
                && self.max_frame_size < self.min_frame_size)
        {
            return Err(FlacSpecError::InvalidFrameSizeRange {
                min: self.min_frame_size,
                max: self.max_frame_size,
            });
        }
        if self.sample_rate_hz == 0 || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(FlacSpecError::InvalidSampleRate {
                rate: self.sample_rate_hz,
            });
        }
        if !(1..=8).contains(&self.channels) {
            return Err(FlacSpecError::InvalidChannels {
                channels: self.channels,
            });
        }
        if !(4..=32).contains(&self.bits_per_sample) {
            return Err(FlacSpecError::InvalidBitsPerSample {
                bits: self.bits_per_sample,
            });
        }
        if self.total_samples > MAX_U36 {
            return Err(FlacSpecError::InvalidTotalSamples {
                total_samples: self.total_samples,
            });
        }
        Ok(())
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, FlacSpecError> {
        if bytes.len() != STREAMINFO_PAYLOAD_LEN {
            return Err(FlacSpecError::InvalidStreamInfoLength {
                actual: bytes.len(),
            });
        }
        let min_block_size = u16::from_be_bytes([bytes[0], bytes[1]]);
        let max_block_size = u16::from_be_bytes([bytes[2], bytes[3]]);
        let min_frame_size =
            ((bytes[4] as u32) << 16) | ((bytes[5] as u32) << 8) | (bytes[6] as u32);
        let max_frame_size =
            ((bytes[7] as u32) << 16) | ((bytes[8] as u32) << 8) | (bytes[9] as u32);
        let packed = u64::from_be_bytes([
            bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15], bytes[16], bytes[17],
        ]);
        let sample_rate_hz = ((packed >> 44) & 0x000F_FFFF) as u32;
        let channels = (((packed >> 41) & 0x07) as u8) + 1;
        let bits_per_sample = (((packed >> 36) & 0x1F) as u8) + 1;
        let total_samples = packed & MAX_U36;

        let mut md5_signature = [0u8; 16];
        md5_signature.copy_from_slice(&bytes[18..34]);

        let info = Self {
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
        info.validate()?;
        Ok(info)
    }

    pub fn encode(&self) -> Result<[u8; STREAMINFO_PAYLOAD_LEN], FlacSpecError> {
        self.validate()?;
        let mut out = [0u8; STREAMINFO_PAYLOAD_LEN];
        out[0..2].copy_from_slice(&self.min_block_size.to_be_bytes());
        out[2..4].copy_from_slice(&self.max_block_size.to_be_bytes());
        out[4] = ((self.min_frame_size >> 16) & 0xFF) as u8;
        out[5] = ((self.min_frame_size >> 8) & 0xFF) as u8;
        out[6] = (self.min_frame_size & 0xFF) as u8;
        out[7] = ((self.max_frame_size >> 16) & 0xFF) as u8;
        out[8] = ((self.max_frame_size >> 8) & 0xFF) as u8;
        out[9] = (self.max_frame_size & 0xFF) as u8;

        let packed = ((self.sample_rate_hz as u64) << 44)
            | (((self.channels - 1) as u64) << 41)
            | (((self.bits_per_sample - 1) as u64) << 36)
            | (self.total_samples & MAX_U36);
        out[10..18].copy_from_slice(&packed.to_be_bytes());
        out[18..34].copy_from_slice(&self.md5_signature);
        Ok(out)
    }

    pub fn is_fixed_block_size(&self) -> bool {
        self.min_block_size == self.max_block_size
    }

    pub fn has_md5_signature(&self) -> bool {
        self.md5_signature.iter().any(|&b| b != 0)
    }

    pub fn duration_seconds(&self) -> Option<f64> {
        if self.total_samples == 0 || self.sample_rate_hz == 0 {
            return None;
        }
        Some(self.total_samples as f64 / self.sample_rate_hz as f64)
    }

    pub fn uncompressed_pcm_bytes(&self) -> Option<u128> {
        if self.total_samples == 0 {
            return None;
        }
        let bytes_per_sample = (self.bits_per_sample as u128).div_ceil(8);
        Some(self.total_samples as u128 * self.channels as u128 * bytes_per_sample)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlacSeekPoint {
    pub sample_number: u64,
    pub stream_offset: u64,
    pub frame_samples: u16,
}

impl FlacSeekPoint {
    pub fn placeholder() -> Self {
        Self {
            sample_number: SEEKPOINT_PLACEHOLDER_SAMPLE,
            stream_offset: 0,
            frame_samples: 0,
        }
    }

    pub fn is_placeholder(&self) -> bool {
        self.sample_number == SEEKPOINT_PLACEHOLDER_SAMPLE
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, FlacSpecError> {
        if bytes.len() < SEEKPOINT_LEN {
            return Err(FlacSpecError::InvalidSeekPointLength {
                actual: bytes.len(),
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

    pub fn encode(&self) -> [u8; SEEKPOINT_LEN] {
        let mut out = [0u8; SEEKPOINT_LEN];
        out[0..8].copy_from_slice(&self.sample_number.to_be_bytes());
        out[8..16].copy_from_slice(&self.stream_offset.to_be_bytes());
        out[16..18].copy_from_slice(&self.frame_samples.to_be_bytes());
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeekResolution {
    pub target_sample: u64,
    pub preceding_point: Option<FlacSeekPoint>,
    pub next_point: Option<FlacSeekPoint>,
    pub estimated_stream_offset: u64,
    pub estimated_file_offset: u64,
    pub exact_match: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlacSeekTable {
    pub points: Vec<FlacSeekPoint>,
}

impl FlacSeekTable {
    pub fn validate(&self) -> Result<(), FlacSpecError> {
        let mut seen_placeholder = false;
        let mut prev_active: Option<FlacSeekPoint> = None;

        for (index, point) in self.points.iter().enumerate() {
            if point.is_placeholder() {
                seen_placeholder = true;
                continue;
            }
            if seen_placeholder {
                return Err(FlacSpecError::SeekTablePlaceholderBeforeData { index });
            }
            if let Some(prev) = prev_active {
                if point.sample_number <= prev.sample_number
                    || point.stream_offset < prev.stream_offset
                {
                    return Err(FlacSpecError::SeekTableNotMonotonic { index });
                }
            }
            prev_active = Some(*point);
        }
        Ok(())
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, FlacSpecError> {
        if !bytes.len().is_multiple_of(SEEKPOINT_LEN) {
            return Err(FlacSpecError::InvalidSeekTableLength {
                actual: bytes.len(),
            });
        }
        let count = bytes.len() / SEEKPOINT_LEN;
        let mut points = Vec::with_capacity(count);
        for chunk in bytes.chunks_exact(SEEKPOINT_LEN) {
            points.push(FlacSeekPoint::decode(chunk)?);
        }
        let table = Self { points };
        table.validate()?;
        Ok(table)
    }

    pub fn encode(&self) -> Result<Vec<u8>, FlacSpecError> {
        self.validate()?;
        let mut out = Vec::with_capacity(self.points.len() * SEEKPOINT_LEN);
        for point in &self.points {
            out.extend_from_slice(&point.encode());
        }
        Ok(out)
    }

    pub fn active_points(&self) -> &[FlacSeekPoint] {
        let active_len = match self.points.iter().position(FlacSeekPoint::is_placeholder) {
            Some(pos) => pos,
            None => self.points.len(),
        };
        &self.points[..active_len]
    }

    pub fn placeholder_count(&self) -> usize {
        self.points.len() - self.active_points().len()
    }

    pub fn find_preceding_point(&self, target_sample: u64) -> Option<FlacSeekPoint> {
        let active = self.active_points();
        if active.is_empty() {
            return None;
        }
        match active.binary_search_by_key(&target_sample, |p| p.sample_number) {
            Ok(idx) => Some(active[idx]),
            Err(0) => None,
            Err(idx) => Some(active[idx - 1]),
        }
    }

    pub fn estimate_seek(
        &self,
        target_sample: u64,
        stream_info: &FlacStreamInfo,
        first_frame_offset: u64,
        total_stream_bytes: u64,
    ) -> Result<SeekResolution, FlacSpecError> {
        stream_info.validate()?;
        self.validate()?;
        if first_frame_offset > total_stream_bytes {
            return Err(FlacSpecError::InvalidStreamByteRange {
                first_frame_offset,
                total_stream_bytes,
            });
        }
        let audio_bytes = total_stream_bytes - first_frame_offset;
        let active = self.active_points();

        let (preceding_point, next_point, exact_match) =
            match active.binary_search_by_key(&target_sample, |p| p.sample_number) {
                Ok(idx) => {
                    let next = active.get(idx + 1).copied();
                    (Some(active[idx]), next, true)
                }
                Err(idx) => {
                    let prev = if idx > 0 { Some(active[idx - 1]) } else { None };
                    let next = active.get(idx).copied();
                    (prev, next, false)
                }
            };

        let estimated_stream_offset = if exact_match {
            match preceding_point {
                Some(p) => p.stream_offset.min(audio_bytes),
                None => 0,
            }
        } else {
            let (low_sample, low_offset) = match preceding_point {
                Some(p) => (p.sample_number, p.stream_offset.min(audio_bytes)),
                None => (0, 0),
            };
            let (high_sample, high_offset) = match next_point {
                Some(n) => (n.sample_number, n.stream_offset.min(audio_bytes)),
                None => (stream_info.total_samples, audio_bytes),
            };

            if high_sample > low_sample && target_sample > low_sample && high_offset >= low_offset {
                let clamped_target = target_sample.min(high_sample);
                let sample_delta = (clamped_target - low_sample) as u128;
                let sample_span = (high_sample - low_sample) as u128;
                let byte_span = (high_offset - low_offset) as u128;
                let interpolated = low_offset as u128 + (sample_delta * byte_span) / sample_span;
                (interpolated as u64).min(audio_bytes)
            } else {
                low_offset
            }
        };

        Ok(SeekResolution {
            target_sample,
            preceding_point,
            next_point,
            estimated_stream_offset,
            estimated_file_offset: first_frame_offset.saturating_add(estimated_stream_offset),
            exact_match,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlacVorbisComment {
    pub vendor: String,
    pub entries: Vec<(String, String)>,
}

fn is_valid_vorbis_field_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| (0x20..=0x7D).contains(&b) && b != b'=')
}

impl FlacVorbisComment {
    pub fn new(vendor: impl Into<String>) -> Self {
        Self {
            vendor: vendor.into(),
            entries: Vec::new(),
        }
    }

    pub fn add_comment(
        &mut self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<(), FlacSpecError> {
        let key_str = key.into();
        if !is_valid_vorbis_field_name(&key_str) {
            return Err(FlacSpecError::InvalidVorbisFieldName { name: key_str });
        }
        self.entries.push((key_str, value.into()));
        Ok(())
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, FlacSpecError> {
        let mut cursor = 0usize;
        if bytes.len() < 4 {
            return Err(FlacSpecError::TruncatedVorbisComment);
        }
        let vendor_len = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
        cursor += 4;
        if bytes.len().saturating_sub(cursor) < vendor_len {
            return Err(FlacSpecError::TruncatedVorbisComment);
        }
        let vendor = std::str::from_utf8(&bytes[cursor..cursor + vendor_len])
            .map_err(|_| FlacSpecError::InvalidUtf8 {
                context: "VORBIS_COMMENT 供应商字符串",
            })?
            .to_string();
        cursor += vendor_len;

        if bytes.len().saturating_sub(cursor) < 4 {
            return Err(FlacSpecError::TruncatedVorbisComment);
        }
        let count = u32::from_le_bytes([
            bytes[cursor],
            bytes[cursor + 1],
            bytes[cursor + 2],
            bytes[cursor + 3],
        ]) as usize;
        cursor += 4;

        let mut entries = Vec::with_capacity(count.min(1024));
        for _ in 0..count {
            if bytes.len().saturating_sub(cursor) < 4 {
                return Err(FlacSpecError::TruncatedVorbisComment);
            }
            let entry_len = u32::from_le_bytes([
                bytes[cursor],
                bytes[cursor + 1],
                bytes[cursor + 2],
                bytes[cursor + 3],
            ]) as usize;
            cursor += 4;
            if bytes.len().saturating_sub(cursor) < entry_len {
                return Err(FlacSpecError::TruncatedVorbisComment);
            }
            let raw_entry =
                std::str::from_utf8(&bytes[cursor..cursor + entry_len]).map_err(|_| {
                    FlacSpecError::InvalidUtf8 {
                        context: "VORBIS_COMMENT 标签条目",
                    }
                })?;
            cursor += entry_len;

            let Some((key, value)) = raw_entry.split_once('=') else {
                return Err(FlacSpecError::InvalidVorbisCommentEntry {
                    entry: raw_entry.to_string(),
                });
            };
            if !is_valid_vorbis_field_name(key) {
                return Err(FlacSpecError::InvalidVorbisFieldName {
                    name: key.to_string(),
                });
            }
            entries.push((key.to_string(), value.to_string()));
        }

        if cursor != bytes.len() {
            return Err(FlacSpecError::VorbisCommentTrailingBytes {
                remaining: bytes.len() - cursor,
            });
        }

        Ok(Self { vendor, entries })
    }

    pub fn encode(&self) -> Result<Vec<u8>, FlacSpecError> {
        let vendor_len = u32::try_from(self.vendor.len())
            .map_err(|_| FlacSpecError::VorbisCommentCountOverflow)?;
        let count = u32::try_from(self.entries.len())
            .map_err(|_| FlacSpecError::VorbisCommentCountOverflow)?;

        let mut out = Vec::new();
        out.extend_from_slice(&vendor_len.to_le_bytes());
        out.extend_from_slice(self.vendor.as_bytes());
        out.extend_from_slice(&count.to_le_bytes());

        for (key, value) in &self.entries {
            if !is_valid_vorbis_field_name(key) {
                return Err(FlacSpecError::InvalidVorbisFieldName { name: key.clone() });
            }
            let total_len = key
                .len()
                .checked_add(1)
                .and_then(|v| v.checked_add(value.len()))
                .ok_or(FlacSpecError::VorbisCommentCountOverflow)?;
            let entry_len =
                u32::try_from(total_len).map_err(|_| FlacSpecError::VorbisCommentCountOverflow)?;
            out.extend_from_slice(&entry_len.to_le_bytes());
            out.extend_from_slice(key.as_bytes());
            out.push(b'=');
            out.extend_from_slice(value.as_bytes());
        }
        Ok(out)
    }

    pub fn to_normalized_map(&self) -> BTreeMap<String, Vec<String>> {
        let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (key, value) in &self.entries {
            map.entry(key.to_ascii_uppercase())
                .or_default()
                .push(value.clone());
        }
        map
    }

    pub fn normalized_keys(&self) -> BTreeSet<String> {
        self.entries
            .iter()
            .map(|(k, _)| k.to_ascii_uppercase())
            .collect()
    }

    pub fn get_values(&self, key: &str) -> Vec<&str> {
        self.entries
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
            .collect()
    }

    pub fn get_first(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlacCueIndex {
    pub offset_samples: u64,
    pub index_point_number: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlacCueTrack {
    pub offset_samples: u64,
    pub track_number: u8,
    pub isrc: String,
    pub is_audio: bool,
    pub pre_emphasis: bool,
    pub indices: Vec<FlacCueIndex>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlacCueSheet {
    pub media_catalog_number: String,
    pub lead_in_samples: u64,
    pub is_compact_disc: bool,
    pub tracks: Vec<FlacCueTrack>,
}

fn decode_null_padded_ascii(bytes: &[u8]) -> Option<String> {
    let end = match bytes.iter().position(|&b| b == 0) {
        Some(pos) => pos,
        None => bytes.len(),
    };
    if bytes[end..].iter().any(|&b| b != 0) {
        return None;
    }
    let slice = &bytes[..end];
    if !slice.iter().all(|&b| (0x20..=0x7E).contains(&b)) {
        return None;
    }
    std::str::from_utf8(slice).ok().map(str::to_string)
}

fn encode_null_padded_ascii<const N: usize>(value: &str) -> Option<[u8; N]> {
    let bytes = value.as_bytes();
    if bytes.len() > N || !bytes.iter().all(|&b| (0x20..=0x7E).contains(&b)) {
        return None;
    }
    let mut out = [0u8; N];
    out[..bytes.len()].copy_from_slice(bytes);
    Some(out)
}

impl FlacCueSheet {
    pub fn validate(&self) -> Result<(), FlacSpecError> {
        if encode_null_padded_ascii::<CUESHEET_CATALOG_LEN>(&self.media_catalog_number).is_none() {
            return Err(FlacSpecError::InvalidCueSheetCatalog);
        }
        if self.tracks.is_empty() || self.tracks.len() > 255 {
            return Err(FlacSpecError::InvalidCueSheetTrackCount);
        }
        let mut prev_track_offset: Option<u64> = None;
        for (idx, track) in self.tracks.iter().enumerate() {
            if track.track_number == 0 {
                return Err(FlacSpecError::InvalidCueSheetTrackNumber {
                    track_number: track.track_number,
                });
            }
            if encode_null_padded_ascii::<CUESHEET_ISRC_LEN>(&track.isrc).is_none() {
                return Err(FlacSpecError::InvalidCueSheetIsrc);
            }
            if track.indices.len() > 255 {
                return Err(FlacSpecError::InvalidCueSheetTrackCount);
            }
            if let Some(prev) = prev_track_offset {
                if track.offset_samples < prev {
                    return Err(FlacSpecError::CueSheetTracksNotMonotonic { index: idx });
                }
            }
            prev_track_offset = Some(track.offset_samples);

            let mut prev_index_offset: Option<u64> = None;
            for (i_idx, cue_index) in track.indices.iter().enumerate() {
                if let Some(prev_i) = prev_index_offset {
                    if cue_index.offset_samples < prev_i {
                        return Err(FlacSpecError::CueSheetIndicesNotMonotonic {
                            track_number: track.track_number,
                            index: i_idx,
                        });
                    }
                }
                prev_index_offset = Some(cue_index.offset_samples);
            }
        }
        Ok(())
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, FlacSpecError> {
        let header_len = CUESHEET_CATALOG_LEN + 8 + 1 + CUESHEET_RESERVED_LEN + 1;
        if bytes.len() < header_len {
            return Err(FlacSpecError::TruncatedCueSheet);
        }
        let media_catalog_number = decode_null_padded_ascii(&bytes[0..CUESHEET_CATALOG_LEN])
            .ok_or(FlacSpecError::InvalidCueSheetCatalog)?;
        let lead_in_samples = u64::from_be_bytes([
            bytes[128], bytes[129], bytes[130], bytes[131], bytes[132], bytes[133], bytes[134],
            bytes[135],
        ]);
        let flags = bytes[136];
        if (flags & 0x7F) != 0 {
            return Err(FlacSpecError::InvalidCueSheetReservedBits);
        }
        let is_compact_disc = (flags & 0x80) != 0;
        let reserved_end = 137 + CUESHEET_RESERVED_LEN;
        if bytes[137..reserved_end].iter().any(|&b| b != 0) {
            return Err(FlacSpecError::InvalidCueSheetReservedBits);
        }
        let num_tracks = bytes[reserved_end] as usize;
        if num_tracks == 0 {
            return Err(FlacSpecError::InvalidCueSheetTrackCount);
        }

        let mut cursor = reserved_end + 1;
        let mut tracks = Vec::with_capacity(num_tracks);
        for _ in 0..num_tracks {
            let track_fixed_len = 8 + 1 + CUESHEET_ISRC_LEN + 1 + CUESHEET_TRACK_RESERVED_LEN + 1;
            if bytes.len().saturating_sub(cursor) < track_fixed_len {
                return Err(FlacSpecError::TruncatedCueSheet);
            }
            let offset_samples = u64::from_be_bytes([
                bytes[cursor],
                bytes[cursor + 1],
                bytes[cursor + 2],
                bytes[cursor + 3],
                bytes[cursor + 4],
                bytes[cursor + 5],
                bytes[cursor + 6],
                bytes[cursor + 7],
            ]);
            let track_number = bytes[cursor + 8];
            let isrc = decode_null_padded_ascii(&bytes[cursor + 9..cursor + 9 + CUESHEET_ISRC_LEN])
                .ok_or(FlacSpecError::InvalidCueSheetIsrc)?;
            let track_flags = bytes[cursor + 21];
            if (track_flags & 0x3F) != 0 {
                return Err(FlacSpecError::InvalidCueSheetReservedBits);
            }
            let is_audio = (track_flags & 0x80) == 0;
            let pre_emphasis = (track_flags & 0x40) != 0;
            let track_res_start = cursor + 22;
            let track_res_end = track_res_start + CUESHEET_TRACK_RESERVED_LEN;
            if bytes[track_res_start..track_res_end]
                .iter()
                .any(|&b| b != 0)
            {
                return Err(FlacSpecError::InvalidCueSheetReservedBits);
            }
            let num_indices = bytes[track_res_end] as usize;
            cursor = track_res_end + 1;

            let mut indices = Vec::with_capacity(num_indices);
            for _ in 0..num_indices {
                let idx_len = 8 + 1 + CUESHEET_INDEX_RESERVED_LEN;
                if bytes.len().saturating_sub(cursor) < idx_len {
                    return Err(FlacSpecError::TruncatedCueSheet);
                }
                let index_offset = u64::from_be_bytes([
                    bytes[cursor],
                    bytes[cursor + 1],
                    bytes[cursor + 2],
                    bytes[cursor + 3],
                    bytes[cursor + 4],
                    bytes[cursor + 5],
                    bytes[cursor + 6],
                    bytes[cursor + 7],
                ]);
                let index_point_number = bytes[cursor + 8];
                if bytes[cursor + 9..cursor + 12].iter().any(|&b| b != 0) {
                    return Err(FlacSpecError::InvalidCueSheetReservedBits);
                }
                cursor += idx_len;
                indices.push(FlacCueIndex {
                    offset_samples: index_offset,
                    index_point_number,
                });
            }
            tracks.push(FlacCueTrack {
                offset_samples,
                track_number,
                isrc,
                is_audio,
                pre_emphasis,
                indices,
            });
        }

        if cursor != bytes.len() {
            return Err(FlacSpecError::CueSheetTrailingBytes {
                remaining: bytes.len() - cursor,
            });
        }
        let sheet = Self {
            media_catalog_number,
            lead_in_samples,
            is_compact_disc,
            tracks,
        };
        sheet.validate()?;
        Ok(sheet)
    }

    pub fn encode(&self) -> Result<Vec<u8>, FlacSpecError> {
        self.validate()?;
        let catalog = encode_null_padded_ascii::<CUESHEET_CATALOG_LEN>(&self.media_catalog_number)
            .ok_or(FlacSpecError::InvalidCueSheetCatalog)?;
        let mut out = Vec::new();
        out.extend_from_slice(&catalog);
        out.extend_from_slice(&self.lead_in_samples.to_be_bytes());
        out.push(if self.is_compact_disc { 0x80 } else { 0x00 });
        out.extend_from_slice(&[0u8; CUESHEET_RESERVED_LEN]);
        out.push(self.tracks.len() as u8);

        for track in &self.tracks {
            let isrc = encode_null_padded_ascii::<CUESHEET_ISRC_LEN>(&track.isrc)
                .ok_or(FlacSpecError::InvalidCueSheetIsrc)?;
            out.extend_from_slice(&track.offset_samples.to_be_bytes());
            out.push(track.track_number);
            out.extend_from_slice(&isrc);
            let mut flags = 0u8;
            if !track.is_audio {
                flags |= 0x80;
            }
            if track.pre_emphasis {
                flags |= 0x40;
            }
            out.push(flags);
            out.extend_from_slice(&[0u8; CUESHEET_TRACK_RESERVED_LEN]);
            out.push(track.indices.len() as u8);

            for cue_index in &track.indices {
                out.extend_from_slice(&cue_index.offset_samples.to_be_bytes());
                out.push(cue_index.index_point_number);
                out.extend_from_slice(&[0u8; CUESHEET_INDEX_RESERVED_LEN]);
            }
        }
        Ok(out)
    }

    pub fn find_track_at_sample(&self, sample: u64) -> Option<&FlacCueTrack> {
        let mut matched: Option<&FlacCueTrack> = None;
        for track in &self.tracks {
            if track.offset_samples <= sample {
                matched = Some(track);
            } else {
                break;
            }
        }
        matched
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlacMetadataBlock {
    StreamInfo(FlacStreamInfo),
    Padding(usize),
    Application {
        id: [u8; 4],
        data: Vec<u8>,
    },
    SeekTable(FlacSeekTable),
    VorbisComment(FlacVorbisComment),
    CueSheet(FlacCueSheet),
    Raw {
        block_type: FlacMetadataBlockType,
        payload: Vec<u8>,
    },
}

impl FlacMetadataBlock {
    pub fn block_type(&self) -> FlacMetadataBlockType {
        match self {
            Self::StreamInfo(_) => FlacMetadataBlockType::StreamInfo,
            Self::Padding(_) => FlacMetadataBlockType::Padding,
            Self::Application { .. } => FlacMetadataBlockType::Application,
            Self::SeekTable(_) => FlacMetadataBlockType::SeekTable,
            Self::VorbisComment(_) => FlacMetadataBlockType::VorbisComment,
            Self::CueSheet(_) => FlacMetadataBlockType::CueSheet,
            Self::Raw { block_type, .. } => *block_type,
        }
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>, FlacSpecError> {
        match self {
            Self::StreamInfo(info) => Ok(info.encode()?.to_vec()),
            Self::Padding(len) => Ok(vec![0u8; *len]),
            Self::Application { id, data } => {
                let mut out = Vec::with_capacity(4 + data.len());
                out.extend_from_slice(id);
                out.extend_from_slice(data);
                Ok(out)
            }
            Self::SeekTable(table) => table.encode(),
            Self::VorbisComment(comment) => comment.encode(),
            Self::CueSheet(sheet) => sheet.encode(),
            Self::Raw { payload, .. } => Ok(payload.clone()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlacMetadataStream {
    pub stream_info: FlacStreamInfo,
    pub blocks: Vec<FlacMetadataBlock>,
    pub first_frame_offset: usize,
}

impl FlacMetadataStream {
    pub fn decode(bytes: &[u8]) -> Result<Self, FlacSpecError> {
        if bytes.len() < 4 || bytes[0..4] != FLAC_STREAM_MAGIC {
            return Err(FlacSpecError::InvalidMagic);
        }
        let mut cursor = 4usize;
        let mut stream_info: Option<FlacStreamInfo> = None;
        let mut blocks = Vec::new();
        let mut saw_last = false;

        while cursor < bytes.len() {
            let header = FlacMetadataBlockHeader::decode(&bytes[cursor..])?;
            cursor += 4;
            let payload_len = header.payload_length as usize;
            if bytes.len().saturating_sub(cursor) < payload_len {
                return Err(FlacSpecError::TruncatedBlockPayload {
                    needed: payload_len,
                    remaining: bytes.len().saturating_sub(cursor),
                });
            }
            let payload = &bytes[cursor..cursor + payload_len];
            cursor += payload_len;

            if blocks.is_empty() && header.block_type != FlacMetadataBlockType::StreamInfo {
                return Err(FlacSpecError::MissingStreamInfoFirst);
            }

            let block = match header.block_type {
                FlacMetadataBlockType::StreamInfo => {
                    if stream_info.is_some() {
                        return Err(FlacSpecError::DuplicateStreamInfo);
                    }
                    let parsed = FlacStreamInfo::decode(payload)?;
                    stream_info = Some(parsed.clone());
                    FlacMetadataBlock::StreamInfo(parsed)
                }
                FlacMetadataBlockType::Padding => FlacMetadataBlock::Padding(payload.len()),
                FlacMetadataBlockType::Application => {
                    if payload.len() < 4 {
                        return Err(FlacSpecError::TruncatedBlockPayload {
                            needed: 4,
                            remaining: payload.len(),
                        });
                    }
                    let mut id = [0u8; 4];
                    id.copy_from_slice(&payload[0..4]);
                    FlacMetadataBlock::Application {
                        id,
                        data: payload[4..].to_vec(),
                    }
                }
                FlacMetadataBlockType::SeekTable => {
                    FlacMetadataBlock::SeekTable(FlacSeekTable::decode(payload)?)
                }
                FlacMetadataBlockType::VorbisComment => {
                    FlacMetadataBlock::VorbisComment(FlacVorbisComment::decode(payload)?)
                }
                FlacMetadataBlockType::CueSheet => {
                    FlacMetadataBlock::CueSheet(FlacCueSheet::decode(payload)?)
                }
                other => FlacMetadataBlock::Raw {
                    block_type: other,
                    payload: payload.to_vec(),
                },
            };
            blocks.push(block);

            if header.is_last {
                saw_last = true;
                break;
            }
        }

        if !saw_last {
            return Err(FlacSpecError::MissingLastMetadataBlock);
        }
        let info = stream_info.ok_or(FlacSpecError::MissingStreamInfoFirst)?;
        Ok(Self {
            stream_info: info,
            blocks,
            first_frame_offset: cursor,
        })
    }

    pub fn encode_blocks(blocks: &[FlacMetadataBlock]) -> Result<Vec<u8>, FlacSpecError> {
        let Some(first) = blocks.first() else {
            return Err(FlacSpecError::MissingStreamInfoFirst);
        };
        if first.block_type() != FlacMetadataBlockType::StreamInfo {
            return Err(FlacSpecError::MissingStreamInfoFirst);
        }
        for block in &blocks[1..] {
            if block.block_type() == FlacMetadataBlockType::StreamInfo {
                return Err(FlacSpecError::DuplicateStreamInfo);
            }
        }

        let mut out = Vec::from(FLAC_STREAM_MAGIC);
        let last_idx = blocks.len() - 1;
        for (idx, block) in blocks.iter().enumerate() {
            let payload = block.encode_payload()?;
            let payload_length = u32::try_from(payload.len())
                .map_err(|_| FlacSpecError::PayloadLengthOverflow { length: u32::MAX })?;
            let header = FlacMetadataBlockHeader {
                is_last: idx == last_idx,
                block_type: block.block_type(),
                payload_length,
            };
            out.extend_from_slice(&header.encode()?);
            out.extend_from_slice(&payload);
        }
        Ok(out)
    }
}

pub fn flac_crc8(data: &[u8]) -> u8 {
    let mut crc: u8 = 0;
    for &byte in data {
        crc ^= byte;
        for _ in 0..8 {
            if (crc & 0x80) != 0 {
                crc = (crc << 1) ^ 0x07;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

pub fn flac_crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &byte in data {
        crc ^= (byte as u16) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x8005;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

pub fn verify_frame_crc16(frame_bytes: &[u8]) -> Result<bool, FlacSpecError> {
    if frame_bytes.len() < 3 {
        return Err(FlacSpecError::TruncatedFrameForCrc16 {
            actual: frame_bytes.len(),
        });
    }
    let split = frame_bytes.len() - 2;
    let computed = flac_crc16(&frame_bytes[..split]);
    let stored = u16::from_be_bytes([frame_bytes[split], frame_bytes[split + 1]]);
    Ok(computed == stored)
}

pub fn flac_md5(data: &[u8]) -> [u8; 16] {
    const SHIFTS: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const TABLE: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0x00);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x6745_2301;
    let mut b0: u32 = 0xEFCD_AB89;
    let mut c0: u32 = 0x98BA_DCFE;
    let mut d0: u32 = 0x1032_5476;

    for chunk in msg.chunks_exact(64) {
        let mut words = [0u32; 16];
        for (idx, word) in words.iter_mut().enumerate() {
            let base = idx * 4;
            *word = u32::from_le_bytes([
                chunk[base],
                chunk[base + 1],
                chunk[base + 2],
                chunk[base + 3],
            ]);
        }

        let mut a = a0;
        let mut b = b0;
        let mut c = c0;
        let mut d = d0;

        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a
                .wrapping_add(f)
                .wrapping_add(TABLE[i])
                .wrapping_add(words[g]);
            b = b.wrapping_add(sum.rotate_left(SHIFTS[i]));
            a = temp;
        }

        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut digest = [0u8; 16];
    digest[0..4].copy_from_slice(&a0.to_le_bytes());
    digest[4..8].copy_from_slice(&b0.to_le_bytes());
    digest[8..12].copy_from_slice(&c0.to_le_bytes());
    digest[12..16].copy_from_slice(&d0.to_le_bytes());
    digest
}

pub fn verify_stream_md5(pcm_bytes: &[u8], reference_md5: &[u8; 16]) -> bool {
    flac_md5(pcm_bytes) == *reference_md5
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlacBlockingStrategy {
    FixedBlockSize,
    VariableBlockSize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlacChannelAssignment {
    Independent(u8),
    LeftSideStereo,
    RightSideStereo,
    MidSideStereo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlacFrameHeader {
    pub blocking_strategy: FlacBlockingStrategy,
    pub block_size: u16,
    pub sample_rate_hz: Option<u32>,
    pub channel_assignment: FlacChannelAssignment,
    pub bits_per_sample: Option<u8>,
    pub frame_or_sample_number: u64,
    pub header_len: usize,
    pub crc8: u8,
}

pub fn decode_flac_utf8_number(bytes: &[u8]) -> Result<(u64, usize), FlacSpecError> {
    let Some(&first) = bytes.first() else {
        return Err(FlacSpecError::InvalidUtf8CodedNumber);
    };
    let (total_len, initial_value) = if (first & 0x80) == 0 {
        (1usize, first as u64)
    } else if (first & 0xE0) == 0xC0 {
        (2usize, (first & 0x1F) as u64)
    } else if (first & 0xF0) == 0xE0 {
        (3usize, (first & 0x0F) as u64)
    } else if (first & 0xF8) == 0xF0 {
        (4usize, (first & 0x07) as u64)
    } else if (first & 0xFC) == 0xF8 {
        (5usize, (first & 0x03) as u64)
    } else if (first & 0xFE) == 0xFC {
        (6usize, (first & 0x01) as u64)
    } else if first == 0xFE {
        (7usize, 0u64)
    } else {
        return Err(FlacSpecError::InvalidUtf8CodedNumber);
    };

    if bytes.len() < total_len {
        return Err(FlacSpecError::InvalidUtf8CodedNumber);
    }
    let mut value = initial_value;
    for &cont in &bytes[1..total_len] {
        if (cont & 0xC0) != 0x80 {
            return Err(FlacSpecError::InvalidUtf8CodedNumber);
        }
        value = (value << 6) | ((cont & 0x3F) as u64);
    }
    Ok((value, total_len))
}

pub fn encode_flac_utf8_number(value: u64) -> Result<Vec<u8>, FlacSpecError> {
    if value <= 0x7F {
        Ok(vec![value as u8])
    } else if value <= 0x7FF {
        Ok(vec![
            0xC0 | ((value >> 6) as u8),
            0x80 | ((value & 0x3F) as u8),
        ])
    } else if value <= 0xFFFF {
        Ok(vec![
            0xE0 | ((value >> 12) as u8),
            0x80 | (((value >> 6) & 0x3F) as u8),
            0x80 | ((value & 0x3F) as u8),
        ])
    } else if value <= 0x1F_FFFF {
        Ok(vec![
            0xF0 | ((value >> 18) as u8),
            0x80 | (((value >> 12) & 0x3F) as u8),
            0x80 | (((value >> 6) & 0x3F) as u8),
            0x80 | ((value & 0x3F) as u8),
        ])
    } else if value <= 0x03FF_FFFF {
        Ok(vec![
            0xF8 | ((value >> 24) as u8),
            0x80 | (((value >> 18) & 0x3F) as u8),
            0x80 | (((value >> 12) & 0x3F) as u8),
            0x80 | (((value >> 6) & 0x3F) as u8),
            0x80 | ((value & 0x3F) as u8),
        ])
    } else if value <= 0x7FFF_FFFF {
        Ok(vec![
            0xFC | ((value >> 30) as u8),
            0x80 | (((value >> 24) & 0x3F) as u8),
            0x80 | (((value >> 18) & 0x3F) as u8),
            0x80 | (((value >> 12) & 0x3F) as u8),
            0x80 | (((value >> 6) & 0x3F) as u8),
            0x80 | ((value & 0x3F) as u8),
        ])
    } else if value <= MAX_U36 {
        Ok(vec![
            0xFE,
            0x80 | (((value >> 30) & 0x3F) as u8),
            0x80 | (((value >> 24) & 0x3F) as u8),
            0x80 | (((value >> 18) & 0x3F) as u8),
            0x80 | (((value >> 12) & 0x3F) as u8),
            0x80 | (((value >> 6) & 0x3F) as u8),
            0x80 | ((value & 0x3F) as u8),
        ])
    } else {
        Err(FlacSpecError::InvalidUtf8CodedNumber)
    }
}

impl FlacFrameHeader {
    pub fn decode(bytes: &[u8]) -> Result<Self, FlacSpecError> {
        if bytes.len() < 6 {
            return Err(FlacSpecError::TruncatedFrameHeader);
        }
        let sync_word = u16::from_be_bytes([bytes[0], bytes[1]]);
        if (sync_word >> 2) != 0x3FFE {
            return Err(FlacSpecError::InvalidFrameSyncCode);
        }
        if (sync_word & 0x0002) != 0 {
            return Err(FlacSpecError::InvalidFrameReservedBit);
        }
        let blocking_strategy = if (sync_word & 0x0001) == 0 {
            FlacBlockingStrategy::FixedBlockSize
        } else {
            FlacBlockingStrategy::VariableBlockSize
        };

        let block_size_code = (bytes[2] >> 4) & 0x0F;
        let sample_rate_code = bytes[2] & 0x0F;
        let channel_code = (bytes[3] >> 4) & 0x0F;
        let sample_size_code = (bytes[3] >> 1) & 0x07;
        if (bytes[3] & 0x01) != 0 {
            return Err(FlacSpecError::InvalidFrameReservedBit);
        }

        let channel_assignment = match channel_code {
            0..=7 => FlacChannelAssignment::Independent(channel_code + 1),
            8 => FlacChannelAssignment::LeftSideStereo,
            9 => FlacChannelAssignment::RightSideStereo,
            10 => FlacChannelAssignment::MidSideStereo,
            _ => {
                return Err(FlacSpecError::InvalidFrameChannelAssignment { code: channel_code });
            }
        };

        let bits_per_sample = match sample_size_code {
            0 => None,
            1 => Some(8),
            2 => Some(12),
            4 => Some(16),
            5 => Some(20),
            6 => Some(24),
            7 => Some(32),
            _ => {
                return Err(FlacSpecError::InvalidFrameSampleSizeCode {
                    code: sample_size_code,
                });
            }
        };

        let mut cursor = 4usize;
        let (frame_or_sample_number, utf8_len) = decode_flac_utf8_number(&bytes[cursor..])?;
        cursor += utf8_len;

        let block_size = match block_size_code {
            0 => {
                return Err(FlacSpecError::InvalidFrameBlockSizeCode {
                    code: block_size_code,
                });
            }
            1 => 192,
            2..=5 => 576u16 << (block_size_code - 2),
            6 => {
                if bytes.len() <= cursor {
                    return Err(FlacSpecError::TruncatedFrameHeader);
                }
                let val = bytes[cursor] as u16 + 1;
                cursor += 1;
                val
            }
            7 => {
                if bytes.len() < cursor + 2 {
                    return Err(FlacSpecError::TruncatedFrameHeader);
                }
                let val = u16::from_be_bytes([bytes[cursor], bytes[cursor + 1]])
                    .checked_add(1)
                    .ok_or(FlacSpecError::InvalidFrameBlockSizeCode {
                        code: block_size_code,
                    })?;
                cursor += 2;
                val
            }
            8..=15 => 256u16 << (block_size_code - 8),
            _ => {
                return Err(FlacSpecError::InvalidFrameBlockSizeCode {
                    code: block_size_code,
                });
            }
        };

        let sample_rate_hz = match sample_rate_code {
            0 => None,
            1 => Some(88_200),
            2 => Some(176_400),
            3 => Some(192_000),
            4 => Some(8_000),
            5 => Some(16_000),
            6 => Some(22_050),
            7 => Some(24_000),
            8 => Some(32_000),
            9 => Some(44_100),
            10 => Some(48_000),
            11 => Some(96_000),
            12 => {
                if bytes.len() <= cursor {
                    return Err(FlacSpecError::TruncatedFrameHeader);
                }
                let val = bytes[cursor] as u32 * 1000;
                cursor += 1;
                Some(val)
            }
            13 => {
                if bytes.len() < cursor + 2 {
                    return Err(FlacSpecError::TruncatedFrameHeader);
                }
                let val = u16::from_be_bytes([bytes[cursor], bytes[cursor + 1]]) as u32;
                cursor += 2;
                Some(val)
            }
            14 => {
                if bytes.len() < cursor + 2 {
                    return Err(FlacSpecError::TruncatedFrameHeader);
                }
                let val = u16::from_be_bytes([bytes[cursor], bytes[cursor + 1]]) as u32 * 10;
                cursor += 2;
                Some(val)
            }
            _ => {
                return Err(FlacSpecError::InvalidFrameSampleRateCode {
                    code: sample_rate_code,
                });
            }
        };

        if bytes.len() <= cursor {
            return Err(FlacSpecError::TruncatedFrameHeader);
        }
        let stored_crc = bytes[cursor];
        let computed_crc = flac_crc8(&bytes[..cursor]);
        if computed_crc != stored_crc {
            return Err(FlacSpecError::FrameHeaderCrc8Mismatch {
                computed: computed_crc,
                stored: stored_crc,
            });
        }
        let header_len = cursor + 1;

        Ok(Self {
            blocking_strategy,
            block_size,
            sample_rate_hz,
            channel_assignment,
            bits_per_sample,
            frame_or_sample_number,
            header_len,
            crc8: stored_crc,
        })
    }

    pub fn build_header_bytes(
        blocking_strategy: FlacBlockingStrategy,
        block_size: u16,
        sample_rate_hz: Option<u32>,
        channel_assignment: FlacChannelAssignment,
        bits_per_sample: Option<u8>,
        frame_or_sample_number: u64,
    ) -> Result<Vec<u8>, FlacSpecError> {
        let mut out = Vec::with_capacity(16);
        let sync_second = match blocking_strategy {
            FlacBlockingStrategy::FixedBlockSize => 0xF8u8,
            FlacBlockingStrategy::VariableBlockSize => 0xF9u8,
        };
        out.push(0xFF);
        out.push(sync_second);

        let (bs_code, bs_ext): (u8, Vec<u8>) = match block_size {
            192 => (1, Vec::new()),
            576 => (2, Vec::new()),
            1152 => (3, Vec::new()),
            2304 => (4, Vec::new()),
            4608 => (5, Vec::new()),
            256 => (8, Vec::new()),
            512 => (9, Vec::new()),
            1024 => (10, Vec::new()),
            2048 => (11, Vec::new()),
            4096 => (12, Vec::new()),
            8192 => (13, Vec::new()),
            16384 => (14, Vec::new()),
            32768 => (15, Vec::new()),
            16..=256 => (6, vec![(block_size - 1) as u8]),
            257..=65535 => (7, (block_size - 1).to_be_bytes().to_vec()),
            _ => return Err(FlacSpecError::InvalidFrameBlockSizeCode { code: 0 }),
        };

        let (sr_code, sr_ext): (u8, Vec<u8>) = match sample_rate_hz {
            None => (0, Vec::new()),
            Some(88_200) => (1, Vec::new()),
            Some(176_400) => (2, Vec::new()),
            Some(192_000) => (3, Vec::new()),
            Some(8_000) => (4, Vec::new()),
            Some(16_000) => (5, Vec::new()),
            Some(22_050) => (6, Vec::new()),
            Some(24_000) => (7, Vec::new()),
            Some(32_000) => (8, Vec::new()),
            Some(44_100) => (9, Vec::new()),
            Some(48_000) => (10, Vec::new()),
            Some(96_000) => (11, Vec::new()),
            Some(rate) if rate > 0 && rate <= 255_000 && rate.is_multiple_of(1000) => {
                (12, vec![(rate / 1000) as u8])
            }
            Some(rate) if rate > 0 && rate <= 65_535 => (13, (rate as u16).to_be_bytes().to_vec()),
            Some(rate) if rate > 0 && rate <= 655_350 && rate.is_multiple_of(10) => {
                (14, ((rate / 10) as u16).to_be_bytes().to_vec())
            }
            Some(_) => return Err(FlacSpecError::InvalidFrameSampleRateCode { code: 15 }),
        };

        let ch_code = match channel_assignment {
            FlacChannelAssignment::Independent(ch) if (1..=8).contains(&ch) => ch - 1,
            FlacChannelAssignment::Independent(_) => {
                return Err(FlacSpecError::InvalidFrameChannelAssignment { code: 15 });
            }
            FlacChannelAssignment::LeftSideStereo => 8,
            FlacChannelAssignment::RightSideStereo => 9,
            FlacChannelAssignment::MidSideStereo => 10,
        };

        let bps_code = match bits_per_sample {
            None => 0,
            Some(8) => 1,
            Some(12) => 2,
            Some(16) => 4,
            Some(20) => 5,
            Some(24) => 6,
            Some(32) => 7,
            Some(_) => return Err(FlacSpecError::InvalidFrameSampleSizeCode { code: 3 }),
        };

        out.push((bs_code << 4) | sr_code);
        out.push((ch_code << 4) | (bps_code << 1));
        out.extend_from_slice(&encode_flac_utf8_number(frame_or_sample_number)?);
        out.extend_from_slice(&bs_ext);
        out.extend_from_slice(&sr_ext);
        let crc = flac_crc8(&out);
        out.push(crc);
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
