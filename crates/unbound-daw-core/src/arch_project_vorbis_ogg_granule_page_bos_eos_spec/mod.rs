use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const OGG_CAPTURE_PATTERN: [u8; 4] = [0x4F, 0x67, 0x67, 0x53];
const OGG_HEADER_FIXED_LEN: usize = 27;
const OGG_CRC_OFFSET: usize = 22;
const OGG_CRC_LEN: usize = 4;
const OGG_CRC_POLY: u32 = 0x04C1_1DB7;
const OGG_FLAG_CONTINUATION: u8 = 0x01;
const OGG_FLAG_BOS: u8 = 0x02;
const OGG_FLAG_EOS: u8 = 0x04;
const OGG_FLAG_RESERVED_MASK: u8 = 0xF8;
const VORBIS_ID_HEADER_MIN_LEN: usize = 30;
const VORBIS_MAGIC: [u8; 6] = *b"vorbis";
const VORBIS_MIN_BLOCK_EXP: u8 = 6;
const VORBIS_MAX_BLOCK_EXP: u8 = 13;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OggVorbisSpecError {
    BufferTooShort {
        expected: usize,
        actual: usize,
    },
    InvalidCapturePattern {
        found: [u8; 4],
    },
    UnsupportedVersion {
        version: u8,
    },
    ReservedHeaderFlagsSet {
        flags: u8,
    },
    InvalidSegmentCount {
        header_len: usize,
        available: usize,
    },
    PageSizeOverflow,
    PageBodyTruncated {
        expected: usize,
        actual: usize,
    },
    CrcMismatch {
        expected: u32,
        computed: u32,
    },
    InvalidGranulePosition {
        raw: i64,
    },
    MissingBosOnFirstPage {
        serial: u32,
    },
    DuplicateBosFlag {
        serial: u32,
        sequence: u32,
    },
    PageAfterEos {
        serial: u32,
        sequence: u32,
    },
    SequenceMismatch {
        serial: u32,
        expected: u32,
        actual: u32,
    },
    ContinuationMismatch {
        serial: u32,
        sequence: u32,
        expected: bool,
        actual: bool,
    },
    GranuleRegression {
        serial: u32,
        previous: u64,
        current: u64,
    },
    InvalidVorbisIdHeader {
        reason: &'static str,
    },
    BitstreamNotFound {
        serial: u32,
    },
    NoValidGranuleAnchor {
        serial: u32,
    },
    InvalidTruncationRange {
        start: u64,
        end: u64,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for OggVorbisSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort { expected, actual } => {
                write!(
                    f,
                    "缓冲区长度不足：至少需要 {expected} 字节，实际仅 {actual} 字节"
                )
            }
            Self::InvalidCapturePattern { found } => {
                write!(
                    f,
                    "无效的 Ogg 捕获标识：期望 OggS，实际为 [{:#04x}, {:#04x}, {:#04x}, {:#04x}]",
                    found[0], found[1], found[2], found[3]
                )
            }
            Self::UnsupportedVersion { version } => {
                write!(f, "不支持的 Ogg 流结构版本：{version}，仅支持版本 0")
            }
            Self::ReservedHeaderFlagsSet { flags } => {
                write!(f, "Ogg 页面头包含未定义的保留标志位：{flags:#04x}")
            }
            Self::InvalidSegmentCount {
                header_len,
                available,
            } => {
                write!(
                    f,
                    "Ogg 分段表长度越界：头总长需要 {header_len} 字节，实际可用 {available} 字节"
                )
            }
            Self::PageSizeOverflow => write!(f, "Ogg 页面尺寸计算发生整数溢出"),
            Self::PageBodyTruncated { expected, actual } => {
                write!(
                    f,
                    "Ogg 页面载荷截断：期望 {expected} 字节，实际仅 {actual} 字节"
                )
            }
            Self::CrcMismatch { expected, computed } => {
                write!(
                    f,
                    "Ogg 页面 CRC-32 校验失败：头字段为 {expected:#010x}，计算值为 {computed:#010x}"
                )
            }
            Self::InvalidGranulePosition { raw } => {
                write!(
                    f,
                    "非法的 Granule Position 数值：{raw}，仅允许 -1 或非负整数"
                )
            }
            Self::MissingBosOnFirstPage { serial } => {
                write!(f, "逻辑流 {serial} 的首页缺少 BOS 开始标志")
            }
            Self::DuplicateBosFlag { serial, sequence } => {
                write!(
                    f,
                    "逻辑流 {serial} 在序号 {sequence} 的非首页重复设置 BOS 标志"
                )
            }
            Self::PageAfterEos { serial, sequence } => {
                write!(
                    f,
                    "逻辑流 {serial} 在 EOS 结束之后又出现序号 {sequence} 的页面"
                )
            }
            Self::SequenceMismatch {
                serial,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "逻辑流 {serial} 的页面序号不连续：期望 {expected}，实际 {actual}"
                )
            }
            Self::ContinuationMismatch {
                serial,
                sequence,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "逻辑流 {serial} 在序号 {sequence} 的续包标志不一致：期望 {expected}，实际 {actual}"
                )
            }
            Self::GranuleRegression {
                serial,
                previous,
                current,
            } => {
                write!(
                    f,
                    "逻辑流 {serial} 的 Granule Position 出现回退：前一值 {previous}，当前值 {current}"
                )
            }
            Self::InvalidVorbisIdHeader { reason } => {
                write!(f, "无效的 Vorbis 标识头：{reason}")
            }
            Self::BitstreamNotFound { serial } => {
                write!(f, "未找到序列号为 {serial} 的逻辑流记录")
            }
            Self::NoValidGranuleAnchor { serial } => {
                write!(f, "逻辑流 {serial} 缺少可用于二分寻址的有效 Granule 锚点")
            }
            Self::InvalidTruncationRange { start, end } => {
                write!(f, "无效的样本截断区间：起始 {start} 大于结束 {end}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "计算发生整数溢出：{context}")
            }
        }
    }
}

impl Error for OggVorbisSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GranulePosition {
    Unknown,
    Sample(u64),
}

impl GranulePosition {
    pub fn from_raw_bytes(bytes: [u8; 8]) -> Result<Self, OggVorbisSpecError> {
        let raw = i64::from_le_bytes(bytes);
        if raw == -1 {
            Ok(Self::Unknown)
        } else if raw >= 0 {
            Ok(Self::Sample(raw as u64))
        } else {
            Err(OggVorbisSpecError::InvalidGranulePosition { raw })
        }
    }

    pub fn to_raw_bytes(self) -> [u8; 8] {
        match self {
            Self::Unknown => (-1i64).to_le_bytes(),
            Self::Sample(value) => value.to_le_bytes(),
        }
    }

    pub fn sample_value(self) -> Option<u64> {
        match self {
            Self::Unknown => None,
            Self::Sample(value) => Some(value),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OggPageHeaderFlags {
    pub continuation: bool,
    pub bos: bool,
    pub eos: bool,
}

impl OggPageHeaderFlags {
    pub fn from_byte(raw: u8) -> Result<Self, OggVorbisSpecError> {
        if raw & OGG_FLAG_RESERVED_MASK != 0 {
            return Err(OggVorbisSpecError::ReservedHeaderFlagsSet { flags: raw });
        }
        Ok(Self {
            continuation: raw & OGG_FLAG_CONTINUATION != 0,
            bos: raw & OGG_FLAG_BOS != 0,
            eos: raw & OGG_FLAG_EOS != 0,
        })
    }

    pub fn to_byte(self) -> u8 {
        let mut out = 0u8;
        if self.continuation {
            out |= OGG_FLAG_CONTINUATION;
        }
        if self.bos {
            out |= OGG_FLAG_BOS;
        }
        if self.eos {
            out |= OGG_FLAG_EOS;
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggPageHeader {
    pub version: u8,
    pub flags: OggPageHeaderFlags,
    pub granule_position: GranulePosition,
    pub bitstream_serial_number: u32,
    pub page_sequence_number: u32,
    pub crc_checksum: u32,
    pub page_segments: u8,
    pub segment_table: Vec<u8>,
    pub header_len: usize,
    pub body_len: usize,
    pub total_page_len: usize,
    pub completed_packets: usize,
    pub packet_lengths: Vec<usize>,
    pub continues_into_next_page: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggPageRecord {
    pub byte_offset: u64,
    pub header: OggPageHeader,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VorbisIdentificationHeader {
    pub version: u32,
    pub channels: u8,
    pub sample_rate: u32,
    pub bitrate_maximum: i32,
    pub bitrate_nominal: i32,
    pub bitrate_minimum: i32,
    pub blocksize_0: u32,
    pub blocksize_1: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggBitstreamState {
    pub serial: u32,
    pub next_expected_sequence: u32,
    pub saw_bos: bool,
    pub saw_eos: bool,
    pub expects_continuation: bool,
    pub last_valid_granule: Option<u64>,
    pub page_count: usize,
    pub total_completed_packets: usize,
    pub total_body_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggStreamAuditReport {
    pub bitstreams: BTreeMap<u32, OggBitstreamState>,
    pub bos_serials: BTreeSet<u32>,
    pub eos_serials: BTreeSet<u32>,
    pub pages: Vec<OggPageRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GranulePageAnchor {
    pub page_index: usize,
    pub byte_offset: u64,
    pub page_sequence_number: u32,
    pub granule: u64,
    pub is_eos: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GranuleSeekResult {
    pub target_granule: u64,
    pub anchor_index: usize,
    pub page_index: usize,
    pub pre_roll_page_index: Option<usize>,
    pub byte_offset: u64,
    pub page_sequence_number: u32,
    pub page_granule: u64,
    pub search_steps: usize,
    pub clamped_to_bos: bool,
    pub clamped_to_eos: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleTruncationRequest {
    pub page_start_granule: u64,
    pub page_end_granule: u64,
    pub decoded_frames: u64,
    pub sample_rate: u32,
    pub is_first_audio_page: bool,
    pub is_eos: bool,
    pub seek_target_granule: Option<u64>,
    pub pre_skip_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleTruncationPlan {
    pub logical_start_granule: u64,
    pub logical_end_granule: u64,
    pub raw_decoded_frames: u64,
    pub leading_trim_frames: u64,
    pub trailing_trim_frames: u64,
    pub retained_frames: u64,
    pub retained_duration_us: u64,
    pub is_start_trimmed: bool,
    pub is_eos_truncated: bool,
}

pub fn compute_ogg_crc32(page_bytes: &[u8]) -> Result<u32, OggVorbisSpecError> {
    if page_bytes.len() < OGG_HEADER_FIXED_LEN {
        return Err(OggVorbisSpecError::BufferTooShort {
            expected: OGG_HEADER_FIXED_LEN,
            actual: page_bytes.len(),
        });
    }
    let mut crc = 0u32;
    let crc_end = OGG_CRC_OFFSET + OGG_CRC_LEN;
    for (index, &byte) in page_bytes.iter().enumerate() {
        let effective = if index >= OGG_CRC_OFFSET && index < crc_end {
            0u8
        } else {
            byte
        };
        crc ^= (effective as u32) << 24;
        for _ in 0..8 {
            if crc & 0x8000_0000 != 0 {
                crc = (crc << 1) ^ OGG_CRC_POLY;
            } else {
                crc <<= 1;
            }
        }
    }
    Ok(crc)
}

pub fn parse_ogg_page_header(buffer: &[u8]) -> Result<OggPageHeader, OggVorbisSpecError> {
    if buffer.len() < OGG_HEADER_FIXED_LEN {
        return Err(OggVorbisSpecError::BufferTooShort {
            expected: OGG_HEADER_FIXED_LEN,
            actual: buffer.len(),
        });
    }
    let capture = [buffer[0], buffer[1], buffer[2], buffer[3]];
    if capture != OGG_CAPTURE_PATTERN {
        return Err(OggVorbisSpecError::InvalidCapturePattern { found: capture });
    }
    let version = buffer[4];
    if version != 0 {
        return Err(OggVorbisSpecError::UnsupportedVersion { version });
    }
    let flags = OggPageHeaderFlags::from_byte(buffer[5])?;
    let granule_bytes = [
        buffer[6], buffer[7], buffer[8], buffer[9], buffer[10], buffer[11], buffer[12], buffer[13],
    ];
    let granule_position = GranulePosition::from_raw_bytes(granule_bytes)?;
    let bitstream_serial_number =
        u32::from_le_bytes([buffer[14], buffer[15], buffer[16], buffer[17]]);
    let page_sequence_number = u32::from_le_bytes([buffer[18], buffer[19], buffer[20], buffer[21]]);
    let crc_checksum = u32::from_le_bytes([buffer[22], buffer[23], buffer[24], buffer[25]]);
    let page_segments = buffer[26];
    let header_len = OGG_HEADER_FIXED_LEN
        .checked_add(page_segments as usize)
        .ok_or(OggVorbisSpecError::PageSizeOverflow)?;
    if buffer.len() < header_len {
        return Err(OggVorbisSpecError::InvalidSegmentCount {
            header_len,
            available: buffer.len(),
        });
    }
    let segment_table = buffer[OGG_HEADER_FIXED_LEN..header_len].to_vec();
    let mut body_len = 0usize;
    let mut packet_lengths = Vec::new();
    let mut current_packet_len = 0usize;
    for &lacing in &segment_table {
        body_len = body_len
            .checked_add(lacing as usize)
            .ok_or(OggVorbisSpecError::PageSizeOverflow)?;
        current_packet_len = current_packet_len
            .checked_add(lacing as usize)
            .ok_or(OggVorbisSpecError::PageSizeOverflow)?;
        if lacing < 255 {
            packet_lengths.push(current_packet_len);
            current_packet_len = 0;
        }
    }
    let continues_into_next_page = matches!(segment_table.last(), Some(&255));
    let completed_packets = packet_lengths.len();
    let total_page_len = header_len
        .checked_add(body_len)
        .ok_or(OggVorbisSpecError::PageSizeOverflow)?;
    Ok(OggPageHeader {
        version,
        flags,
        granule_position,
        bitstream_serial_number,
        page_sequence_number,
        crc_checksum,
        page_segments,
        segment_table,
        header_len,
        body_len,
        total_page_len,
        completed_packets,
        packet_lengths,
        continues_into_next_page,
    })
}

pub fn parse_ogg_page_verified(buffer: &[u8]) -> Result<OggPageHeader, OggVorbisSpecError> {
    let header = parse_ogg_page_header(buffer)?;
    if buffer.len() < header.total_page_len {
        return Err(OggVorbisSpecError::PageBodyTruncated {
            expected: header.total_page_len,
            actual: buffer.len(),
        });
    }
    let computed = compute_ogg_crc32(&buffer[..header.total_page_len])?;
    if computed != header.crc_checksum {
        return Err(OggVorbisSpecError::CrcMismatch {
            expected: header.crc_checksum,
            computed,
        });
    }
    Ok(header)
}

pub fn parse_vorbis_id_header(
    packet: &[u8],
) -> Result<VorbisIdentificationHeader, OggVorbisSpecError> {
    if packet.len() < VORBIS_ID_HEADER_MIN_LEN {
        return Err(OggVorbisSpecError::BufferTooShort {
            expected: VORBIS_ID_HEADER_MIN_LEN,
            actual: packet.len(),
        });
    }
    if packet[0] != 0x01 || packet[1..7] != VORBIS_MAGIC {
        return Err(OggVorbisSpecError::InvalidVorbisIdHeader {
            reason: "包类型或 vorbis 魔数不匹配",
        });
    }
    let version = u32::from_le_bytes([packet[7], packet[8], packet[9], packet[10]]);
    if version != 0 {
        return Err(OggVorbisSpecError::InvalidVorbisIdHeader {
            reason: "Vorbis 版本号必须为 0",
        });
    }
    let channels = packet[11];
    if channels == 0 {
        return Err(OggVorbisSpecError::InvalidVorbisIdHeader {
            reason: "声道数必须大于 0",
        });
    }
    let sample_rate = u32::from_le_bytes([packet[12], packet[13], packet[14], packet[15]]);
    if sample_rate == 0 {
        return Err(OggVorbisSpecError::InvalidVorbisIdHeader {
            reason: "采样率必须大于 0",
        });
    }
    let bitrate_maximum = i32::from_le_bytes([packet[16], packet[17], packet[18], packet[19]]);
    let bitrate_nominal = i32::from_le_bytes([packet[20], packet[21], packet[22], packet[23]]);
    let bitrate_minimum = i32::from_le_bytes([packet[24], packet[25], packet[26], packet[27]]);
    let blocksize_byte = packet[28];
    let exp_0 = blocksize_byte & 0x0F;
    let exp_1 = (blocksize_byte >> 4) & 0x0F;
    if !(VORBIS_MIN_BLOCK_EXP..=VORBIS_MAX_BLOCK_EXP).contains(&exp_0)
        || !(VORBIS_MIN_BLOCK_EXP..=VORBIS_MAX_BLOCK_EXP).contains(&exp_1)
        || exp_0 > exp_1
    {
        return Err(OggVorbisSpecError::InvalidVorbisIdHeader {
            reason: "块大小指数超出 6..=13 范围或 blocksize_0 大于 blocksize_1",
        });
    }
    if packet[29] & 0x01 == 0 {
        return Err(OggVorbisSpecError::InvalidVorbisIdHeader {
            reason: "framing 标记位必须为 1",
        });
    }
    Ok(VorbisIdentificationHeader {
        version,
        channels,
        sample_rate,
        bitrate_maximum,
        bitrate_nominal,
        bitrate_minimum,
        blocksize_0: 1u32 << exp_0,
        blocksize_1: 1u32 << exp_1,
    })
}

pub fn audit_ogg_stream(
    data: &[u8],
    verify_crc: bool,
) -> Result<OggStreamAuditReport, OggVorbisSpecError> {
    let mut offset = 0usize;
    let mut bitstreams: BTreeMap<u32, OggBitstreamState> = BTreeMap::new();
    let mut bos_serials: BTreeSet<u32> = BTreeSet::new();
    let mut eos_serials: BTreeSet<u32> = BTreeSet::new();
    let mut pages = Vec::new();
    while offset < data.len() {
        let slice = &data[offset..];
        let header = if verify_crc {
            parse_ogg_page_verified(slice)?
        } else {
            let parsed = parse_ogg_page_header(slice)?;
            if slice.len() < parsed.total_page_len {
                return Err(OggVorbisSpecError::PageBodyTruncated {
                    expected: parsed.total_page_len,
                    actual: slice.len(),
                });
            }
            parsed
        };
        let serial = header.bitstream_serial_number;
        let seq = header.page_sequence_number;
        if let Some(state) = bitstreams.get_mut(&serial) {
            if state.saw_eos {
                return Err(OggVorbisSpecError::PageAfterEos {
                    serial,
                    sequence: seq,
                });
            }
            if header.flags.bos {
                return Err(OggVorbisSpecError::DuplicateBosFlag {
                    serial,
                    sequence: seq,
                });
            }
            if seq != state.next_expected_sequence {
                return Err(OggVorbisSpecError::SequenceMismatch {
                    serial,
                    expected: state.next_expected_sequence,
                    actual: seq,
                });
            }
            if header.flags.continuation != state.expects_continuation {
                return Err(OggVorbisSpecError::ContinuationMismatch {
                    serial,
                    sequence: seq,
                    expected: state.expects_continuation,
                    actual: header.flags.continuation,
                });
            }
            if let Some(current_granule) = header.granule_position.sample_value() {
                if let Some(prev_granule) = state.last_valid_granule
                    && current_granule < prev_granule
                {
                    return Err(OggVorbisSpecError::GranuleRegression {
                        serial,
                        previous: prev_granule,
                        current: current_granule,
                    });
                }
                state.last_valid_granule = Some(current_granule);
            }
            state.next_expected_sequence =
                seq.checked_add(1)
                    .ok_or(OggVorbisSpecError::ArithmeticOverflow {
                        context: "页面序号递增",
                    })?;
            state.expects_continuation = header.continues_into_next_page;
            state.saw_eos = header.flags.eos;
            state.page_count += 1;
            state.total_completed_packets += header.completed_packets;
            state.total_body_bytes = state
                .total_body_bytes
                .checked_add(header.body_len as u64)
                .ok_or(OggVorbisSpecError::ArithmeticOverflow {
                    context: "载荷总字节累计",
                })?;
        } else {
            if !header.flags.bos {
                return Err(OggVorbisSpecError::MissingBosOnFirstPage { serial });
            }
            if header.flags.continuation {
                return Err(OggVorbisSpecError::ContinuationMismatch {
                    serial,
                    sequence: seq,
                    expected: false,
                    actual: true,
                });
            }
            let next_expected_sequence =
                seq.checked_add(1)
                    .ok_or(OggVorbisSpecError::ArithmeticOverflow {
                        context: "首页序号递增",
                    })?;
            bos_serials.insert(serial);
            bitstreams.insert(
                serial,
                OggBitstreamState {
                    serial,
                    next_expected_sequence,
                    saw_bos: true,
                    saw_eos: header.flags.eos,
                    expects_continuation: header.continues_into_next_page,
                    last_valid_granule: header.granule_position.sample_value(),
                    page_count: 1,
                    total_completed_packets: header.completed_packets,
                    total_body_bytes: header.body_len as u64,
                },
            );
        }
        if header.flags.eos {
            eos_serials.insert(serial);
        }
        let next_offset = offset
            .checked_add(header.total_page_len)
            .ok_or(OggVorbisSpecError::PageSizeOverflow)?;
        pages.push(OggPageRecord {
            byte_offset: offset as u64,
            header,
        });
        offset = next_offset;
    }
    Ok(OggStreamAuditReport {
        bitstreams,
        bos_serials,
        eos_serials,
        pages,
    })
}

pub fn build_granule_anchors(
    pages: &[OggPageRecord],
    serial: u32,
) -> Result<Vec<GranulePageAnchor>, OggVorbisSpecError> {
    let mut found_stream = false;
    let mut anchors = Vec::new();
    let mut prev_granule: Option<u64> = None;
    for (page_index, record) in pages.iter().enumerate() {
        if record.header.bitstream_serial_number != serial {
            continue;
        }
        found_stream = true;
        if let Some(granule) = record.header.granule_position.sample_value() {
            if let Some(prev) = prev_granule
                && granule < prev
            {
                return Err(OggVorbisSpecError::GranuleRegression {
                    serial,
                    previous: prev,
                    current: granule,
                });
            }
            prev_granule = Some(granule);
            anchors.push(GranulePageAnchor {
                page_index,
                byte_offset: record.byte_offset,
                page_sequence_number: record.header.page_sequence_number,
                granule,
                is_eos: record.header.flags.eos,
            });
        }
    }
    if !found_stream {
        return Err(OggVorbisSpecError::BitstreamNotFound { serial });
    }
    if anchors.is_empty() {
        return Err(OggVorbisSpecError::NoValidGranuleAnchor { serial });
    }
    Ok(anchors)
}

pub fn binary_search_granule_page(
    anchors: &[GranulePageAnchor],
    serial: u32,
    target_granule: u64,
) -> Result<GranuleSeekResult, OggVorbisSpecError> {
    if anchors.is_empty() {
        return Err(OggVorbisSpecError::NoValidGranuleAnchor { serial });
    }
    let first = anchors[0];
    if target_granule <= first.granule {
        return Ok(GranuleSeekResult {
            target_granule,
            anchor_index: 0,
            page_index: first.page_index,
            pre_roll_page_index: None,
            byte_offset: first.byte_offset,
            page_sequence_number: first.page_sequence_number,
            page_granule: first.granule,
            search_steps: 1,
            clamped_to_bos: true,
            clamped_to_eos: false,
        });
    }
    let last_index = anchors.len() - 1;
    let last = anchors[last_index];
    if target_granule >= last.granule {
        let pre_roll_page_index = if last_index > 0 {
            Some(anchors[last_index - 1].page_index)
        } else {
            None
        };
        return Ok(GranuleSeekResult {
            target_granule,
            anchor_index: last_index,
            page_index: last.page_index,
            pre_roll_page_index,
            byte_offset: last.byte_offset,
            page_sequence_number: last.page_sequence_number,
            page_granule: last.granule,
            search_steps: 1,
            clamped_to_bos: false,
            clamped_to_eos: target_granule > last.granule,
        });
    }
    let mut low = 0usize;
    let mut high = anchors.len();
    let mut steps = 0usize;
    while low < high {
        steps += 1;
        let mid = low + (high - low) / 2;
        if anchors[mid].granule < target_granule {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    let chosen = anchors[low];
    let pre_roll_page_index = if low > 0 {
        Some(anchors[low - 1].page_index)
    } else {
        None
    };
    Ok(GranuleSeekResult {
        target_granule,
        anchor_index: low,
        page_index: chosen.page_index,
        pre_roll_page_index,
        byte_offset: chosen.byte_offset,
        page_sequence_number: chosen.page_sequence_number,
        page_granule: chosen.granule,
        search_steps: steps,
        clamped_to_bos: false,
        clamped_to_eos: false,
    })
}

pub fn compute_sample_truncation_plan(
    req: SampleTruncationRequest,
) -> Result<SampleTruncationPlan, OggVorbisSpecError> {
    if req.page_end_granule < req.page_start_granule {
        return Err(OggVorbisSpecError::InvalidTruncationRange {
            start: req.page_start_granule,
            end: req.page_end_granule,
        });
    }
    let nominal_span = req.page_end_granule - req.page_start_granule;
    let trailing_trim_frames = if req.is_eos && req.decoded_frames > nominal_span {
        req.decoded_frames - nominal_span
    } else {
        0
    };
    let after_trailing = req.decoded_frames.saturating_sub(trailing_trim_frames);
    let mut leading_trim_frames = if req.is_first_audio_page {
        req.pre_skip_frames.min(after_trailing)
    } else {
        0
    };
    if let Some(target) = req.seek_target_granule
        && target > req.page_start_granule
    {
        let seek_skip = target.saturating_sub(req.page_start_granule);
        leading_trim_frames = leading_trim_frames.max(seek_skip).min(after_trailing);
    }
    let retained_frames = after_trailing.saturating_sub(leading_trim_frames);
    let logical_start_granule = req
        .page_start_granule
        .checked_add(leading_trim_frames)
        .ok_or(OggVorbisSpecError::ArithmeticOverflow {
            context: "逻辑起始采样点计算",
        })?;
    let logical_end_granule = logical_start_granule.checked_add(retained_frames).ok_or(
        OggVorbisSpecError::ArithmeticOverflow {
            context: "逻辑结束采样点计算",
        },
    )?;
    let retained_duration_us = if req.sample_rate > 0 {
        let scaled = (retained_frames as u128).checked_mul(1_000_000u128).ok_or(
            OggVorbisSpecError::ArithmeticOverflow {
                context: "持续时间微秒转换",
            },
        )?;
        (scaled / (req.sample_rate as u128)) as u64
    } else {
        0
    };
    Ok(SampleTruncationPlan {
        logical_start_granule,
        logical_end_granule,
        raw_decoded_frames: req.decoded_frames,
        leading_trim_frames,
        trailing_trim_frames,
        retained_frames,
        retained_duration_us,
        is_start_trimmed: leading_trim_frames > 0,
        is_eos_truncated: trailing_trim_frames > 0,
    })
}

pub fn build_ogg_page_bytes(
    flags: OggPageHeaderFlags,
    granule_position: GranulePosition,
    serial: u32,
    sequence: u32,
    segments: &[u8],
    body: &[u8],
) -> Result<Vec<u8>, OggVorbisSpecError> {
    if segments.len() > u8::MAX as usize {
        return Err(OggVorbisSpecError::PageSizeOverflow);
    }
    let mut expected_body = 0usize;
    for &lacing in segments {
        expected_body = expected_body
            .checked_add(lacing as usize)
            .ok_or(OggVorbisSpecError::PageSizeOverflow)?;
    }
    if body.len() != expected_body {
        return Err(OggVorbisSpecError::PageBodyTruncated {
            expected: expected_body,
            actual: body.len(),
        });
    }
    let mut out = Vec::with_capacity(OGG_HEADER_FIXED_LEN + segments.len() + body.len());
    out.extend_from_slice(&OGG_CAPTURE_PATTERN);
    out.push(0);
    out.push(flags.to_byte());
    out.extend_from_slice(&granule_position.to_raw_bytes());
    out.extend_from_slice(&serial.to_le_bytes());
    out.extend_from_slice(&sequence.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.push(segments.len() as u8);
    out.extend_from_slice(segments);
    out.extend_from_slice(body);
    let crc = compute_ogg_crc32(&out)?;
    out[OGG_CRC_OFFSET..OGG_CRC_OFFSET + OGG_CRC_LEN].copy_from_slice(&crc.to_le_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests;
