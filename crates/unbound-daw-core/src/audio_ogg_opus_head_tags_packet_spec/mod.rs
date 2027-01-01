use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const OGG_CAPTURE_PATTERN: [u8; 4] = *b"OggS";
const OGG_STREAM_STRUCTURE_VERSION: u8 = 0;
const OGG_PAGE_HEADER_FIXED_LEN: usize = 27;
const OGG_MAX_SEGMENTS_PER_PAGE: usize = 255;
const OGG_MAX_SEGMENT_LEN: usize = 255;
const OGG_MAX_PAYLOAD_BYTES_PER_PAGE: usize = OGG_MAX_SEGMENTS_PER_PAGE * OGG_MAX_SEGMENT_LEN;
const OGG_CRC32_POLYNOMIAL: u32 = 0x04C1_1DB7;
const OGG_CRC_FIELD_OFFSET: usize = 22;
const OGG_CRC_FIELD_LEN: usize = 4;
const OGG_GRANULE_UNSET: u64 = u64::MAX;

const OPUS_HEAD_MAGIC: [u8; 8] = *b"OpusHead";
const OPUS_TAGS_MAGIC: [u8; 8] = *b"OpusTags";
const OPUS_HEAD_MIN_LEN: usize = 19;
const OPUS_TAGS_MIN_LEN: usize = 16;
const OPUS_HEAD_DEFAULT_VERSION: u8 = 1;
const OPUS_INTERNAL_SAMPLE_RATE_HZ: u32 = 48_000;
const OPUS_SILENT_CHANNEL_INDEX: u8 = 255;
const Q7_8_SCALE: f64 = 256.0;
const R128_REFERENCE_LUFS: f64 = -23.0;
const R128_TRACK_GAIN_KEY: &str = "R128_TRACK_GAIN";
const R128_ALBUM_GAIN_KEY: &str = "R128_ALBUM_GAIN";

const fn build_ogg_crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = (i as u32) << 24;
        let mut bit = 0usize;
        while bit < 8 {
            if (crc & 0x8000_0000) != 0 {
                crc = (crc << 1) ^ OGG_CRC32_POLYNOMIAL;
            } else {
                crc <<= 1;
            }
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const OGG_CRC32_TABLE: [u32; 256] = build_ogg_crc32_table();

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OggOpusPacketSpecError {
    PageBufferTooShort {
        actual: usize,
        minimum: usize,
    },
    InvalidOggCapturePattern {
        actual: [u8; 4],
    },
    UnsupportedOggStreamStructureVersion {
        version: u8,
    },
    InvalidOggHeaderTypeFlags {
        flags: u8,
    },
    TruncatedSegmentTable {
        expected: usize,
        actual: usize,
    },
    TruncatedPagePayload {
        expected: usize,
        actual: usize,
    },
    PagePayloadTooLarge {
        actual: usize,
        maximum: usize,
    },
    SegmentTableTooLarge {
        actual: usize,
        maximum: usize,
    },
    OggCrc32Mismatch {
        expected: u32,
        actual: u32,
    },
    PacketContinuationWithoutOpenPacket,
    UnexpectedPacketStartWhileContinuing,
    UnterminatedPacketAtEndOfPages,
    PageSequenceMismatch {
        expected: u32,
        actual: u32,
    },
    BitstreamSerialMismatch {
        expected: u32,
        actual: u32,
    },
    OpusHeadTooShort {
        actual: usize,
        minimum: usize,
    },
    InvalidOpusHeadMagic {
        actual: [u8; 8],
    },
    UnsupportedOpusHeadVersion {
        version: u8,
    },
    InvalidOpusChannelCount {
        channels: u8,
    },
    InvalidChannelMappingFamily {
        family: u8,
        channels: u8,
    },
    InvalidOpusHeadLengthForFamily {
        family: u8,
        expected: usize,
        actual: usize,
    },
    InvalidChannelMappingTable {
        stream_count: u8,
        coupled_count: u8,
        channels: u8,
        detail: String,
    },
    OpusTagsTooShort {
        actual: usize,
        minimum: usize,
    },
    InvalidOpusTagsMagic {
        actual: [u8; 8],
    },
    TruncatedVendorString {
        expected: usize,
        remaining: usize,
    },
    InvalidVendorStringUtf8,
    TruncatedCommentCount {
        remaining: usize,
    },
    TruncatedCommentEntry {
        index: usize,
        expected: usize,
        remaining: usize,
    },
    InvalidCommentUtf8 {
        index: usize,
    },
    InvalidCommentFormat {
        index: usize,
    },
    InvalidCommentFieldName {
        field: String,
    },
    LengthFieldOverflow {
        field: &'static str,
        length: usize,
    },
    InvalidR128GainTag {
        field: String,
        raw_value: String,
    },
    OpusHeaderPageConstraintViolation {
        detail: String,
    },
}

impl fmt::Display for OggOpusPacketSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PageBufferTooShort { actual, minimum } => {
                write!(
                    f,
                    "Ogg 页缓冲区长度不足：实际 {} 字节，至少需要 {} 字节",
                    actual, minimum
                )
            }
            Self::InvalidOggCapturePattern { actual } => {
                write!(f, "Ogg 捕获模式无效：期望 OggS，实际为 {:02X?}", actual)
            }
            Self::UnsupportedOggStreamStructureVersion { version } => {
                write!(f, "不支持的 Ogg 流结构版本：{}（规范要求为 0）", version)
            }
            Self::InvalidOggHeaderTypeFlags { flags } => {
                write!(f, "Ogg 页头类型标志包含未定义的保留位：0x{:02X}", flags)
            }
            Self::TruncatedSegmentTable { expected, actual } => {
                write!(
                    f,
                    "Ogg 分段表被截断：期望 {} 字节，实际仅余 {} 字节",
                    expected, actual
                )
            }
            Self::TruncatedPagePayload { expected, actual } => {
                write!(
                    f,
                    "Ogg 页载荷被截断：期望 {} 字节，实际仅余 {} 字节",
                    expected, actual
                )
            }
            Self::PagePayloadTooLarge { actual, maximum } => {
                write!(
                    f,
                    "Ogg 单页载荷超出上限：实际 {} 字节，最大允许 {} 字节",
                    actual, maximum
                )
            }
            Self::SegmentTableTooLarge { actual, maximum } => {
                write!(
                    f,
                    "Ogg 分段表项数超出上限：实际 {} 项，最大允许 {} 项",
                    actual, maximum
                )
            }
            Self::OggCrc32Mismatch { expected, actual } => {
                write!(
                    f,
                    "Ogg 页 CRC-32 校验失败：期望 0x{:08X}，实际计算为 0x{:08X}",
                    expected, actual
                )
            }
            Self::PacketContinuationWithoutOpenPacket => {
                write!(f, "收到续包标志页，但前序不存在未封闭的数据分组")
            }
            Self::UnexpectedPacketStartWhileContinuing => {
                write!(f, "前序数据分组尚未封闭，却收到未标记续包的新页")
            }
            Self::UnterminatedPacketAtEndOfPages => {
                write!(f, "所有 Ogg 页解析完毕后仍存在未封闭的数据分组")
            }
            Self::PageSequenceMismatch { expected, actual } => {
                write!(f, "Ogg 页序号不连续：期望 {}，实际为 {}", expected, actual)
            }
            Self::BitstreamSerialMismatch { expected, actual } => {
                write!(
                    f,
                    "Ogg 比特流序列号不一致：期望 0x{:08X}，实际为 0x{:08X}",
                    expected, actual
                )
            }
            Self::OpusHeadTooShort { actual, minimum } => {
                write!(
                    f,
                    "OpusHead 数据包长度不足：实际 {} 字节，至少需要 {} 字节",
                    actual, minimum
                )
            }
            Self::InvalidOpusHeadMagic { actual } => {
                write!(
                    f,
                    "OpusHead 魔数标识无效：期望 OpusHead，实际为 {:02X?}",
                    actual
                )
            }
            Self::UnsupportedOpusHeadVersion { version } => {
                write!(
                    f,
                    "不支持的 OpusHead 版本号：{}（主版本号必须为 0，合法范围 1..=15）",
                    version
                )
            }
            Self::InvalidOpusChannelCount { channels } => {
                write!(f, "Opus 输出声道数无效：{}（至少为 1 声道）", channels)
            }
            Self::InvalidChannelMappingFamily { family, channels } => {
                write!(
                    f,
                    "Opus 通道映射族 {} 与输出声道数 {} 不兼容",
                    family, channels
                )
            }
            Self::InvalidOpusHeadLengthForFamily {
                family,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "通道映射族 {} 对应的 OpusHead 长度不匹配：期望 {} 字节，实际 {} 字节",
                    family, expected, actual
                )
            }
            Self::InvalidChannelMappingTable {
                stream_count,
                coupled_count,
                channels,
                detail,
            } => {
                write!(
                    f,
                    "Opus 通道映射表无效（流数={}，耦合流数={}，声道数={}）：{}",
                    stream_count, coupled_count, channels, detail
                )
            }
            Self::OpusTagsTooShort { actual, minimum } => {
                write!(
                    f,
                    "OpusTags 数据包长度不足：实际 {} 字节，至少需要 {} 字节",
                    actual, minimum
                )
            }
            Self::InvalidOpusTagsMagic { actual } => {
                write!(
                    f,
                    "OpusTags 魔数标识无效：期望 OpusTags，实际为 {:02X?}",
                    actual
                )
            }
            Self::TruncatedVendorString {
                expected,
                remaining,
            } => {
                write!(
                    f,
                    "OpusTags 编码器厂商字符串被截断：期望 {} 字节，剩余 {} 字节",
                    expected, remaining
                )
            }
            Self::InvalidVendorStringUtf8 => {
                write!(f, "OpusTags 编码器厂商字符串不是合法的 UTF-8 文本")
            }
            Self::TruncatedCommentCount { remaining } => {
                write!(
                    f,
                    "OpusTags 用户标签计数域被截断：仅余 {} 字节，需要 4 字节",
                    remaining
                )
            }
            Self::TruncatedCommentEntry {
                index,
                expected,
                remaining,
            } => {
                write!(
                    f,
                    "OpusTags 第 {} 条用户标签被截断：期望 {} 字节，剩余 {} 字节",
                    index, expected, remaining
                )
            }
            Self::InvalidCommentUtf8 { index } => {
                write!(f, "OpusTags 第 {} 条用户标签不是合法的 UTF-8 文本", index)
            }
            Self::InvalidCommentFormat { index } => {
                write!(
                    f,
                    "OpusTags 第 {} 条用户标签格式无效：必须为 键名=值 且键名非空",
                    index
                )
            }
            Self::InvalidCommentFieldName { field } => {
                write!(
                    f,
                    "OpusTags 用户标签键名无效：\"{}\"（仅允许 ASCII 0x20..=0x7D 且不含等号）",
                    field
                )
            }
            Self::LengthFieldOverflow { field, length } => {
                write!(f, "字段 {} 长度 {} 超出 32 位无符号整数上限", field, length)
            }
            Self::InvalidR128GainTag { field, raw_value } => {
                write!(
                    f,
                    "R128 响度标签 {} 的值 \"{}\" 无效（必须为有符号 16 位十进制整数）",
                    field, raw_value
                )
            }
            Self::OpusHeaderPageConstraintViolation { detail } => {
                write!(f, "Ogg/Opus 头部页规范校验失败：{}", detail)
            }
        }
    }
}

impl Error for OggOpusPacketSpecError {}

pub struct OggOpusSpecConstants;

impl OggOpusSpecConstants {
    pub fn ogg_capture_pattern() -> [u8; 4] {
        OGG_CAPTURE_PATTERN
    }

    pub fn ogg_stream_structure_version() -> u8 {
        OGG_STREAM_STRUCTURE_VERSION
    }

    pub fn ogg_page_header_fixed_len() -> usize {
        OGG_PAGE_HEADER_FIXED_LEN
    }

    pub fn ogg_max_segments_per_page() -> usize {
        OGG_MAX_SEGMENTS_PER_PAGE
    }

    pub fn ogg_max_payload_bytes_per_page() -> usize {
        OGG_MAX_PAYLOAD_BYTES_PER_PAGE
    }

    pub fn ogg_crc32_polynomial() -> u32 {
        OGG_CRC32_POLYNOMIAL
    }

    pub fn ogg_granule_unset() -> u64 {
        OGG_GRANULE_UNSET
    }

    pub fn opus_head_magic() -> [u8; 8] {
        OPUS_HEAD_MAGIC
    }

    pub fn opus_tags_magic() -> [u8; 8] {
        OPUS_TAGS_MAGIC
    }

    pub fn opus_internal_sample_rate_hz() -> u32 {
        OPUS_INTERNAL_SAMPLE_RATE_HZ
    }

    pub fn opus_silent_channel_index() -> u8 {
        OPUS_SILENT_CHANNEL_INDEX
    }

    pub fn r128_reference_lufs() -> f64 {
        R128_REFERENCE_LUFS
    }
}

pub fn compute_ogg_crc32(data: &[u8]) -> u32 {
    let mut crc = 0u32;
    for &byte in data {
        let index = ((crc >> 24) as u8 ^ byte) as usize;
        crc = (crc << 8) ^ OGG_CRC32_TABLE[index];
    }
    crc
}

pub fn compute_ogg_page_crc32(raw_page: &[u8]) -> Result<u32, OggOpusPacketSpecError> {
    if raw_page.len() < OGG_PAGE_HEADER_FIXED_LEN {
        return Err(OggOpusPacketSpecError::PageBufferTooShort {
            actual: raw_page.len(),
            minimum: OGG_PAGE_HEADER_FIXED_LEN,
        });
    }
    let mut crc = 0u32;
    for (idx, &byte) in raw_page.iter().enumerate() {
        let effective =
            if (OGG_CRC_FIELD_OFFSET..OGG_CRC_FIELD_OFFSET + OGG_CRC_FIELD_LEN).contains(&idx) {
                0u8
            } else {
                byte
            };
        let table_idx = ((crc >> 24) as u8 ^ effective) as usize;
        crc = (crc << 8) ^ OGG_CRC32_TABLE[table_idx];
    }
    Ok(crc)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OggHeaderTypeFlags {
    pub continued_packet: bool,
    pub beginning_of_stream: bool,
    pub end_of_stream: bool,
}

impl OggHeaderTypeFlags {
    pub fn from_byte(byte: u8) -> Result<Self, OggOpusPacketSpecError> {
        if (byte & 0xF8) != 0 {
            return Err(OggOpusPacketSpecError::InvalidOggHeaderTypeFlags { flags: byte });
        }
        Ok(Self {
            continued_packet: (byte & 0x01) != 0,
            beginning_of_stream: (byte & 0x02) != 0,
            end_of_stream: (byte & 0x04) != 0,
        })
    }

    pub fn to_byte(&self) -> u8 {
        let mut value = 0u8;
        if self.continued_packet {
            value |= 0x01;
        }
        if self.beginning_of_stream {
            value |= 0x02;
        }
        if self.end_of_stream {
            value |= 0x04;
        }
        value
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggPageHeader {
    pub version: u8,
    pub flags: OggHeaderTypeFlags,
    pub granule_position: u64,
    pub bitstream_serial_number: u32,
    pub page_sequence_number: u32,
    pub crc_checksum: u32,
    pub segment_table: Vec<u8>,
}

impl OggPageHeader {
    pub fn is_granule_unset(&self) -> bool {
        self.granule_position == OGG_GRANULE_UNSET
    }

    pub fn payload_len(&self) -> usize {
        self.segment_table.iter().map(|&v| v as usize).sum()
    }

    pub fn total_page_len(&self) -> usize {
        OGG_PAGE_HEADER_FIXED_LEN + self.segment_table.len() + self.payload_len()
    }

    pub fn packet_segment_spans(&self) -> Vec<(usize, usize, bool)> {
        decode_lacing_values(&self.segment_table)
    }
}

pub fn decode_lacing_values(segment_table: &[u8]) -> Vec<(usize, usize, bool)> {
    let mut spans = Vec::new();
    let mut offset = 0usize;
    let mut current_start = 0usize;
    let mut current_len = 0usize;
    let mut in_packet = false;

    for &lacing in segment_table {
        if !in_packet {
            current_start = offset;
            current_len = 0;
            in_packet = true;
        }
        let seg_len = lacing as usize;
        current_len += seg_len;
        offset += seg_len;
        if lacing < OGG_MAX_SEGMENT_LEN as u8 {
            spans.push((current_start, current_len, true));
            in_packet = false;
        }
    }

    if in_packet {
        spans.push((current_start, current_len, false));
    }

    spans
}

pub fn build_segment_table_for_packets(
    packets: &[&[u8]],
) -> Result<Vec<u8>, OggOpusPacketSpecError> {
    let mut table = Vec::new();
    for packet in packets {
        let mut remaining = packet.len();
        loop {
            if remaining >= OGG_MAX_SEGMENT_LEN {
                table.push(OGG_MAX_SEGMENT_LEN as u8);
                remaining -= OGG_MAX_SEGMENT_LEN;
            } else {
                table.push(remaining as u8);
                break;
            }
        }
    }
    if table.len() > OGG_MAX_SEGMENTS_PER_PAGE {
        return Err(OggOpusPacketSpecError::SegmentTableTooLarge {
            actual: table.len(),
            maximum: OGG_MAX_SEGMENTS_PER_PAGE,
        });
    }
    Ok(table)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggPage {
    pub header: OggPageHeader,
    pub payload: Vec<u8>,
}

impl OggPage {
    pub fn from_single_packet(
        serial: u32,
        sequence: u32,
        granule_position: u64,
        flags: OggHeaderTypeFlags,
        packet: &[u8],
    ) -> Result<Self, OggOpusPacketSpecError> {
        let segment_table = build_segment_table_for_packets(&[packet])?;
        if packet.len() > OGG_MAX_PAYLOAD_BYTES_PER_PAGE {
            return Err(OggOpusPacketSpecError::PagePayloadTooLarge {
                actual: packet.len(),
                maximum: OGG_MAX_PAYLOAD_BYTES_PER_PAGE,
            });
        }
        let header = OggPageHeader {
            version: OGG_STREAM_STRUCTURE_VERSION,
            flags,
            granule_position,
            bitstream_serial_number: serial,
            page_sequence_number: sequence,
            crc_checksum: 0,
            segment_table,
        };
        let mut page = Self {
            header,
            payload: packet.to_vec(),
        };
        let encoded = page.encode()?;
        let crc = u32::from_le_bytes([
            encoded[OGG_CRC_FIELD_OFFSET],
            encoded[OGG_CRC_FIELD_OFFSET + 1],
            encoded[OGG_CRC_FIELD_OFFSET + 2],
            encoded[OGG_CRC_FIELD_OFFSET + 3],
        ]);
        page.header.crc_checksum = crc;
        Ok(page)
    }

    pub fn encode(&self) -> Result<Vec<u8>, OggOpusPacketSpecError> {
        if self.header.version != OGG_STREAM_STRUCTURE_VERSION {
            return Err(
                OggOpusPacketSpecError::UnsupportedOggStreamStructureVersion {
                    version: self.header.version,
                },
            );
        }
        if self.header.segment_table.len() > OGG_MAX_SEGMENTS_PER_PAGE {
            return Err(OggOpusPacketSpecError::SegmentTableTooLarge {
                actual: self.header.segment_table.len(),
                maximum: OGG_MAX_SEGMENTS_PER_PAGE,
            });
        }
        let expected_payload = self.header.payload_len();
        if expected_payload > OGG_MAX_PAYLOAD_BYTES_PER_PAGE {
            return Err(OggOpusPacketSpecError::PagePayloadTooLarge {
                actual: expected_payload,
                maximum: OGG_MAX_PAYLOAD_BYTES_PER_PAGE,
            });
        }
        if self.payload.len() != expected_payload {
            return Err(OggOpusPacketSpecError::TruncatedPagePayload {
                expected: expected_payload,
                actual: self.payload.len(),
            });
        }

        let total_len =
            OGG_PAGE_HEADER_FIXED_LEN + self.header.segment_table.len() + expected_payload;
        let mut out = Vec::with_capacity(total_len);
        out.extend_from_slice(&OGG_CAPTURE_PATTERN);
        out.push(self.header.version);
        out.push(self.header.flags.to_byte());
        out.extend_from_slice(&self.header.granule_position.to_le_bytes());
        out.extend_from_slice(&self.header.bitstream_serial_number.to_le_bytes());
        out.extend_from_slice(&self.header.page_sequence_number.to_le_bytes());
        out.extend_from_slice(&[0u8; OGG_CRC_FIELD_LEN]);
        out.push(self.header.segment_table.len() as u8);
        out.extend_from_slice(&self.header.segment_table);
        out.extend_from_slice(&self.payload);

        let crc = compute_ogg_crc32(&out);
        let crc_bytes = crc.to_le_bytes();
        out[OGG_CRC_FIELD_OFFSET..OGG_CRC_FIELD_OFFSET + OGG_CRC_FIELD_LEN]
            .copy_from_slice(&crc_bytes);
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<(Self, usize), OggOpusPacketSpecError> {
        if bytes.len() < OGG_PAGE_HEADER_FIXED_LEN {
            return Err(OggOpusPacketSpecError::PageBufferTooShort {
                actual: bytes.len(),
                minimum: OGG_PAGE_HEADER_FIXED_LEN,
            });
        }
        let capture = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if capture != OGG_CAPTURE_PATTERN {
            return Err(OggOpusPacketSpecError::InvalidOggCapturePattern { actual: capture });
        }
        let version = bytes[4];
        if version != OGG_STREAM_STRUCTURE_VERSION {
            return Err(OggOpusPacketSpecError::UnsupportedOggStreamStructureVersion { version });
        }
        let flags = OggHeaderTypeFlags::from_byte(bytes[5])?;
        let granule_position = u64::from_le_bytes([
            bytes[6], bytes[7], bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13],
        ]);
        let bitstream_serial_number =
            u32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]);
        let page_sequence_number = u32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
        let crc_checksum = u32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]);
        let page_segments = bytes[26] as usize;

        let seg_end = OGG_PAGE_HEADER_FIXED_LEN + page_segments;
        if bytes.len() < seg_end {
            return Err(OggOpusPacketSpecError::TruncatedSegmentTable {
                expected: page_segments,
                actual: bytes.len() - OGG_PAGE_HEADER_FIXED_LEN,
            });
        }
        let segment_table = bytes[OGG_PAGE_HEADER_FIXED_LEN..seg_end].to_vec();
        let payload_len: usize = segment_table.iter().map(|&v| v as usize).sum();
        let total_len = seg_end + payload_len;
        if bytes.len() < total_len {
            return Err(OggOpusPacketSpecError::TruncatedPagePayload {
                expected: payload_len,
                actual: bytes.len() - seg_end,
            });
        }

        let raw_page = &bytes[..total_len];
        let computed_crc = compute_ogg_page_crc32(raw_page)?;
        if computed_crc != crc_checksum {
            return Err(OggOpusPacketSpecError::OggCrc32Mismatch {
                expected: crc_checksum,
                actual: computed_crc,
            });
        }

        let payload = bytes[seg_end..total_len].to_vec();
        let header = OggPageHeader {
            version,
            flags,
            granule_position,
            bitstream_serial_number,
            page_sequence_number,
            crc_checksum,
            segment_table,
        };
        Ok((Self { header, payload }, total_len))
    }
}

pub fn pack_packet_into_pages(
    serial: u32,
    starting_sequence: u32,
    final_granule_position: u64,
    beginning_of_stream: bool,
    end_of_stream: bool,
    packet: &[u8],
) -> Result<Vec<OggPage>, OggOpusPacketSpecError> {
    let mut all_segments = Vec::new();
    let mut remaining = packet.len();
    loop {
        if remaining >= OGG_MAX_SEGMENT_LEN {
            all_segments.push(OGG_MAX_SEGMENT_LEN as u8);
            remaining -= OGG_MAX_SEGMENT_LEN;
        } else {
            all_segments.push(remaining as u8);
            break;
        }
    }

    let mut pages = Vec::new();
    let mut seg_cursor = 0usize;
    let mut payload_cursor = 0usize;
    let mut page_index = 0u32;

    while seg_cursor < all_segments.len() {
        let seg_end = (seg_cursor + OGG_MAX_SEGMENTS_PER_PAGE).min(all_segments.len());
        let page_segments = all_segments[seg_cursor..seg_end].to_vec();
        let page_payload_len: usize = page_segments.iter().map(|&v| v as usize).sum();
        let page_payload = packet[payload_cursor..payload_cursor + page_payload_len].to_vec();
        let is_first = page_index == 0;
        let is_last = seg_end == all_segments.len();

        let flags = OggHeaderTypeFlags {
            continued_packet: !is_first,
            beginning_of_stream: is_first && beginning_of_stream,
            end_of_stream: is_last && end_of_stream,
        };
        let granule_position = if is_last {
            final_granule_position
        } else {
            OGG_GRANULE_UNSET
        };

        let mut page = OggPage {
            header: OggPageHeader {
                version: OGG_STREAM_STRUCTURE_VERSION,
                flags,
                granule_position,
                bitstream_serial_number: serial,
                page_sequence_number: starting_sequence + page_index,
                crc_checksum: 0,
                segment_table: page_segments,
            },
            payload: page_payload,
        };
        let encoded = page.encode()?;
        page.header.crc_checksum = u32::from_le_bytes([
            encoded[OGG_CRC_FIELD_OFFSET],
            encoded[OGG_CRC_FIELD_OFFSET + 1],
            encoded[OGG_CRC_FIELD_OFFSET + 2],
            encoded[OGG_CRC_FIELD_OFFSET + 3],
        ]);
        pages.push(page);

        seg_cursor = seg_end;
        payload_cursor += page_payload_len;
        page_index += 1;
    }

    Ok(pages)
}

pub fn extract_packets_from_pages(
    pages: &[OggPage],
) -> Result<Vec<Vec<u8>>, OggOpusPacketSpecError> {
    if pages.is_empty() {
        return Ok(Vec::new());
    }
    let expected_serial = pages[0].header.bitstream_serial_number;
    let mut expected_sequence = pages[0].header.page_sequence_number;

    let mut packets = Vec::new();
    let mut current_packet: Option<Vec<u8>> = None;

    for page in pages {
        if page.header.bitstream_serial_number != expected_serial {
            return Err(OggOpusPacketSpecError::BitstreamSerialMismatch {
                expected: expected_serial,
                actual: page.header.bitstream_serial_number,
            });
        }
        if page.header.page_sequence_number != expected_sequence {
            return Err(OggOpusPacketSpecError::PageSequenceMismatch {
                expected: expected_sequence,
                actual: page.header.page_sequence_number,
            });
        }
        expected_sequence = expected_sequence.wrapping_add(1);

        if page.header.flags.continued_packet {
            if current_packet.is_none() {
                return Err(OggOpusPacketSpecError::PacketContinuationWithoutOpenPacket);
            }
        } else if current_packet.is_some() {
            return Err(OggOpusPacketSpecError::UnexpectedPacketStartWhileContinuing);
        }

        let spans = page.header.packet_segment_spans();
        for (start, len, terminated) in spans {
            let slice = &page.payload[start..start + len];
            match current_packet.as_mut() {
                Some(buf) => buf.extend_from_slice(slice),
                None => current_packet = Some(slice.to_vec()),
            }
            if terminated {
                if let Some(finished) = current_packet.take() {
                    packets.push(finished);
                }
            }
        }
    }

    if current_packet.is_some() {
        return Err(OggOpusPacketSpecError::UnterminatedPacketAtEndOfPages);
    }

    Ok(packets)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpusChannelMappingFamily {
    MonoOrStereo,
    VorbisSurround,
    Discrete,
}

impl OpusChannelMappingFamily {
    pub fn from_u8(value: u8, channels: u8) -> Result<Self, OggOpusPacketSpecError> {
        match value {
            0 => Ok(Self::MonoOrStereo),
            1 => Ok(Self::VorbisSurround),
            255 => Ok(Self::Discrete),
            other => Err(OggOpusPacketSpecError::InvalidChannelMappingFamily {
                family: other,
                channels,
            }),
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Self::MonoOrStereo => 0,
            Self::VorbisSurround => 1,
            Self::Discrete => 255,
        }
    }

    pub fn describe_zh(self) -> &'static str {
        match self {
            Self::MonoOrStereo => "映射族 0（单声道或立体声）",
            Self::VorbisSurround => "映射族 1（Vorbis 环绕声布局）",
            Self::Discrete => "映射族 255（离散无定义多声道）",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusChannelMappingTable {
    pub stream_count: u8,
    pub coupled_count: u8,
    pub channel_mapping: Vec<u8>,
}

impl OpusChannelMappingTable {
    pub fn total_decoded_channels(&self) -> usize {
        self.stream_count as usize + self.coupled_count as usize
    }

    pub fn silent_channel_count(&self) -> usize {
        self.channel_mapping
            .iter()
            .filter(|&&idx| idx == OPUS_SILENT_CHANNEL_INDEX)
            .count()
    }

    pub fn validate(
        &self,
        output_channels: u8,
        family: OpusChannelMappingFamily,
    ) -> Result<(), OggOpusPacketSpecError> {
        if self.stream_count == 0 {
            return Err(OggOpusPacketSpecError::InvalidChannelMappingTable {
                stream_count: self.stream_count,
                coupled_count: self.coupled_count,
                channels: output_channels,
                detail: String::from("总流数必须大于等于 1"),
            });
        }
        if self.coupled_count > self.stream_count {
            return Err(OggOpusPacketSpecError::InvalidChannelMappingTable {
                stream_count: self.stream_count,
                coupled_count: self.coupled_count,
                channels: output_channels,
                detail: String::from("耦合流数不能大于总流数"),
            });
        }
        let decoded_total = self.total_decoded_channels();
        if decoded_total > 255 {
            return Err(OggOpusPacketSpecError::InvalidChannelMappingTable {
                stream_count: self.stream_count,
                coupled_count: self.coupled_count,
                channels: output_channels,
                detail: String::from("总流数与耦合流数之和不能超过 255"),
            });
        }
        if self.channel_mapping.len() != output_channels as usize {
            return Err(OggOpusPacketSpecError::InvalidChannelMappingTable {
                stream_count: self.stream_count,
                coupled_count: self.coupled_count,
                channels: output_channels,
                detail: format!(
                    "通道映射数组长度 {} 与输出声道数 {} 不一致",
                    self.channel_mapping.len(),
                    output_channels
                ),
            });
        }
        for (slot, &index) in self.channel_mapping.iter().enumerate() {
            if index != OPUS_SILENT_CHANNEL_INDEX && (index as usize) >= decoded_total {
                return Err(OggOpusPacketSpecError::InvalidChannelMappingTable {
                    stream_count: self.stream_count,
                    coupled_count: self.coupled_count,
                    channels: output_channels,
                    detail: format!(
                        "第 {} 个输出声道的映射索引 {} 超出有效解码声道范围 0..{}",
                        slot, index, decoded_total
                    ),
                });
            }
        }
        if family == OpusChannelMappingFamily::VorbisSurround && !(1..=8).contains(&output_channels)
        {
            return Err(OggOpusPacketSpecError::InvalidChannelMappingFamily {
                family: family.to_u8(),
                channels: output_channels,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusHead {
    pub version: u8,
    pub output_channels: u8,
    pub pre_skip: u16,
    pub input_sample_rate_hz: u32,
    pub output_gain_q7_8: i16,
    pub mapping_family: OpusChannelMappingFamily,
    pub mapping_table: Option<OpusChannelMappingTable>,
}

impl OpusHead {
    pub fn new_mono_or_stereo(
        output_channels: u8,
        pre_skip: u16,
        input_sample_rate_hz: u32,
        output_gain_q7_8: i16,
    ) -> Result<Self, OggOpusPacketSpecError> {
        let head = Self {
            version: OPUS_HEAD_DEFAULT_VERSION,
            output_channels,
            pre_skip,
            input_sample_rate_hz,
            output_gain_q7_8,
            mapping_family: OpusChannelMappingFamily::MonoOrStereo,
            mapping_table: None,
        };
        head.validate()?;
        Ok(head)
    }

    pub fn new_with_mapping(
        output_channels: u8,
        pre_skip: u16,
        input_sample_rate_hz: u32,
        output_gain_q7_8: i16,
        mapping_family: OpusChannelMappingFamily,
        mapping_table: OpusChannelMappingTable,
    ) -> Result<Self, OggOpusPacketSpecError> {
        let head = Self {
            version: OPUS_HEAD_DEFAULT_VERSION,
            output_channels,
            pre_skip,
            input_sample_rate_hz,
            output_gain_q7_8,
            mapping_family,
            mapping_table: Some(mapping_table),
        };
        head.validate()?;
        Ok(head)
    }

    pub fn validate(&self) -> Result<(), OggOpusPacketSpecError> {
        if self.version == 0 || (self.version >> 4) != 0 {
            return Err(OggOpusPacketSpecError::UnsupportedOpusHeadVersion {
                version: self.version,
            });
        }
        if self.output_channels == 0 {
            return Err(OggOpusPacketSpecError::InvalidOpusChannelCount {
                channels: self.output_channels,
            });
        }
        match self.mapping_family {
            OpusChannelMappingFamily::MonoOrStereo => {
                if self.output_channels != 1 && self.output_channels != 2 {
                    return Err(OggOpusPacketSpecError::InvalidChannelMappingFamily {
                        family: 0,
                        channels: self.output_channels,
                    });
                }
                if self.mapping_table.is_some() {
                    return Err(OggOpusPacketSpecError::InvalidChannelMappingTable {
                        stream_count: 0,
                        coupled_count: 0,
                        channels: self.output_channels,
                        detail: String::from("通道映射族 0 不允许携带扩展通道映射表"),
                    });
                }
            }
            OpusChannelMappingFamily::VorbisSurround => {
                if !(1..=8).contains(&self.output_channels) {
                    return Err(OggOpusPacketSpecError::InvalidChannelMappingFamily {
                        family: 1,
                        channels: self.output_channels,
                    });
                }
                match &self.mapping_table {
                    Some(table) => table.validate(self.output_channels, self.mapping_family)?,
                    None => {
                        return Err(OggOpusPacketSpecError::InvalidChannelMappingTable {
                            stream_count: 0,
                            coupled_count: 0,
                            channels: self.output_channels,
                            detail: String::from("通道映射族 1 必须提供通道映射表"),
                        });
                    }
                }
            }
            OpusChannelMappingFamily::Discrete => match &self.mapping_table {
                Some(table) => table.validate(self.output_channels, self.mapping_family)?,
                None => {
                    return Err(OggOpusPacketSpecError::InvalidChannelMappingTable {
                        stream_count: 0,
                        coupled_count: 0,
                        channels: self.output_channels,
                        detail: String::from("通道映射族 255 必须提供通道映射表"),
                    });
                }
            },
        }
        Ok(())
    }

    pub fn output_gain_db(&self) -> f64 {
        self.output_gain_q7_8 as f64 / Q7_8_SCALE
    }

    pub fn output_gain_linear(&self) -> f64 {
        10.0_f64.powf(self.output_gain_db() / 20.0)
    }

    pub fn pre_skip_duration_ms(&self) -> f64 {
        self.pre_skip as f64 * 1000.0 / OPUS_INTERNAL_SAMPLE_RATE_HZ as f64
    }

    pub fn vorbis_channel_layout_zh(&self) -> Option<&'static str> {
        if self.mapping_family != OpusChannelMappingFamily::VorbisSurround {
            return None;
        }
        match self.output_channels {
            1 => Some("单声道（中置）"),
            2 => Some("立体声（左、右）"),
            3 => Some("3.0 线性环绕声（左、中、右）"),
            4 => Some("4.0 四声道（前左、前右、后左、后右）"),
            5 => Some("5.0 环绕声（前左、中置、前右、后左、后右）"),
            6 => Some("5.1 环绕声（前左、中置、前右、后左、后右、低频效果）"),
            7 => Some("6.1 环绕声（前左、中置、前右、侧左、侧右、后中、低频效果）"),
            8 => Some("7.1 环绕声（前左、中置、前右、侧左、侧右、后左、后右、低频效果）"),
            _ => None,
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, OggOpusPacketSpecError> {
        self.validate()?;
        let capacity = match &self.mapping_table {
            Some(table) => OPUS_HEAD_MIN_LEN + 2 + table.channel_mapping.len(),
            None => OPUS_HEAD_MIN_LEN,
        };
        let mut out = Vec::with_capacity(capacity);
        out.extend_from_slice(&OPUS_HEAD_MAGIC);
        out.push(self.version);
        out.push(self.output_channels);
        out.extend_from_slice(&self.pre_skip.to_le_bytes());
        out.extend_from_slice(&self.input_sample_rate_hz.to_le_bytes());
        out.extend_from_slice(&self.output_gain_q7_8.to_le_bytes());
        out.push(self.mapping_family.to_u8());
        if let Some(table) = &self.mapping_table {
            out.push(table.stream_count);
            out.push(table.coupled_count);
            out.extend_from_slice(&table.channel_mapping);
        }
        Ok(out)
    }

    pub fn decode(packet: &[u8]) -> Result<Self, OggOpusPacketSpecError> {
        if packet.len() < OPUS_HEAD_MIN_LEN {
            return Err(OggOpusPacketSpecError::OpusHeadTooShort {
                actual: packet.len(),
                minimum: OPUS_HEAD_MIN_LEN,
            });
        }
        let magic = [
            packet[0], packet[1], packet[2], packet[3], packet[4], packet[5], packet[6], packet[7],
        ];
        if magic != OPUS_HEAD_MAGIC {
            return Err(OggOpusPacketSpecError::InvalidOpusHeadMagic { actual: magic });
        }
        let version = packet[8];
        if version == 0 || (version >> 4) != 0 {
            return Err(OggOpusPacketSpecError::UnsupportedOpusHeadVersion { version });
        }
        let output_channels = packet[9];
        if output_channels == 0 {
            return Err(OggOpusPacketSpecError::InvalidOpusChannelCount {
                channels: output_channels,
            });
        }
        let pre_skip = u16::from_le_bytes([packet[10], packet[11]]);
        let input_sample_rate_hz =
            u32::from_le_bytes([packet[12], packet[13], packet[14], packet[15]]);
        let output_gain_q7_8 = i16::from_le_bytes([packet[16], packet[17]]);
        let mapping_family = OpusChannelMappingFamily::from_u8(packet[18], output_channels)?;

        let mapping_table = match mapping_family {
            OpusChannelMappingFamily::MonoOrStereo => {
                if packet.len() != OPUS_HEAD_MIN_LEN {
                    return Err(OggOpusPacketSpecError::InvalidOpusHeadLengthForFamily {
                        family: 0,
                        expected: OPUS_HEAD_MIN_LEN,
                        actual: packet.len(),
                    });
                }
                None
            }
            OpusChannelMappingFamily::VorbisSurround | OpusChannelMappingFamily::Discrete => {
                let expected = OPUS_HEAD_MIN_LEN + 2 + output_channels as usize;
                if packet.len() != expected {
                    return Err(OggOpusPacketSpecError::InvalidOpusHeadLengthForFamily {
                        family: mapping_family.to_u8(),
                        expected,
                        actual: packet.len(),
                    });
                }
                let stream_count = packet[19];
                let coupled_count = packet[20];
                let channel_mapping = packet[21..expected].to_vec();
                Some(OpusChannelMappingTable {
                    stream_count,
                    coupled_count,
                    channel_mapping,
                })
            }
        };

        let head = Self {
            version,
            output_channels,
            pre_skip,
            input_sample_rate_hz,
            output_gain_q7_8,
            mapping_family,
            mapping_table,
        };
        head.validate()?;
        Ok(head)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpusR128LoudnessTags {
    pub track_gain_q7_8: Option<i16>,
    pub album_gain_q7_8: Option<i16>,
}

impl OpusR128LoudnessTags {
    pub fn track_gain_db(&self) -> Option<f64> {
        self.track_gain_q7_8.map(|v| v as f64 / Q7_8_SCALE)
    }

    pub fn album_gain_db(&self) -> Option<f64> {
        self.album_gain_q7_8.map(|v| v as f64 / Q7_8_SCALE)
    }

    pub fn effective_track_gain_db(&self, head: &OpusHead) -> f64 {
        let total_q7_8 =
            i32::from(head.output_gain_q7_8) + i32::from(self.track_gain_q7_8.unwrap_or(0));
        total_q7_8 as f64 / Q7_8_SCALE
    }

    pub fn effective_album_gain_db(&self, head: &OpusHead) -> f64 {
        let total_q7_8 =
            i32::from(head.output_gain_q7_8) + i32::from(self.album_gain_q7_8.unwrap_or(0));
        total_q7_8 as f64 / Q7_8_SCALE
    }

    pub fn target_reference_lufs() -> f64 {
        R128_REFERENCE_LUFS
    }
}

fn is_valid_comment_field_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| (0x20..=0x7D).contains(&b) && b != b'=')
}

fn parse_r128_i16_strict(field: &str, raw: &str) -> Result<i16, OggOpusPacketSpecError> {
    if raw.is_empty() {
        return Err(OggOpusPacketSpecError::InvalidR128GainTag {
            field: field.to_string(),
            raw_value: raw.to_string(),
        });
    }
    let bytes = raw.as_bytes();
    let start_idx = if bytes[0] == b'+' || bytes[0] == b'-' {
        1
    } else {
        0
    };
    if start_idx == bytes.len() || !bytes[start_idx..].iter().all(|b| b.is_ascii_digit()) {
        return Err(OggOpusPacketSpecError::InvalidR128GainTag {
            field: field.to_string(),
            raw_value: raw.to_string(),
        });
    }
    raw.parse::<i16>()
        .map_err(|_| OggOpusPacketSpecError::InvalidR128GainTag {
            field: field.to_string(),
            raw_value: raw.to_string(),
        })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusTags {
    pub vendor: String,
    pub comments: Vec<(String, String)>,
}

impl OpusTags {
    pub fn new(vendor: impl Into<String>) -> Self {
        Self {
            vendor: vendor.into(),
            comments: Vec::new(),
        }
    }

    pub fn add_comment(
        &mut self,
        field: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<(), OggOpusPacketSpecError> {
        let field = field.into();
        if !is_valid_comment_field_name(&field) {
            return Err(OggOpusPacketSpecError::InvalidCommentFieldName { field });
        }
        self.comments.push((field, value.into()));
        Ok(())
    }

    pub fn set_r128_track_gain_q7_8(&mut self, gain_q7_8: i16) {
        self.comments
            .retain(|(k, _)| !k.eq_ignore_ascii_case(R128_TRACK_GAIN_KEY));
        self.comments
            .push((R128_TRACK_GAIN_KEY.to_string(), gain_q7_8.to_string()));
    }

    pub fn set_r128_album_gain_q7_8(&mut self, gain_q7_8: i16) {
        self.comments
            .retain(|(k, _)| !k.eq_ignore_ascii_case(R128_ALBUM_GAIN_KEY));
        self.comments
            .push((R128_ALBUM_GAIN_KEY.to_string(), gain_q7_8.to_string()));
    }

    pub fn grouped_comments(&self) -> BTreeMap<String, Vec<String>> {
        let mut grouped: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (key, value) in &self.comments {
            grouped
                .entry(key.to_ascii_uppercase())
                .or_default()
                .push(value.clone());
        }
        grouped
    }

    pub fn unique_field_names(&self) -> BTreeSet<String> {
        self.comments
            .iter()
            .map(|(k, _)| k.to_ascii_uppercase())
            .collect()
    }

    pub fn get_first_case_insensitive(&self, field: &str) -> Option<&str> {
        self.comments
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(field))
            .map(|(_, v)| v.as_str())
    }

    pub fn parse_r128_loudness(&self) -> Result<OpusR128LoudnessTags, OggOpusPacketSpecError> {
        let mut track_gain_q7_8 = None;
        let mut album_gain_q7_8 = None;
        for (key, value) in &self.comments {
            if key.eq_ignore_ascii_case(R128_TRACK_GAIN_KEY) {
                track_gain_q7_8 = Some(parse_r128_i16_strict(R128_TRACK_GAIN_KEY, value)?);
            } else if key.eq_ignore_ascii_case(R128_ALBUM_GAIN_KEY) {
                album_gain_q7_8 = Some(parse_r128_i16_strict(R128_ALBUM_GAIN_KEY, value)?);
            }
        }
        Ok(OpusR128LoudnessTags {
            track_gain_q7_8,
            album_gain_q7_8,
        })
    }

    pub fn validate(&self) -> Result<(), OggOpusPacketSpecError> {
        if u32::try_from(self.vendor.len()).is_err() {
            return Err(OggOpusPacketSpecError::LengthFieldOverflow {
                field: "编码器厂商字符串",
                length: self.vendor.len(),
            });
        }
        if u32::try_from(self.comments.len()).is_err() {
            return Err(OggOpusPacketSpecError::LengthFieldOverflow {
                field: "用户标签数量",
                length: self.comments.len(),
            });
        }
        for (key, value) in &self.comments {
            if !is_valid_comment_field_name(key) {
                return Err(OggOpusPacketSpecError::InvalidCommentFieldName { field: key.clone() });
            }
            let entry_len = key.len().saturating_add(1).saturating_add(value.len());
            if u32::try_from(entry_len).is_err() {
                return Err(OggOpusPacketSpecError::LengthFieldOverflow {
                    field: "用户标签条目",
                    length: entry_len,
                });
            }
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, OggOpusPacketSpecError> {
        self.validate()?;
        let mut out = Vec::with_capacity(OPUS_TAGS_MIN_LEN + self.vendor.len());
        out.extend_from_slice(&OPUS_TAGS_MAGIC);
        out.extend_from_slice(&(self.vendor.len() as u32).to_le_bytes());
        out.extend_from_slice(self.vendor.as_bytes());
        out.extend_from_slice(&(self.comments.len() as u32).to_le_bytes());
        for (key, value) in &self.comments {
            let entry_len = (key.len() + 1 + value.len()) as u32;
            out.extend_from_slice(&entry_len.to_le_bytes());
            out.extend_from_slice(key.as_bytes());
            out.push(b'=');
            out.extend_from_slice(value.as_bytes());
        }
        Ok(out)
    }

    pub fn decode(packet: &[u8]) -> Result<Self, OggOpusPacketSpecError> {
        if packet.len() < OPUS_TAGS_MIN_LEN {
            return Err(OggOpusPacketSpecError::OpusTagsTooShort {
                actual: packet.len(),
                minimum: OPUS_TAGS_MIN_LEN,
            });
        }
        let magic = [
            packet[0], packet[1], packet[2], packet[3], packet[4], packet[5], packet[6], packet[7],
        ];
        if magic != OPUS_TAGS_MAGIC {
            return Err(OggOpusPacketSpecError::InvalidOpusTagsMagic { actual: magic });
        }
        let vendor_len =
            u32::from_le_bytes([packet[8], packet[9], packet[10], packet[11]]) as usize;
        let vendor_start = 12usize;
        let remaining_after_vendor_len = packet.len() - vendor_start;
        if vendor_len > remaining_after_vendor_len {
            return Err(OggOpusPacketSpecError::TruncatedVendorString {
                expected: vendor_len,
                remaining: remaining_after_vendor_len,
            });
        }
        let vendor_end = vendor_start + vendor_len;
        let vendor = std::str::from_utf8(&packet[vendor_start..vendor_end])
            .map_err(|_| OggOpusPacketSpecError::InvalidVendorStringUtf8)?
            .to_string();

        let remaining_for_count = packet.len() - vendor_end;
        if remaining_for_count < 4 {
            return Err(OggOpusPacketSpecError::TruncatedCommentCount {
                remaining: remaining_for_count,
            });
        }
        let count = u32::from_le_bytes([
            packet[vendor_end],
            packet[vendor_end + 1],
            packet[vendor_end + 2],
            packet[vendor_end + 3],
        ]) as usize;

        let mut cursor = vendor_end + 4;
        let mut comments = Vec::with_capacity(count.min(64));

        for index in 0..count {
            if packet.len() - cursor < 4 {
                return Err(OggOpusPacketSpecError::TruncatedCommentEntry {
                    index,
                    expected: 4,
                    remaining: packet.len() - cursor,
                });
            }
            let entry_len = u32::from_le_bytes([
                packet[cursor],
                packet[cursor + 1],
                packet[cursor + 2],
                packet[cursor + 3],
            ]) as usize;
            cursor += 4;
            if entry_len > packet.len() - cursor {
                return Err(OggOpusPacketSpecError::TruncatedCommentEntry {
                    index,
                    expected: entry_len,
                    remaining: packet.len() - cursor,
                });
            }
            let entry_str = std::str::from_utf8(&packet[cursor..cursor + entry_len])
                .map_err(|_| OggOpusPacketSpecError::InvalidCommentUtf8 { index })?;
            cursor += entry_len;

            let Some((key, value)) = entry_str.split_once('=') else {
                return Err(OggOpusPacketSpecError::InvalidCommentFormat { index });
            };
            if key.is_empty() {
                return Err(OggOpusPacketSpecError::InvalidCommentFormat { index });
            }
            if !is_valid_comment_field_name(key) {
                return Err(OggOpusPacketSpecError::InvalidCommentFieldName {
                    field: key.to_string(),
                });
            }
            comments.push((key.to_string(), value.to_string()));
        }

        Ok(Self { vendor, comments })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggOpusHeaderBundle {
    pub head: OpusHead,
    pub tags: OpusTags,
    pub r128: OpusR128LoudnessTags,
}

pub struct OggOpusHeaderStreamSpec;

impl OggOpusHeaderStreamSpec {
    pub fn encode_header_pages(
        serial: u32,
        head: &OpusHead,
        tags: &OpusTags,
    ) -> Result<Vec<OggPage>, OggOpusPacketSpecError> {
        let head_packet = head.encode()?;
        let tags_packet = tags.encode()?;

        let head_page = OggPage::from_single_packet(
            serial,
            0,
            0,
            OggHeaderTypeFlags {
                continued_packet: false,
                beginning_of_stream: true,
                end_of_stream: false,
            },
            &head_packet,
        )?;
        let mut pages = vec![head_page];
        let mut tag_pages = pack_packet_into_pages(serial, 1, 0, false, false, &tags_packet)?;
        pages.append(&mut tag_pages);
        Ok(pages)
    }

    pub fn decode_and_verify_header_pages(
        pages: &[OggPage],
    ) -> Result<OggOpusHeaderBundle, OggOpusPacketSpecError> {
        if pages.len() < 2 {
            return Err(OggOpusPacketSpecError::OpusHeaderPageConstraintViolation {
                detail: String::from("Ogg/Opus 逻辑流至少需要包含 OpusHead 与 OpusTags 两页"),
            });
        }
        let first = &pages[0];
        if !first.header.flags.beginning_of_stream {
            return Err(OggOpusPacketSpecError::OpusHeaderPageConstraintViolation {
                detail: String::from("首页必须设置流起始标志（BOS）"),
            });
        }
        if first.header.flags.continued_packet || first.header.flags.end_of_stream {
            return Err(OggOpusPacketSpecError::OpusHeaderPageConstraintViolation {
                detail: String::from("OpusHead 首页不允许设置续包或流结束标志"),
            });
        }
        if first.header.page_sequence_number != 0 {
            return Err(OggOpusPacketSpecError::OpusHeaderPageConstraintViolation {
                detail: format!(
                    "OpusHead 首页序号必须为 0，实际为 {}",
                    first.header.page_sequence_number
                ),
            });
        }
        if first.header.granule_position != 0 {
            return Err(OggOpusPacketSpecError::OpusHeaderPageConstraintViolation {
                detail: format!(
                    "OpusHead 首页颗粒位置必须为 0，实际为 {}",
                    first.header.granule_position
                ),
            });
        }
        let first_spans = first.header.packet_segment_spans();
        if first_spans.len() != 1 || !first_spans[0].2 {
            return Err(OggOpusPacketSpecError::OpusHeaderPageConstraintViolation {
                detail: String::from("OpusHead 必须完整独占首个 Ogg 页"),
            });
        }

        for page in &pages[1..] {
            if page.header.flags.beginning_of_stream {
                return Err(OggOpusPacketSpecError::OpusHeaderPageConstraintViolation {
                    detail: String::from("后续标签页不允许重复设置流起始标志（BOS）"),
                });
            }
        }
        if let Some(last_tag_page) = pages.last() {
            if last_tag_page.header.granule_position != 0 {
                return Err(OggOpusPacketSpecError::OpusHeaderPageConstraintViolation {
                    detail: format!(
                        "OpusTags 末页颗粒位置必须为 0，实际为 {}",
                        last_tag_page.header.granule_position
                    ),
                });
            }
        }

        let packets = extract_packets_from_pages(pages)?;
        if packets.len() != 2 {
            return Err(OggOpusPacketSpecError::OpusHeaderPageConstraintViolation {
                detail: format!(
                    "头部页集合应恰好重组出 2 个分组（OpusHead 与 OpusTags），实际得到 {} 个",
                    packets.len()
                ),
            });
        }
        let head = OpusHead::decode(&packets[0])?;
        let tags = OpusTags::decode(&packets[1])?;
        let r128 = tags.parse_r128_loudness()?;
        Ok(OggOpusHeaderBundle { head, tags, r128 })
    }

    pub fn format_summary_zh(bundle: &OggOpusHeaderBundle) -> String {
        let layout_desc = bundle
            .head
            .vorbis_channel_layout_zh()
            .unwrap_or(bundle.head.mapping_family.describe_zh());
        let track_r128 = match bundle.r128.track_gain_db() {
            Some(db) => format!("{:+.2} dB", db),
            None => String::from("未设置"),
        };
        let album_r128 = match bundle.r128.album_gain_db() {
            Some(db) => format!("{:+.2} dB", db),
            None => String::from("未设置"),
        };
        format!(
            "Opus v{} | {} 声道（{}） | 预跳过 {} 采样（{:.2} ms） | 原始采样率 {} Hz | 输出增益 {:+.2} dB | 厂商：{} | 标签数：{} | R128 单曲增益：{} | R128 专辑增益：{}",
            bundle.head.version,
            bundle.head.output_channels,
            layout_desc,
            bundle.head.pre_skip,
            bundle.head.pre_skip_duration_ms(),
            bundle.head.input_sample_rate_hz,
            bundle.head.output_gain_db(),
            bundle.tags.vendor,
            bundle.tags.comments.len(),
            track_r128,
            album_r128
        )
    }
}

#[cfg(test)]
mod tests;
