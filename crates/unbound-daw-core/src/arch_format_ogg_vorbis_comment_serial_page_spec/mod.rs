use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const OGG_CAPTURE: [u8; 4] = [0x4F, 0x67, 0x67, 0x53];
const VORBIS_SIGNATURE: [u8; 6] = [0x76, 0x6F, 0x72, 0x62, 0x69, 0x73];
const OGG_HEADER_MIN_LEN: usize = 27;
const VORBIS_ID_LEN: usize = 30;
const OGG_FLAG_CONTINUATION: u8 = 0x01;
const OGG_FLAG_BOS: u8 = 0x02;
const OGG_FLAG_EOS: u8 = 0x04;
const OGG_FLAG_RESERVED_MASK: u8 = 0xF8;
const VORBIS_PACKET_ID: u8 = 0x01;
const VORBIS_PACKET_COMMENT: u8 = 0x03;
const OGG_CRC_POLY: u32 = 0x04C1_1DB7;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OggVorbisSpecError {
    OggHeaderTooShort {
        actual: usize,
        expected: usize,
    },
    InvalidOggCapture {
        found: [u8; 4],
    },
    UnsupportedOggVersion {
        version: u8,
    },
    InvalidOggHeaderFlags {
        flags: u8,
    },
    OggPageLengthMismatch {
        actual: usize,
        expected: usize,
    },
    OggCrcMismatch {
        expected: u32,
        actual: u32,
    },
    InvalidSerialNumber {
        serial: u32,
        reason: String,
    },
    DuplicateBosSerial {
        serial: u32,
    },
    MissingBosForSerial {
        serial: u32,
    },
    UnexpectedBosOnActiveStream {
        serial: u32,
    },
    PacketAfterEos {
        serial: u32,
    },
    NonZeroInitialSequence {
        serial: u32,
        sequence: u32,
    },
    DuplicatePageSequence {
        serial: u32,
        sequence: u32,
    },
    SequenceGap {
        serial: u32,
        expected: u32,
        actual: u32,
    },
    SequenceOverflow {
        serial: u32,
    },
    VorbisPacketTooShort {
        kind: String,
        actual: usize,
        minimum: usize,
    },
    InvalidVorbisPacketType {
        expected: u8,
        actual: u8,
    },
    InvalidVorbisSignature {
        found: Vec<u8>,
    },
    UnsupportedVorbisVersion {
        version: u32,
    },
    InvalidAudioChannels {
        channels: u8,
        max_channels: u8,
    },
    InvalidSampleRate {
        sample_rate: u32,
        min_rate: u32,
        max_rate: u32,
    },
    InvalidBitrateBounds {
        minimum: i32,
        nominal: i32,
        maximum: i32,
    },
    InvalidBlocksize {
        blocksize_0: u16,
        blocksize_1: u16,
    },
    InvalidFramingFlag {
        stage: String,
        flag: u8,
    },
    VendorLengthOverflow {
        vendor_len: u32,
        remaining: usize,
    },
    VendorTooLong {
        actual: usize,
        limit: usize,
    },
    InvalidUtf8 {
        field: String,
    },
    CommentCountExceeded {
        actual: u32,
        limit: usize,
    },
    CommentLengthOverflow {
        index: usize,
        comment_len: u32,
        remaining: usize,
    },
    CommentTooLong {
        index: usize,
        actual: usize,
        limit: usize,
    },
    TotalCommentBytesExceeded {
        actual: usize,
        limit: usize,
    },
    MissingCommentSeparator {
        index: usize,
    },
    InvalidCommentFieldName {
        index: usize,
        name: String,
    },
    InvalidCommentControlChar {
        index: usize,
        byte: u8,
    },
    TrailingBytesAfterFraming {
        stage: String,
        extra: usize,
    },
    SerialMismatch {
        id_serial: u32,
        comment_serial: u32,
    },
    CommentPageCannotBeBos {
        serial: u32,
    },
    NonContiguousHeaderSequence {
        id_sequence: u32,
        comment_sequence: u32,
    },
}

impl fmt::Display for OggVorbisSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OggHeaderTooShort { actual, expected } => {
                write!(
                    f,
                    "Ogg 页头长度不足：实际 {actual} 字节，至少需要 {expected} 字节"
                )
            }
            Self::InvalidOggCapture { found } => {
                write!(
                    f,
                    "无效的 Ogg 捕获标识：[{:02X}, {:02X}, {:02X}, {:02X}]",
                    found[0], found[1], found[2], found[3]
                )
            }
            Self::UnsupportedOggVersion { version } => {
                write!(f, "不支持的 Ogg 结构版本：{version}，仅允许版本 0")
            }
            Self::InvalidOggHeaderFlags { flags } => {
                write!(f, "Ogg 页头标志包含保留位：0x{flags:02X}")
            }
            Self::OggPageLengthMismatch { actual, expected } => {
                write!(
                    f,
                    "Ogg 页总长度不匹配：实际 {actual} 字节，期望 {expected} 字节"
                )
            }
            Self::OggCrcMismatch { expected, actual } => {
                write!(
                    f,
                    "Ogg 页 CRC32 校验失败：期望 0x{expected:08X}，实际 0x{actual:08X}"
                )
            }
            Self::InvalidSerialNumber { serial, reason } => {
                write!(f, "非法页序列号 0x{serial:08X}：{reason}")
            }
            Self::DuplicateBosSerial { serial } => {
                write!(f, "逻辑流序列号 0x{serial:08X} 重复出现 BOS 起始页")
            }
            Self::MissingBosForSerial { serial } => {
                write!(f, "逻辑流序列号 0x{serial:08X} 在首个页缺少 BOS 标志")
            }
            Self::UnexpectedBosOnActiveStream { serial } => {
                write!(f, "活跃逻辑流 0x{serial:08X} 不应再次出现 BOS 标志")
            }
            Self::PacketAfterEos { serial } => {
                write!(f, "逻辑流 0x{serial:08X} 已标记 EOS，禁止继续追加页面")
            }
            Self::NonZeroInitialSequence { serial, sequence } => {
                write!(
                    f,
                    "逻辑流 0x{serial:08X} 的 BOS 页序号必须为 0，实际为 {sequence}"
                )
            }
            Self::DuplicatePageSequence { serial, sequence } => {
                write!(f, "逻辑流 0x{serial:08X} 出现重复页序号 {sequence}")
            }
            Self::SequenceGap {
                serial,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "逻辑流 0x{serial:08X} 页序号断层：期望 {expected}，实际 {actual}"
                )
            }
            Self::SequenceOverflow { serial } => {
                write!(
                    f,
                    "逻辑流 0x{serial:08X} 页序号已达到 u32 上限，无法继续递增"
                )
            }
            Self::VorbisPacketTooShort {
                kind,
                actual,
                minimum,
            } => {
                write!(
                    f,
                    "Vorbis {kind}包长度不足：实际 {actual} 字节，至少需要 {minimum} 字节"
                )
            }
            Self::InvalidVorbisPacketType { expected, actual } => {
                write!(
                    f,
                    "Vorbis 包类型错误：期望 0x{expected:02X}，实际 0x{actual:02X}"
                )
            }
            Self::InvalidVorbisSignature { found } => {
                write!(f, "Vorbis 包签名无效，共 {} 字节", found.len())
            }
            Self::UnsupportedVorbisVersion { version } => {
                write!(f, "不支持的 Vorbis 版本号：{version}，仅允许版本 0")
            }
            Self::InvalidAudioChannels {
                channels,
                max_channels,
            } => {
                write!(f, "无效声道数：{channels}，允许范围为 1..={max_channels}")
            }
            Self::InvalidSampleRate {
                sample_rate,
                min_rate,
                max_rate,
            } => {
                write!(
                    f,
                    "无效采样率：{sample_rate} Hz，允许范围为 {min_rate}..={max_rate}"
                )
            }
            Self::InvalidBitrateBounds {
                minimum,
                nominal,
                maximum,
            } => {
                write!(
                    f,
                    "无效码率边界：最小 {minimum}、标称 {nominal}、最大 {maximum}"
                )
            }
            Self::InvalidBlocksize {
                blocksize_0,
                blocksize_1,
            } => {
                write!(
                    f,
                    "无效块大小组合：blocksize_0={blocksize_0}，blocksize_1={blocksize_1}"
                )
            }
            Self::InvalidFramingFlag { stage, flag } => {
                write!(f, "{stage} framing 标志无效：0x{flag:02X}")
            }
            Self::VendorLengthOverflow {
                vendor_len,
                remaining,
            } => {
                write!(
                    f,
                    "厂商字符串长度越界：声明 {vendor_len} 字节，剩余 {remaining} 字节"
                )
            }
            Self::VendorTooLong { actual, limit } => {
                write!(f, "厂商字符串超长：实际 {actual} 字节，上限 {limit} 字节")
            }
            Self::InvalidUtf8 { field } => {
                write!(f, "字段 {field} 不是合法的 UTF-8 编码")
            }
            Self::CommentCountExceeded { actual, limit } => {
                write!(f, "注释条目数量超出上限：实际 {actual} 条，上限 {limit} 条")
            }
            Self::CommentLengthOverflow {
                index,
                comment_len,
                remaining,
            } => {
                write!(
                    f,
                    "第 {index} 条注释长度越界：声明 {comment_len} 字节，剩余 {remaining} 字节"
                )
            }
            Self::CommentTooLong {
                index,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "第 {index} 条注释超长：实际 {actual} 字节，上限 {limit} 字节"
                )
            }
            Self::TotalCommentBytesExceeded { actual, limit } => {
                write!(
                    f,
                    "注释总字节数超出上限：实际 {actual} 字节，上限 {limit} 字节"
                )
            }
            Self::MissingCommentSeparator { index } => {
                write!(f, "第 {index} 条注释缺少 '=' 分隔符")
            }
            Self::InvalidCommentFieldName { index, name } => {
                write!(f, "第 {index} 条注释字段名非法：{name}")
            }
            Self::InvalidCommentControlChar { index, byte } => {
                write!(f, "第 {index} 条注释值包含非法控制字符：0x{byte:02X}")
            }
            Self::TrailingBytesAfterFraming { stage, extra } => {
                write!(f, "{stage} framing 位后存在多余字节：{extra} 字节")
            }
            Self::SerialMismatch {
                id_serial,
                comment_serial,
            } => {
                write!(
                    f,
                    "识别头页序列号 0x{id_serial:08X} 与注释头页序列号 0x{comment_serial:08X} 不一致"
                )
            }
            Self::CommentPageCannotBeBos { serial } => {
                write!(f, "逻辑流 0x{serial:08X} 的注释头页不允许设置 BOS 标志")
            }
            Self::NonContiguousHeaderSequence {
                id_sequence,
                comment_sequence,
            } => {
                write!(
                    f,
                    "识别头页序号 {id_sequence} 与注释头页序号 {comment_sequence} 不连续"
                )
            }
        }
    }
}

impl std::error::Error for OggVorbisSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OggSerialPolicy {
    pub allow_zero_serial: bool,
    pub allow_all_ones_serial: bool,
    pub require_bos_sequence_zero: bool,
    pub allow_sequence_gap: bool,
    pub verify_crc: bool,
}

impl Default for OggSerialPolicy {
    fn default() -> Self {
        Self {
            allow_zero_serial: false,
            allow_all_ones_serial: false,
            require_bos_sequence_zero: true,
            allow_sequence_gap: false,
            verify_crc: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VorbisSpecLimits {
    pub max_channels: u8,
    pub min_sample_rate: u32,
    pub max_sample_rate: u32,
    pub strict_framing_byte: bool,
    pub max_vendor_bytes: usize,
    pub max_comment_count: usize,
    pub max_comment_bytes: usize,
    pub max_total_comment_bytes: usize,
    pub reject_control_chars: bool,
    pub reject_trailing_bytes: bool,
}

impl Default for VorbisSpecLimits {
    fn default() -> Self {
        Self {
            max_channels: 8,
            min_sample_rate: 8_000,
            max_sample_rate: 192_000,
            strict_framing_byte: true,
            max_vendor_bytes: 1_024,
            max_comment_count: 1_024,
            max_comment_bytes: 65_536,
            max_total_comment_bytes: 1_048_576,
            reject_control_chars: true,
            reject_trailing_bytes: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggPageHeader {
    pub version: u8,
    pub header_type: u8,
    pub granule_position: u64,
    pub bitstream_serial_number: u32,
    pub page_sequence_number: u32,
    pub crc_checksum: u32,
    pub segment_table: Vec<u8>,
    pub body_len: usize,
}

impl OggPageHeader {
    pub fn is_continuation(&self) -> bool {
        (self.header_type & OGG_FLAG_CONTINUATION) != 0
    }

    pub fn is_bos(&self) -> bool {
        (self.header_type & OGG_FLAG_BOS) != 0
    }

    pub fn is_eos(&self) -> bool {
        (self.header_type & OGG_FLAG_EOS) != 0
    }

    pub fn is_granule_unset(&self) -> bool {
        self.granule_position == u64::MAX
    }

    pub fn total_header_len(&self) -> usize {
        OGG_HEADER_MIN_LEN + self.segment_table.len()
    }

    pub fn total_page_len(&self) -> usize {
        self.total_header_len() + self.body_len
    }

    pub fn packet_spans(&self) -> (Vec<usize>, Option<usize>) {
        let mut completed = Vec::new();
        let mut current: usize = 0;
        let mut in_packet = false;
        for &seg in &self.segment_table {
            current += seg as usize;
            in_packet = true;
            if seg < 255 {
                completed.push(current);
                current = 0;
                in_packet = false;
            }
        }
        let trailing = if in_packet { Some(current) } else { None };
        (completed, trailing)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggStreamState {
    pub last_sequence: u32,
    pub saw_bos: bool,
    pub saw_eos: bool,
    pub page_count: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OggPageTracker {
    streams: BTreeMap<u32, OggStreamState>,
    completed_serials: BTreeSet<u32>,
    policy: OggSerialPolicy,
}

impl OggPageTracker {
    pub fn new(policy: OggSerialPolicy) -> Self {
        Self {
            streams: BTreeMap::new(),
            completed_serials: BTreeSet::new(),
            policy,
        }
    }

    pub fn active_serials(&self) -> BTreeSet<u32> {
        let mut active = BTreeSet::new();
        for (&serial, state) in &self.streams {
            if !state.saw_eos {
                active.insert(serial);
            }
        }
        active
    }

    pub fn completed_serials(&self) -> &BTreeSet<u32> {
        &self.completed_serials
    }

    pub fn stream_state(&self, serial: u32) -> Option<&OggStreamState> {
        self.streams.get(&serial)
    }

    pub fn observe(&mut self, header: &OggPageHeader) -> Result<(), OggVorbisSpecError> {
        validate_serial_number(header.bitstream_serial_number, self.policy)?;
        let serial = header.bitstream_serial_number;
        let seq = header.page_sequence_number;

        if let Some(state) = self.streams.get_mut(&serial) {
            if state.saw_eos {
                return Err(OggVorbisSpecError::PacketAfterEos { serial });
            }
            if header.is_bos() {
                return Err(OggVorbisSpecError::DuplicateBosSerial { serial });
            }
            if state.last_sequence == u32::MAX {
                return Err(OggVorbisSpecError::SequenceOverflow { serial });
            }
            if seq == state.last_sequence {
                return Err(OggVorbisSpecError::DuplicatePageSequence {
                    serial,
                    sequence: seq,
                });
            }
            let expected = state.last_sequence + 1;
            if seq != expected && !self.policy.allow_sequence_gap {
                return Err(OggVorbisSpecError::SequenceGap {
                    serial,
                    expected,
                    actual: seq,
                });
            }
            if seq < expected {
                return Err(OggVorbisSpecError::SequenceGap {
                    serial,
                    expected,
                    actual: seq,
                });
            }
            state.last_sequence = seq;
            state.page_count += 1;
            if header.is_eos() {
                state.saw_eos = true;
                self.completed_serials.insert(serial);
            }
            return Ok(());
        }

        if !header.is_bos() {
            return Err(OggVorbisSpecError::MissingBosForSerial { serial });
        }
        if self.policy.require_bos_sequence_zero && seq != 0 {
            return Err(OggVorbisSpecError::NonZeroInitialSequence {
                serial,
                sequence: seq,
            });
        }
        let saw_eos = header.is_eos();
        if saw_eos {
            self.completed_serials.insert(serial);
        }
        self.streams.insert(
            serial,
            OggStreamState {
                last_sequence: seq,
                saw_bos: true,
                saw_eos,
                page_count: 1,
            },
        );
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VorbisIdHeader {
    pub vorbis_version: u32,
    pub audio_channels: u8,
    pub audio_sample_rate: u32,
    pub bitrate_maximum: i32,
    pub bitrate_nominal: i32,
    pub bitrate_minimum: i32,
    pub blocksize_0: u16,
    pub blocksize_1: u16,
    pub framing_flag: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VorbisCommentEntry {
    pub field_name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VorbisCommentHeader {
    pub vendor: String,
    pub comments: Vec<VorbisCommentEntry>,
    pub framing_flag: u8,
}

impl VorbisCommentHeader {
    pub fn grouped_uppercase(&self) -> BTreeMap<String, Vec<String>> {
        let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for entry in &self.comments {
            map.entry(entry.field_name.to_ascii_uppercase())
                .or_default()
                .push(entry.value.clone());
        }
        map
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggVorbisHeaderReport {
    pub serial_number: u32,
    pub id_header: VorbisIdHeader,
    pub comment_header: VorbisCommentHeader,
    pub grouped_tags: BTreeMap<String, Vec<String>>,
}

pub fn compute_ogg_crc32(page_bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0;
    for (idx, &byte) in page_bytes.iter().enumerate() {
        let effective = if (22..26).contains(&idx) { 0 } else { byte };
        crc ^= (effective as u32) << 24;
        for _ in 0..8 {
            if (crc & 0x8000_0000) != 0 {
                crc = (crc << 1) ^ OGG_CRC_POLY;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

pub fn validate_serial_number(
    serial: u32,
    policy: OggSerialPolicy,
) -> Result<(), OggVorbisSpecError> {
    if serial == 0 && !policy.allow_zero_serial {
        return Err(OggVorbisSpecError::InvalidSerialNumber {
            serial,
            reason: "策略禁止使用全零序列号".to_string(),
        });
    }
    if serial == u32::MAX && !policy.allow_all_ones_serial {
        return Err(OggVorbisSpecError::InvalidSerialNumber {
            serial,
            reason: "策略禁止使用全一保留序列号".to_string(),
        });
    }
    Ok(())
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i32_le(bytes: &[u8], offset: usize) -> Option<i32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Option<u64> {
    let slice = bytes.get(offset..offset + 8)?;
    Some(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

pub fn parse_ogg_page_header(bytes: &[u8]) -> Result<OggPageHeader, OggVorbisSpecError> {
    if bytes.len() < OGG_HEADER_MIN_LEN {
        return Err(OggVorbisSpecError::OggHeaderTooShort {
            actual: bytes.len(),
            expected: OGG_HEADER_MIN_LEN,
        });
    }
    let found = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if found != OGG_CAPTURE {
        return Err(OggVorbisSpecError::InvalidOggCapture { found });
    }
    let version = bytes[4];
    if version != 0 {
        return Err(OggVorbisSpecError::UnsupportedOggVersion { version });
    }
    let header_type = bytes[5];
    if (header_type & OGG_FLAG_RESERVED_MASK) != 0 {
        return Err(OggVorbisSpecError::InvalidOggHeaderFlags { flags: header_type });
    }
    let granule_position = read_u64_le(bytes, 6).ok_or(OggVorbisSpecError::OggHeaderTooShort {
        actual: bytes.len(),
        expected: OGG_HEADER_MIN_LEN,
    })?;
    let bitstream_serial_number =
        read_u32_le(bytes, 14).ok_or(OggVorbisSpecError::OggHeaderTooShort {
            actual: bytes.len(),
            expected: OGG_HEADER_MIN_LEN,
        })?;
    let page_sequence_number =
        read_u32_le(bytes, 18).ok_or(OggVorbisSpecError::OggHeaderTooShort {
            actual: bytes.len(),
            expected: OGG_HEADER_MIN_LEN,
        })?;
    let crc_checksum = read_u32_le(bytes, 22).ok_or(OggVorbisSpecError::OggHeaderTooShort {
        actual: bytes.len(),
        expected: OGG_HEADER_MIN_LEN,
    })?;
    let seg_count = bytes[26] as usize;
    let header_end = OGG_HEADER_MIN_LEN + seg_count;
    if bytes.len() < header_end {
        return Err(OggVorbisSpecError::OggHeaderTooShort {
            actual: bytes.len(),
            expected: header_end,
        });
    }
    let segment_table = bytes[OGG_HEADER_MIN_LEN..header_end].to_vec();
    let body_len = segment_table.iter().map(|&v| v as usize).sum();
    Ok(OggPageHeader {
        version,
        header_type,
        granule_position,
        bitstream_serial_number,
        page_sequence_number,
        crc_checksum,
        segment_table,
        body_len,
    })
}

pub fn validate_ogg_page_frame(
    page_bytes: &[u8],
    policy: OggSerialPolicy,
) -> Result<OggPageHeader, OggVorbisSpecError> {
    let header = parse_ogg_page_header(page_bytes)?;
    validate_serial_number(header.bitstream_serial_number, policy)?;
    let expected_len = header.total_page_len();
    if page_bytes.len() != expected_len {
        return Err(OggVorbisSpecError::OggPageLengthMismatch {
            actual: page_bytes.len(),
            expected: expected_len,
        });
    }
    if policy.verify_crc {
        let actual_crc = compute_ogg_crc32(page_bytes);
        if actual_crc != header.crc_checksum {
            return Err(OggVorbisSpecError::OggCrcMismatch {
                expected: header.crc_checksum,
                actual: actual_crc,
            });
        }
    }
    Ok(header)
}

fn is_valid_blocksize(value: u16) -> bool {
    (64..=8_192).contains(&value) && value.is_power_of_two()
}

pub fn parse_vorbis_id_header(
    packet: &[u8],
    limits: VorbisSpecLimits,
) -> Result<VorbisIdHeader, OggVorbisSpecError> {
    if packet.len() < VORBIS_ID_LEN {
        return Err(OggVorbisSpecError::VorbisPacketTooShort {
            kind: "识别头".to_string(),
            actual: packet.len(),
            minimum: VORBIS_ID_LEN,
        });
    }
    if packet[0] != VORBIS_PACKET_ID {
        return Err(OggVorbisSpecError::InvalidVorbisPacketType {
            expected: VORBIS_PACKET_ID,
            actual: packet[0],
        });
    }
    if packet[1..7] != VORBIS_SIGNATURE {
        return Err(OggVorbisSpecError::InvalidVorbisSignature {
            found: packet[1..7].to_vec(),
        });
    }
    let vorbis_version =
        read_u32_le(packet, 7).ok_or(OggVorbisSpecError::VorbisPacketTooShort {
            kind: "识别头".to_string(),
            actual: packet.len(),
            minimum: VORBIS_ID_LEN,
        })?;
    if vorbis_version != 0 {
        return Err(OggVorbisSpecError::UnsupportedVorbisVersion {
            version: vorbis_version,
        });
    }
    let audio_channels = packet[11];
    if audio_channels == 0 || audio_channels > limits.max_channels {
        return Err(OggVorbisSpecError::InvalidAudioChannels {
            channels: audio_channels,
            max_channels: limits.max_channels,
        });
    }
    let audio_sample_rate =
        read_u32_le(packet, 12).ok_or(OggVorbisSpecError::VorbisPacketTooShort {
            kind: "识别头".to_string(),
            actual: packet.len(),
            minimum: VORBIS_ID_LEN,
        })?;
    if audio_sample_rate < limits.min_sample_rate || audio_sample_rate > limits.max_sample_rate {
        return Err(OggVorbisSpecError::InvalidSampleRate {
            sample_rate: audio_sample_rate,
            min_rate: limits.min_sample_rate,
            max_rate: limits.max_sample_rate,
        });
    }
    let bitrate_maximum =
        read_i32_le(packet, 16).ok_or(OggVorbisSpecError::VorbisPacketTooShort {
            kind: "识别头".to_string(),
            actual: packet.len(),
            minimum: VORBIS_ID_LEN,
        })?;
    let bitrate_nominal =
        read_i32_le(packet, 20).ok_or(OggVorbisSpecError::VorbisPacketTooShort {
            kind: "识别头".to_string(),
            actual: packet.len(),
            minimum: VORBIS_ID_LEN,
        })?;
    let bitrate_minimum =
        read_i32_le(packet, 24).ok_or(OggVorbisSpecError::VorbisPacketTooShort {
            kind: "识别头".to_string(),
            actual: packet.len(),
            minimum: VORBIS_ID_LEN,
        })?;
    if (bitrate_maximum > 0 && bitrate_minimum > 0 && bitrate_minimum > bitrate_maximum)
        || (bitrate_maximum > 0 && bitrate_nominal > 0 && bitrate_nominal > bitrate_maximum)
        || (bitrate_minimum > 0 && bitrate_nominal > 0 && bitrate_nominal < bitrate_minimum)
    {
        return Err(OggVorbisSpecError::InvalidBitrateBounds {
            minimum: bitrate_minimum,
            nominal: bitrate_nominal,
            maximum: bitrate_maximum,
        });
    }
    let blocksize_byte = packet[28];
    let shift_0 = blocksize_byte & 0x0F;
    let shift_1 = blocksize_byte >> 4;
    let blocksize_0 = if shift_0 < 16 { 1u16 << shift_0 } else { 0 };
    let blocksize_1 = if shift_1 < 16 { 1u16 << shift_1 } else { 0 };
    if !is_valid_blocksize(blocksize_0)
        || !is_valid_blocksize(blocksize_1)
        || blocksize_0 > blocksize_1
    {
        return Err(OggVorbisSpecError::InvalidBlocksize {
            blocksize_0,
            blocksize_1,
        });
    }
    let framing_flag = packet[29];
    let valid_framing = if limits.strict_framing_byte {
        framing_flag == 0x01
    } else {
        (framing_flag & 0x01) == 0x01
    };
    if !valid_framing {
        return Err(OggVorbisSpecError::InvalidFramingFlag {
            stage: "Vorbis 识别头".to_string(),
            flag: framing_flag,
        });
    }
    if limits.reject_trailing_bytes && packet.len() > VORBIS_ID_LEN {
        return Err(OggVorbisSpecError::TrailingBytesAfterFraming {
            stage: "Vorbis 识别头".to_string(),
            extra: packet.len() - VORBIS_ID_LEN,
        });
    }
    Ok(VorbisIdHeader {
        vorbis_version,
        audio_channels,
        audio_sample_rate,
        bitrate_maximum,
        bitrate_nominal,
        bitrate_minimum,
        blocksize_0,
        blocksize_1,
        framing_flag,
    })
}

pub fn validate_vorbis_comment_field_name(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    name.bytes()
        .all(|b| (0x20..=0x7D).contains(&b) && b != b'=')
}

pub fn parse_vorbis_comment_header(
    packet: &[u8],
    limits: VorbisSpecLimits,
) -> Result<VorbisCommentHeader, OggVorbisSpecError> {
    if packet.len() < 16 {
        return Err(OggVorbisSpecError::VorbisPacketTooShort {
            kind: "注释头".to_string(),
            actual: packet.len(),
            minimum: 16,
        });
    }
    if packet[0] != VORBIS_PACKET_COMMENT {
        return Err(OggVorbisSpecError::InvalidVorbisPacketType {
            expected: VORBIS_PACKET_COMMENT,
            actual: packet[0],
        });
    }
    if packet[1..7] != VORBIS_SIGNATURE {
        return Err(OggVorbisSpecError::InvalidVorbisSignature {
            found: packet[1..7].to_vec(),
        });
    }
    let mut cursor: usize = 7;
    let vendor_len =
        read_u32_le(packet, cursor).ok_or(OggVorbisSpecError::VorbisPacketTooShort {
            kind: "注释头".to_string(),
            actual: packet.len(),
            minimum: cursor + 4,
        })?;
    cursor += 4;
    let vendor_len_usize = vendor_len as usize;
    let remaining_after_vendor_len = packet.len().saturating_sub(cursor);
    if vendor_len_usize > remaining_after_vendor_len {
        return Err(OggVorbisSpecError::VendorLengthOverflow {
            vendor_len,
            remaining: remaining_after_vendor_len,
        });
    }
    if vendor_len_usize > limits.max_vendor_bytes {
        return Err(OggVorbisSpecError::VendorTooLong {
            actual: vendor_len_usize,
            limit: limits.max_vendor_bytes,
        });
    }
    let vendor_bytes = &packet[cursor..cursor + vendor_len_usize];
    let vendor = std::str::from_utf8(vendor_bytes)
        .map_err(|_| OggVorbisSpecError::InvalidUtf8 {
            field: "vendor".to_string(),
        })?
        .to_string();
    cursor += vendor_len_usize;

    let comment_count =
        read_u32_le(packet, cursor).ok_or(OggVorbisSpecError::VorbisPacketTooShort {
            kind: "注释头".to_string(),
            actual: packet.len(),
            minimum: cursor + 4,
        })?;
    cursor += 4;
    if (comment_count as usize) > limits.max_comment_count {
        return Err(OggVorbisSpecError::CommentCountExceeded {
            actual: comment_count,
            limit: limits.max_comment_count,
        });
    }

    let mut comments = Vec::with_capacity(comment_count as usize);
    let mut total_comment_bytes: usize = 0;

    for idx in 0..(comment_count as usize) {
        let len = read_u32_le(packet, cursor).ok_or(OggVorbisSpecError::VorbisPacketTooShort {
            kind: "注释头".to_string(),
            actual: packet.len(),
            minimum: cursor + 4,
        })?;
        cursor += 4;
        let len_usize = len as usize;
        let remaining = packet.len().saturating_sub(cursor);
        if len_usize > remaining {
            return Err(OggVorbisSpecError::CommentLengthOverflow {
                index: idx,
                comment_len: len,
                remaining,
            });
        }
        if len_usize > limits.max_comment_bytes {
            return Err(OggVorbisSpecError::CommentTooLong {
                index: idx,
                actual: len_usize,
                limit: limits.max_comment_bytes,
            });
        }
        total_comment_bytes = total_comment_bytes.saturating_add(len_usize);
        if total_comment_bytes > limits.max_total_comment_bytes {
            return Err(OggVorbisSpecError::TotalCommentBytesExceeded {
                actual: total_comment_bytes,
                limit: limits.max_total_comment_bytes,
            });
        }
        let raw = &packet[cursor..cursor + len_usize];
        cursor += len_usize;
        let text = std::str::from_utf8(raw).map_err(|_| OggVorbisSpecError::InvalidUtf8 {
            field: format!("comment[{idx}]"),
        })?;
        let (field_name, value) = text
            .split_once('=')
            .ok_or(OggVorbisSpecError::MissingCommentSeparator { index: idx })?;
        if !validate_vorbis_comment_field_name(field_name) {
            return Err(OggVorbisSpecError::InvalidCommentFieldName {
                index: idx,
                name: field_name.to_string(),
            });
        }
        if limits.reject_control_chars {
            for b in value.bytes() {
                if (b < 0x20 && b != b'\t' && b != b'\n' && b != b'\r') || b == 0x7F {
                    return Err(OggVorbisSpecError::InvalidCommentControlChar {
                        index: idx,
                        byte: b,
                    });
                }
            }
        }
        comments.push(VorbisCommentEntry {
            field_name: field_name.to_string(),
            value: value.to_string(),
        });
    }

    if cursor >= packet.len() {
        return Err(OggVorbisSpecError::VorbisPacketTooShort {
            kind: "注释头".to_string(),
            actual: packet.len(),
            minimum: cursor + 1,
        });
    }
    let framing_flag = packet[cursor];
    let valid_framing = if limits.strict_framing_byte {
        framing_flag == 0x01
    } else {
        (framing_flag & 0x01) == 0x01
    };
    if !valid_framing {
        return Err(OggVorbisSpecError::InvalidFramingFlag {
            stage: "Vorbis 注释头".to_string(),
            flag: framing_flag,
        });
    }
    cursor += 1;
    if limits.reject_trailing_bytes && cursor < packet.len() {
        return Err(OggVorbisSpecError::TrailingBytesAfterFraming {
            stage: "Vorbis 注释头".to_string(),
            extra: packet.len() - cursor,
        });
    }
    Ok(VorbisCommentHeader {
        vendor,
        comments,
        framing_flag,
    })
}

pub fn validate_ogg_vorbis_pair(
    id_page: &OggPageHeader,
    comment_page: &OggPageHeader,
    id_packet: &[u8],
    comment_packet: &[u8],
    serial_policy: OggSerialPolicy,
    limits: VorbisSpecLimits,
) -> Result<OggVorbisHeaderReport, OggVorbisSpecError> {
    let mut tracker = OggPageTracker::new(serial_policy);
    tracker.observe(id_page)?;
    if comment_page.bitstream_serial_number != id_page.bitstream_serial_number {
        return Err(OggVorbisSpecError::SerialMismatch {
            id_serial: id_page.bitstream_serial_number,
            comment_serial: comment_page.bitstream_serial_number,
        });
    }
    if comment_page.is_bos() {
        return Err(OggVorbisSpecError::CommentPageCannotBeBos {
            serial: comment_page.bitstream_serial_number,
        });
    }
    if id_page.page_sequence_number.checked_add(1) != Some(comment_page.page_sequence_number) {
        return Err(OggVorbisSpecError::NonContiguousHeaderSequence {
            id_sequence: id_page.page_sequence_number,
            comment_sequence: comment_page.page_sequence_number,
        });
    }
    tracker.observe(comment_page)?;

    let id_header = parse_vorbis_id_header(id_packet, limits)?;
    let comment_header = parse_vorbis_comment_header(comment_packet, limits)?;
    let grouped_tags = comment_header.grouped_uppercase();

    Ok(OggVorbisHeaderReport {
        serial_number: id_page.bitstream_serial_number,
        id_header,
        comment_header,
        grouped_tags,
    })
}

#[cfg(test)]
mod tests;
