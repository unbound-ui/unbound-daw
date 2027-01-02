use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const UL_PREFIX: [u8; 4] = [0x06, 0x0E, 0x2B, 0x34];
const OP1A_BYTE_12: u8 = 0x01;
const OP1A_BYTE_13: u8 = 0x01;
const MAX_BER_OCTETS: usize = 8;
const MAX_TRIPLETS_DEFAULT: usize = 4096;
const MIN_PARTITION_BODY_LEN: usize = 88;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MxfOp1aSpecError {
    TruncatedData {
        context: &'static str,
        expected: usize,
        actual: usize,
    },
    InvalidUniversalLabel {
        reason: String,
    },
    InvalidBerLength {
        reason: String,
    },
    LengthOverflow {
        context: &'static str,
    },
    TooManyTriplets {
        limit: usize,
    },
    InvalidPartitionPack {
        offset: u64,
        reason: String,
    },
    PartitionChainBroken {
        reason: String,
    },
    UnsupportedOperationalPattern {
        major: u8,
        minor: u8,
    },
    InvalidRandomIndexPack {
        reason: String,
    },
    InvalidIndexTable {
        reason: String,
    },
    InvalidAudioTrack {
        track_id: u32,
        reason: String,
    },
    DuplicateTrackId {
        track_kind: &'static str,
        track_id: u32,
    },
    InvalidTimecode {
        reason: String,
    },
    InvalidRational {
        numerator: u32,
        denominator: u32,
    },
    IndexOutOfRange {
        index_sid: u32,
        edit_unit: u64,
        duration: u64,
    },
}

impl fmt::Display for MxfOp1aSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedData {
                context,
                expected,
                actual,
            } => write!(
                f,
                "数据长度不足（{context}）：至少需要 {expected} 字节，实际仅 {actual} 字节"
            ),
            Self::InvalidUniversalLabel { reason } => {
                write!(f, "通用标签（UL）非法：{reason}")
            }
            Self::InvalidBerLength { reason } => {
                write!(f, "BER 长度字段非法：{reason}")
            }
            Self::LengthOverflow { context } => {
                write!(f, "数值计算溢出（{context}）")
            }
            Self::TooManyTriplets { limit } => {
                write!(f, "KLV 三元组数量超过上限 {limit}")
            }
            Self::InvalidPartitionPack { offset, reason } => {
                write!(f, "偏移 {offset} 处分区包非法：{reason}")
            }
            Self::PartitionChainBroken { reason } => {
                write!(f, "分区链表校验失败：{reason}")
            }
            Self::UnsupportedOperationalPattern { major, minor } => {
                write!(f, "不支持的操作模式：OP-{major:02X}.{minor:02X}，要求 OP1a")
            }
            Self::InvalidRandomIndexPack { reason } => {
                write!(f, "随机索引包（RIP）非法：{reason}")
            }
            Self::InvalidIndexTable { reason } => {
                write!(f, "索引表分段非法：{reason}")
            }
            Self::InvalidAudioTrack { track_id, reason } => {
                write!(f, "音频精华轨 {track_id} 参数非法：{reason}")
            }
            Self::DuplicateTrackId {
                track_kind,
                track_id,
            } => write!(f, "检测到重复的{track_kind}轨道编号：{track_id}"),
            Self::InvalidTimecode { reason } => {
                write!(f, "时间码参数非法：{reason}")
            }
            Self::InvalidRational {
                numerator,
                denominator,
            } => write!(
                f,
                "有理数 {numerator}/{denominator} 非法：分母不能为零且分子不能为零"
            ),
            Self::IndexOutOfRange {
                index_sid,
                edit_unit,
                duration,
            } => write!(
                f,
                "索引流 {index_sid} 寻址越界：请求编辑单元 {edit_unit}，有效总时长 {duration}"
            ),
        }
    }
}

impl std::error::Error for MxfOp1aSpecError {}

pub fn default_max_triplets() -> usize {
    MAX_TRIPLETS_DEFAULT
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UniversalLabel(pub [u8; 16]);

impl UniversalLabel {
    pub fn from_slice(bytes: &[u8]) -> Result<Self, MxfOp1aSpecError> {
        if bytes.len() < 16 {
            return Err(MxfOp1aSpecError::TruncatedData {
                context: "读取 16 字节通用标签",
                expected: 16,
                actual: bytes.len(),
            });
        }
        let mut raw = [0u8; 16];
        raw.copy_from_slice(&bytes[..16]);
        let ul = Self(raw);
        ul.validate()?;
        Ok(ul)
    }

    pub fn validate(&self) -> Result<(), MxfOp1aSpecError> {
        if self.0[..4] != UL_PREFIX {
            return Err(MxfOp1aSpecError::InvalidUniversalLabel {
                reason: "前缀必须为 06 0E 2B 34".to_string(),
            });
        }
        Ok(())
    }

    pub fn bytes(&self) -> &[u8; 16] {
        &self.0
    }

    pub fn classify(&self) -> LabelCategory {
        if self.0[..4] != UL_PREFIX {
            return LabelCategory::Unknown;
        }
        match (self.0[4], self.0[5], self.0[6], self.0[13]) {
            (0x02, 0x05, 0x01, 0x02) => LabelCategory::PartitionPack,
            (0x02, 0x05, 0x01, 0x04) => LabelCategory::HeaderMetadata,
            (0x02, 0x05, 0x01, 0x10) => LabelCategory::IndexTableSegment,
            (0x02, 0x05, 0x01, 0x11) => LabelCategory::RandomIndexPack,
            (0x01, 0x01, 0x01, 0x01) => LabelCategory::KlvFill,
            (0x01, 0x02, 0x01, 0x16) => LabelCategory::EssenceElement,
            (0x01, 0x02, 0x01, 0x14) => LabelCategory::TimecodeTrack,
            _ => LabelCategory::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LabelCategory {
    PartitionPack,
    HeaderMetadata,
    EssenceElement,
    IndexTableSegment,
    RandomIndexPack,
    KlvFill,
    TimecodeTrack,
    Unknown,
}

impl LabelCategory {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::PartitionPack => "分区包",
            Self::HeaderMetadata => "头元数据",
            Self::EssenceElement => "精华流元素",
            Self::IndexTableSegment => "索引表分段",
            Self::RandomIndexPack => "随机索引包",
            Self::KlvFill => "KLV 填充项",
            Self::TimecodeTrack => "时间码轨",
            Self::Unknown => "未知标签",
        }
    }
}

pub fn decode_ber_length(bytes: &[u8]) -> Result<(u64, usize), MxfOp1aSpecError> {
    let first = *bytes.first().ok_or(MxfOp1aSpecError::TruncatedData {
        context: "读取 BER 长度首字节",
        expected: 1,
        actual: 0,
    })?;
    if (first & 0x80) == 0 {
        return Ok((u64::from(first), 1));
    }
    let octet_count = usize::from(first & 0x7F);
    if octet_count == 0 {
        return Err(MxfOp1aSpecError::InvalidBerLength {
            reason: "不允许不定长编码（0x80）".to_string(),
        });
    }
    if octet_count > MAX_BER_OCTETS {
        return Err(MxfOp1aSpecError::InvalidBerLength {
            reason: format!("长度字节数 {octet_count} 超过上限 {MAX_BER_OCTETS}"),
        });
    }
    let needed = 1 + octet_count;
    if bytes.len() < needed {
        return Err(MxfOp1aSpecError::TruncatedData {
            context: "读取 BER 长格式长度字段",
            expected: needed,
            actual: bytes.len(),
        });
    }
    let mut value = 0u64;
    for byte in &bytes[1..needed] {
        value = (value << 8) | u64::from(*byte);
    }
    Ok((value, needed))
}

pub fn encode_ber_length(length: u64, min_octets: usize) -> Result<Vec<u8>, MxfOp1aSpecError> {
    if min_octets > MAX_BER_OCTETS {
        return Err(MxfOp1aSpecError::InvalidBerLength {
            reason: format!("最小长度字节数 {min_octets} 超过上限 {MAX_BER_OCTETS}"),
        });
    }
    if min_octets == 0 && length <= 0x7F {
        return Ok(vec![length as u8]);
    }
    let mut required = 1usize;
    let mut shifted = length >> 8;
    while shifted > 0 {
        required += 1;
        shifted >>= 8;
    }
    let count = required.max(min_octets.max(1));
    if count > MAX_BER_OCTETS {
        return Err(MxfOp1aSpecError::InvalidBerLength {
            reason: "待编码长度超过 64 位无符号整数范围".to_string(),
        });
    }
    let mut out = Vec::with_capacity(1 + count);
    out.push(0x80 | (count as u8));
    for idx in (0..count).rev() {
        out.push(((length >> (idx * 8)) & 0xFF) as u8);
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KlvTriplet {
    pub key: UniversalLabel,
    pub category: LabelCategory,
    pub triplet_offset: u64,
    pub value_offset: u64,
    pub value_length: u64,
    pub total_length: u64,
}

pub fn parse_klv_stream(
    bytes: &[u8],
    max_triplets: usize,
) -> Result<Vec<KlvTriplet>, MxfOp1aSpecError> {
    let mut cursor = 0usize;
    let mut triplets = Vec::new();
    while cursor < bytes.len() {
        if triplets.len() >= max_triplets {
            return Err(MxfOp1aSpecError::TooManyTriplets {
                limit: max_triplets,
            });
        }
        let remaining = &bytes[cursor..];
        let key = UniversalLabel::from_slice(remaining)?;
        let (value_len, ber_len) = decode_ber_length(&remaining[16..])?;
        let header_len = 16usize
            .checked_add(ber_len)
            .ok_or(MxfOp1aSpecError::LengthOverflow {
                context: "KLV 头部字节长度",
            })?;
        let value_len_usize =
            usize::try_from(value_len).map_err(|_| MxfOp1aSpecError::LengthOverflow {
                context: "KLV 值长度转换为平台下标",
            })?;
        let total_len =
            header_len
                .checked_add(value_len_usize)
                .ok_or(MxfOp1aSpecError::LengthOverflow {
                    context: "KLV 三元组总长度",
                })?;
        if remaining.len() < total_len {
            return Err(MxfOp1aSpecError::TruncatedData {
                context: "读取 KLV 值载荷",
                expected: total_len,
                actual: remaining.len(),
            });
        }
        triplets.push(KlvTriplet {
            key,
            category: key.classify(),
            triplet_offset: cursor as u64,
            value_offset: (cursor + header_len) as u64,
            value_length: value_len,
            total_length: total_len as u64,
        });
        cursor += total_len;
    }
    Ok(triplets)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartitionKind {
    Header,
    Body,
    Footer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartitionStatus {
    OpenIncomplete,
    ClosedIncomplete,
    OpenComplete,
    ClosedComplete,
}

impl PartitionStatus {
    pub fn is_closed(self) -> bool {
        matches!(self, Self::ClosedIncomplete | Self::ClosedComplete)
    }

    pub fn is_complete(self) -> bool {
        matches!(self, Self::OpenComplete | Self::ClosedComplete)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationalPattern {
    Op1a,
    Op1b,
    Op2a,
    OpAtom,
    Other {
        item_complexity: u8,
        package_complexity: u8,
    },
}

impl OperationalPattern {
    pub fn from_ul(ul: &UniversalLabel) -> Self {
        match (ul.0[12], ul.0[13]) {
            (0x01, 0x01) => Self::Op1a,
            (0x01, 0x02) => Self::Op1b,
            (0x02, 0x01) => Self::Op2a,
            (0x10, 0x00) => Self::OpAtom,
            (item_complexity, package_complexity) => Self::Other {
                item_complexity,
                package_complexity,
            },
        }
    }

    pub fn is_op1a(self) -> bool {
        matches!(self, Self::Op1a)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartitionPack {
    pub kind: PartitionKind,
    pub status: PartitionStatus,
    pub major_version: u16,
    pub minor_version: u16,
    pub kag_size: u32,
    pub this_partition: u64,
    pub previous_partition: u64,
    pub footer_partition: u64,
    pub header_byte_count: u64,
    pub index_byte_count: u64,
    pub index_sid: u32,
    pub body_offset: u64,
    pub body_sid: u32,
    pub operational_pattern: OperationalPattern,
    pub essence_containers: Vec<UniversalLabel>,
}

fn read_u16_be(bytes: &[u8], offset: usize) -> Result<u16, MxfOp1aSpecError> {
    let end = offset + 2;
    if bytes.len() < end {
        return Err(MxfOp1aSpecError::TruncatedData {
            context: "读取大端 u16 字段",
            expected: end,
            actual: bytes.len(),
        });
    }
    Ok(u16::from_be_bytes([bytes[offset], bytes[offset + 1]]))
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Result<u32, MxfOp1aSpecError> {
    let end = offset + 4;
    if bytes.len() < end {
        return Err(MxfOp1aSpecError::TruncatedData {
            context: "读取大端 u32 字段",
            expected: end,
            actual: bytes.len(),
        });
    }
    Ok(u32::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]))
}

fn read_u64_be(bytes: &[u8], offset: usize) -> Result<u64, MxfOp1aSpecError> {
    let end = offset + 8;
    if bytes.len() < end {
        return Err(MxfOp1aSpecError::TruncatedData {
            context: "读取大端 u64 字段",
            expected: end,
            actual: bytes.len(),
        });
    }
    Ok(u64::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ]))
}

pub fn parse_partition_pack(
    key: UniversalLabel,
    value: &[u8],
) -> Result<PartitionPack, MxfOp1aSpecError> {
    key.validate()?;
    if value.len() < MIN_PARTITION_BODY_LEN {
        return Err(MxfOp1aSpecError::TruncatedData {
            context: "读取分区包主体",
            expected: MIN_PARTITION_BODY_LEN,
            actual: value.len(),
        });
    }
    let kind = match key.0[14] {
        0x02 => PartitionKind::Header,
        0x03 => PartitionKind::Body,
        0x04 => PartitionKind::Footer,
        other => {
            return Err(MxfOp1aSpecError::InvalidPartitionPack {
                offset: read_u64_be(value, 8)?,
                reason: format!("未知分区类型字节：0x{other:02X}"),
            });
        }
    };
    let status = match key.0[15] {
        0x01 => PartitionStatus::OpenIncomplete,
        0x02 => PartitionStatus::ClosedIncomplete,
        0x03 => PartitionStatus::OpenComplete,
        0x04 => PartitionStatus::ClosedComplete,
        other => {
            return Err(MxfOp1aSpecError::InvalidPartitionPack {
                offset: read_u64_be(value, 8)?,
                reason: format!("未知分区状态字节：0x{other:02X}"),
            });
        }
    };
    let major_version = read_u16_be(value, 0)?;
    let minor_version = read_u16_be(value, 2)?;
    let kag_size = read_u32_be(value, 4)?;
    let this_partition = read_u64_be(value, 8)?;
    let previous_partition = read_u64_be(value, 16)?;
    let footer_partition = read_u64_be(value, 24)?;
    let header_byte_count = read_u64_be(value, 32)?;
    let index_byte_count = read_u64_be(value, 40)?;
    let index_sid = read_u32_be(value, 48)?;
    let body_offset = read_u64_be(value, 52)?;
    let body_sid = read_u32_be(value, 60)?;
    let op_ul = UniversalLabel::from_slice(&value[64..80])?;
    let operational_pattern = OperationalPattern::from_ul(&op_ul);
    let batch_count = usize::try_from(read_u32_be(value, 80)?).map_err(|_| {
        MxfOp1aSpecError::InvalidPartitionPack {
            offset: this_partition,
            reason: "精华容器批次计数溢出".to_string(),
        }
    })?;
    let batch_elem_len = usize::try_from(read_u32_be(value, 84)?).map_err(|_| {
        MxfOp1aSpecError::InvalidPartitionPack {
            offset: this_partition,
            reason: "精华容器元素长度溢出".to_string(),
        }
    })?;
    if batch_count > 0 && batch_elem_len != 16 {
        return Err(MxfOp1aSpecError::InvalidPartitionPack {
            offset: this_partition,
            reason: format!("精华容器标签长度必须为 16 字节，实际为 {batch_elem_len}"),
        });
    }
    let expected_len = MIN_PARTITION_BODY_LEN
        .checked_add(
            batch_count
                .checked_mul(16)
                .ok_or(MxfOp1aSpecError::LengthOverflow {
                    context: "分区包精华容器数组长度",
                })?,
        )
        .ok_or(MxfOp1aSpecError::LengthOverflow {
            context: "分区包总长度",
        })?;
    if value.len() < expected_len {
        return Err(MxfOp1aSpecError::TruncatedData {
            context: "读取分区包精华容器标签列表",
            expected: expected_len,
            actual: value.len(),
        });
    }
    let mut essence_containers = Vec::with_capacity(batch_count);
    for idx in 0..batch_count {
        let start = MIN_PARTITION_BODY_LEN + idx * 16;
        essence_containers.push(UniversalLabel::from_slice(&value[start..start + 16])?);
    }
    Ok(PartitionPack {
        kind,
        status,
        major_version,
        minor_version,
        kag_size,
        this_partition,
        previous_partition,
        footer_partition,
        header_byte_count,
        index_byte_count,
        index_sid,
        body_offset,
        body_sid,
        operational_pattern,
        essence_containers,
    })
}

pub fn validate_partition_chain(partitions: &[PartitionPack]) -> Result<(), MxfOp1aSpecError> {
    if partitions.is_empty() {
        return Err(MxfOp1aSpecError::PartitionChainBroken {
            reason: "分区链表为空".to_string(),
        });
    }
    let first = &partitions[0];
    if first.kind != PartitionKind::Header {
        return Err(MxfOp1aSpecError::PartitionChainBroken {
            reason: "首个分区必须为 Header 分区".to_string(),
        });
    }
    if first.this_partition != 0 || first.previous_partition != 0 {
        return Err(MxfOp1aSpecError::PartitionChainBroken {
            reason: "Header 分区的 this_partition 与 previous_partition 必须均为 0".to_string(),
        });
    }
    let mut prev_offset = 0u64;
    for (idx, part) in partitions.iter().enumerate() {
        if !part.operational_pattern.is_op1a() {
            let (major, minor) = match part.operational_pattern {
                OperationalPattern::Op1a => (OP1A_BYTE_12, OP1A_BYTE_13),
                OperationalPattern::Op1b => (0x01, 0x02),
                OperationalPattern::Op2a => (0x02, 0x01),
                OperationalPattern::OpAtom => (0x10, 0x00),
                OperationalPattern::Other {
                    item_complexity,
                    package_complexity,
                } => (item_complexity, package_complexity),
            };
            return Err(MxfOp1aSpecError::UnsupportedOperationalPattern { major, minor });
        }
        if part.major_version != 1 {
            return Err(MxfOp1aSpecError::InvalidPartitionPack {
                offset: part.this_partition,
                reason: format!("不支持的 MXF 主版本号：{}", part.major_version),
            });
        }
        if part.kag_size > 0 && part.this_partition % u64::from(part.kag_size) != 0 {
            return Err(MxfOp1aSpecError::InvalidPartitionPack {
                offset: part.this_partition,
                reason: format!("分区偏移未按 KAG 大小 {} 对齐", part.kag_size),
            });
        }
        if idx > 0 {
            if part.kind == PartitionKind::Header {
                return Err(MxfOp1aSpecError::PartitionChainBroken {
                    reason: "非首位置不允许再次出现 Header 分区".to_string(),
                });
            }
            if part.this_partition <= prev_offset {
                return Err(MxfOp1aSpecError::PartitionChainBroken {
                    reason: format!(
                        "分区偏移未严格递增：{} <= {}",
                        part.this_partition, prev_offset
                    ),
                });
            }
            if part.previous_partition != prev_offset {
                return Err(MxfOp1aSpecError::PartitionChainBroken {
                    reason: format!(
                        "偏移 {} 处 previous_partition 回指错误：期望 {}，实际 {}",
                        part.this_partition, prev_offset, part.previous_partition
                    ),
                });
            }
            prev_offset = part.this_partition;
        }
    }
    let last = &partitions[partitions.len() - 1];
    if last.kind == PartitionKind::Footer {
        if last.status != PartitionStatus::ClosedComplete {
            return Err(MxfOp1aSpecError::InvalidPartitionPack {
                offset: last.this_partition,
                reason: "广播级 OP1a Footer 分区必须处于 ClosedComplete 状态".to_string(),
            });
        }
        for part in partitions {
            if part.footer_partition != 0 && part.footer_partition != last.this_partition {
                return Err(MxfOp1aSpecError::PartitionChainBroken {
                    reason: format!(
                        "偏移 {} 处 footer_partition 指向 {}，与实际 Footer 偏移 {} 不一致",
                        part.this_partition, part.footer_partition, last.this_partition
                    ),
                });
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RipEntry {
    pub body_sid: u32,
    pub byte_offset: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RandomIndexPack {
    pub entries: Vec<RipEntry>,
    pub overall_length: u32,
}

pub fn parse_random_index_pack(value: &[u8]) -> Result<RandomIndexPack, MxfOp1aSpecError> {
    if value.len() < 4 || (value.len() - 4) % 12 != 0 {
        return Err(MxfOp1aSpecError::InvalidRandomIndexPack {
            reason: format!("RIP 主体长度 {} 不符合 12*N+4 字节约束", value.len()),
        });
    }
    let entry_count = (value.len() - 4) / 12;
    let mut entries = Vec::with_capacity(entry_count);
    let mut prev_offset = None;
    for idx in 0..entry_count {
        let base = idx * 12;
        let body_sid = read_u32_be(value, base)?;
        let byte_offset = read_u64_be(value, base + 4)?;
        if let Some(prev) = prev_offset
            && byte_offset <= prev
        {
            return Err(MxfOp1aSpecError::InvalidRandomIndexPack {
                reason: format!("RIP 分区偏移未严格递增：{byte_offset} <= {prev}"),
            });
        }
        prev_offset = Some(byte_offset);
        entries.push(RipEntry {
            body_sid,
            byte_offset,
        });
    }
    let overall_length = read_u32_be(value, value.len() - 4)?;
    Ok(RandomIndexPack {
        entries,
        overall_length,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rational {
    pub numerator: u32,
    pub denominator: u32,
}

impl Rational {
    pub fn new(numerator: u32, denominator: u32) -> Result<Self, MxfOp1aSpecError> {
        if numerator == 0 || denominator == 0 {
            return Err(MxfOp1aSpecError::InvalidRational {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn reduced(self) -> Result<Self, MxfOp1aSpecError> {
        if self.numerator == 0 || self.denominator == 0 {
            return Err(MxfOp1aSpecError::InvalidRational {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        let mut a = self.numerator;
        let mut b = self.denominator;
        while b != 0 {
            let r = a % b;
            a = b;
            b = r;
        }
        Ok(Self {
            numerator: self.numerator / a,
            denominator: self.denominator / a,
        })
    }

    pub fn as_f64(self) -> f64 {
        f64::from(self.numerator) / f64::from(self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexEntry {
    pub temporal_offset: i8,
    pub key_frame_offset: i8,
    pub flags: u8,
    pub stream_offset: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexTableSegment {
    pub index_sid: u32,
    pub body_sid: u32,
    pub edit_rate: Rational,
    pub index_start_position: u64,
    pub index_duration: u64,
    pub edit_unit_byte_count: u32,
    pub entries: Vec<IndexEntry>,
}

impl IndexTableSegment {
    pub fn validate(&self) -> Result<(), MxfOp1aSpecError> {
        self.edit_rate.reduced()?;
        if self.index_sid == 0 {
            return Err(MxfOp1aSpecError::InvalidIndexTable {
                reason: "index_sid 不能为 0".to_string(),
            });
        }
        if self.edit_unit_byte_count == 0 && self.entries.is_empty() {
            return Err(MxfOp1aSpecError::InvalidIndexTable {
                reason: "VBR 索引分段（edit_unit_byte_count 为 0）必须包含至少一条索引项"
                    .to_string(),
            });
        }
        if self.edit_unit_byte_count == 0 && self.index_duration != self.entries.len() as u64 {
            return Err(MxfOp1aSpecError::InvalidIndexTable {
                reason: format!(
                    "VBR 索引分段时长 {} 与索引项数量 {} 不一致",
                    self.index_duration,
                    self.entries.len()
                ),
            });
        }
        Ok(())
    }

    pub fn resolve_edit_unit_offset(&self, edit_unit: u64) -> Result<u64, MxfOp1aSpecError> {
        if edit_unit < self.index_start_position {
            return Err(MxfOp1aSpecError::IndexOutOfRange {
                index_sid: self.index_sid,
                edit_unit,
                duration: self.index_duration,
            });
        }
        let rel = edit_unit - self.index_start_position;
        if rel >= self.index_duration {
            return Err(MxfOp1aSpecError::IndexOutOfRange {
                index_sid: self.index_sid,
                edit_unit,
                duration: self.index_duration,
            });
        }
        if self.edit_unit_byte_count > 0 {
            return rel.checked_mul(u64::from(self.edit_unit_byte_count)).ok_or(
                MxfOp1aSpecError::LengthOverflow {
                    context: "CBR 编辑单元字节偏移",
                },
            );
        }
        let idx = usize::try_from(rel).map_err(|_| MxfOp1aSpecError::LengthOverflow {
            context: "VBR 索引项下标",
        })?;
        self.entries
            .get(idx)
            .map(|entry| entry.stream_offset)
            .ok_or(MxfOp1aSpecError::IndexOutOfRange {
                index_sid: self.index_sid,
                edit_unit,
                duration: self.index_duration,
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioEssenceCoding {
    PcmLittleEndian,
    PcmBigEndian,
    Aes3FrameWrapped,
    Aes3ClipWrapped,
    DolbyE,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrappingKind {
    FrameWrapped,
    ClipWrapped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioEssenceTrack {
    pub track_id: u32,
    pub track_number: u32,
    pub body_sid: u32,
    pub coding: AudioEssenceCoding,
    pub wrapping: WrappingKind,
    pub sample_rate: Rational,
    pub channel_count: u16,
    pub bit_depth: u8,
    pub block_align: u16,
    pub samples_per_edit_unit: u32,
    pub duration_edit_units: u64,
    pub locked_to_video: bool,
}

impl AudioEssenceTrack {
    pub fn validate(&self) -> Result<(), MxfOp1aSpecError> {
        self.sample_rate.reduced()?;
        if self.track_id == 0 {
            return Err(MxfOp1aSpecError::InvalidAudioTrack {
                track_id: self.track_id,
                reason: "轨道编号不能为 0".to_string(),
            });
        }
        if self.channel_count == 0 {
            return Err(MxfOp1aSpecError::InvalidAudioTrack {
                track_id: self.track_id,
                reason: "声道数必须大于 0".to_string(),
            });
        }
        if !matches!(self.bit_depth, 16 | 20 | 24 | 32) {
            return Err(MxfOp1aSpecError::InvalidAudioTrack {
                track_id: self.track_id,
                reason: format!("不支持的量化位深：{} 位", self.bit_depth),
            });
        }
        let bytes_per_sample = u16::from(self.bit_depth.div_ceil(8));
        let expected_align = self.channel_count.checked_mul(bytes_per_sample).ok_or(
            MxfOp1aSpecError::LengthOverflow {
                context: "音频帧块对齐字节数",
            },
        )?;
        if self.block_align != expected_align {
            return Err(MxfOp1aSpecError::InvalidAudioTrack {
                track_id: self.track_id,
                reason: format!(
                    "block_align 不匹配：期望 {expected_align}，实际 {}",
                    self.block_align
                ),
            });
        }
        if self.samples_per_edit_unit == 0 {
            return Err(MxfOp1aSpecError::InvalidAudioTrack {
                track_id: self.track_id,
                reason: "每编辑单元采样数必须大于 0".to_string(),
            });
        }
        Ok(())
    }

    pub fn edit_unit_to_sample_offset(&self, edit_unit: u64) -> Result<u64, MxfOp1aSpecError> {
        if edit_unit > self.duration_edit_units {
            return Err(MxfOp1aSpecError::InvalidAudioTrack {
                track_id: self.track_id,
                reason: format!(
                    "请求编辑单元 {edit_unit} 超出音频轨总时长 {}",
                    self.duration_edit_units
                ),
            });
        }
        edit_unit
            .checked_mul(u64::from(self.samples_per_edit_unit))
            .ok_or(MxfOp1aSpecError::LengthOverflow {
                context: "编辑单元换算音频采样偏移",
            })
    }

    pub fn total_bytes(&self) -> Result<u64, MxfOp1aSpecError> {
        let total_samples = self
            .duration_edit_units
            .checked_mul(u64::from(self.samples_per_edit_unit))
            .ok_or(MxfOp1aSpecError::LengthOverflow {
                context: "音频轨总采样数",
            })?;
        total_samples
            .checked_mul(u64::from(self.block_align))
            .ok_or(MxfOp1aSpecError::LengthOverflow {
                context: "音频轨总字节数",
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimecodeRate {
    Fps23_976,
    Fps24,
    Fps25,
    Fps29_97DropFrame,
    Fps29_97NonDrop,
    Fps30,
    Fps50,
    Fps59_94DropFrame,
    Fps59_94NonDrop,
    Fps60,
}

impl TimecodeRate {
    pub fn rounded_timebase(self) -> u8 {
        match self {
            Self::Fps23_976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29_97DropFrame | Self::Fps29_97NonDrop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps59_94DropFrame | Self::Fps59_94NonDrop | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps29_97DropFrame | Self::Fps59_94DropFrame)
    }

    pub fn drop_frames_per_minute(self) -> u64 {
        match self {
            Self::Fps29_97DropFrame => 2,
            Self::Fps59_94DropFrame => 4,
            _ => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
}

impl SmpteTimecode {
    pub fn validate(&self, rate: TimecodeRate) -> Result<(), MxfOp1aSpecError> {
        if self.drop_frame != rate.is_drop_frame() {
            return Err(MxfOp1aSpecError::InvalidTimecode {
                reason: "时间码丢帧标志与帧率模式不一致".to_string(),
            });
        }
        if self.hours >= 24 {
            return Err(MxfOp1aSpecError::InvalidTimecode {
                reason: format!("小时字段越界：{}，合法范围 0..=23", self.hours),
            });
        }
        if self.minutes >= 60 {
            return Err(MxfOp1aSpecError::InvalidTimecode {
                reason: format!("分钟字段越界：{}，合法范围 0..=59", self.minutes),
            });
        }
        if self.seconds >= 60 {
            return Err(MxfOp1aSpecError::InvalidTimecode {
                reason: format!("秒字段越界：{}，合法范围 0..=59", self.seconds),
            });
        }
        let tb = rate.rounded_timebase();
        if self.frames >= tb {
            return Err(MxfOp1aSpecError::InvalidTimecode {
                reason: format!("帧字段越界：{}，当前时基最大 {}", self.frames, tb - 1),
            });
        }
        let dropped = rate.drop_frames_per_minute();
        if dropped > 0
            && self.seconds == 0
            && self.minutes % 10 != 0
            && u64::from(self.frames) < dropped
        {
            return Err(MxfOp1aSpecError::InvalidTimecode {
                reason: format!(
                    "丢帧时间码 {:02}:{:02}:{:02};{:02} 命中被跳过帧号",
                    self.hours, self.minutes, self.seconds, self.frames
                ),
            });
        }
        Ok(())
    }

    pub fn format_smpte(&self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }
}

pub fn timecode_to_frame_count(
    tc: SmpteTimecode,
    rate: TimecodeRate,
) -> Result<u64, MxfOp1aSpecError> {
    tc.validate(rate)?;
    let tb = u64::from(rate.rounded_timebase());
    let total_minutes = u64::from(tc.hours) * 60 + u64::from(tc.minutes);
    let raw_frames = (total_minutes * 60 + u64::from(tc.seconds)) * tb + u64::from(tc.frames);
    let drop_per_min = rate.drop_frames_per_minute();
    if drop_per_min == 0 {
        return Ok(raw_frames);
    }
    let dropped_total = drop_per_min * (total_minutes - total_minutes / 10);
    Ok(raw_frames - dropped_total)
}

pub fn frame_count_to_timecode(
    frame_count: u64,
    rate: TimecodeRate,
) -> Result<SmpteTimecode, MxfOp1aSpecError> {
    let tb = u64::from(rate.rounded_timebase());
    let drop_per_min = rate.drop_frames_per_minute();
    let max_daily = if drop_per_min == 0 {
        24 * 3600 * tb
    } else {
        24 * 3600 * tb - drop_per_min * (24 * 60 - 24 * 6)
    };
    if frame_count >= max_daily {
        return Err(MxfOp1aSpecError::InvalidTimecode {
            reason: format!("帧计数 {frame_count} 超出 24 小时范围 {max_daily}"),
        });
    }
    if drop_per_min == 0 {
        let frames = (frame_count % tb) as u8;
        let total_seconds = frame_count / tb;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = (total_minutes / 60) as u8;
        return Ok(SmpteTimecode {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame: false,
        });
    }
    let frames_per_min = tb * 60 - drop_per_min;
    let frames_per_10min = tb * 600 - drop_per_min * 9;
    let ten_min_blocks = frame_count / frames_per_10min;
    let remainder = frame_count % frames_per_10min;
    let adjusted = if remainder < drop_per_min {
        frame_count + drop_per_min * 9 * ten_min_blocks
    } else {
        frame_count
            + drop_per_min * 9 * ten_min_blocks
            + drop_per_min * ((remainder - drop_per_min) / frames_per_min)
    };
    let frames = (adjusted % tb) as u8;
    let total_seconds = adjusted / tb;
    let seconds = (total_seconds % 60) as u8;
    let total_minutes = total_seconds / 60;
    let minutes = (total_minutes % 60) as u8;
    let hours = (total_minutes / 60) as u8;
    Ok(SmpteTimecode {
        hours,
        minutes,
        seconds,
        frames,
        drop_frame: true,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimecodeTrackSpec {
    pub track_id: u32,
    pub rate: TimecodeRate,
    pub start_timecode: SmpteTimecode,
    pub duration_frames: u64,
    pub source_package_name: String,
}

impl TimecodeTrackSpec {
    pub fn validate(&self) -> Result<(), MxfOp1aSpecError> {
        if self.track_id == 0 {
            return Err(MxfOp1aSpecError::InvalidTimecode {
                reason: "时间码轨道编号不能为 0".to_string(),
            });
        }
        self.start_timecode.validate(self.rate)?;
        if self.duration_frames == 0 {
            return Err(MxfOp1aSpecError::InvalidTimecode {
                reason: "时间码轨时长必须大于 0 帧".to_string(),
            });
        }
        Ok(())
    }

    pub fn resolve_timecode_at_offset(
        &self,
        frame_offset: u64,
    ) -> Result<SmpteTimecode, MxfOp1aSpecError> {
        if frame_offset >= self.duration_frames {
            return Err(MxfOp1aSpecError::InvalidTimecode {
                reason: format!(
                    "偏移帧 {frame_offset} 超出时间码轨时长 {}",
                    self.duration_frames
                ),
            });
        }
        let start = timecode_to_frame_count(self.start_timecode, self.rate)?;
        let target = start
            .checked_add(frame_offset)
            .ok_or(MxfOp1aSpecError::LengthOverflow {
                context: "时间码偏移累加",
            })?;
        frame_count_to_timecode(target, self.rate)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MxfOp1aPackage {
    pub partitions: Vec<PartitionPack>,
    pub rip: Option<RandomIndexPack>,
    pub index_segments: BTreeMap<u32, IndexTableSegment>,
    pub audio_tracks: BTreeMap<u32, AudioEssenceTrack>,
    pub timecode_tracks: BTreeMap<u32, TimecodeTrackSpec>,
}

impl Default for MxfOp1aPackage {
    fn default() -> Self {
        Self::new()
    }
}

impl MxfOp1aPackage {
    pub fn new() -> Self {
        Self {
            partitions: Vec::new(),
            rip: None,
            index_segments: BTreeMap::new(),
            audio_tracks: BTreeMap::new(),
            timecode_tracks: BTreeMap::new(),
        }
    }

    pub fn add_audio_track(&mut self, track: AudioEssenceTrack) -> Result<(), MxfOp1aSpecError> {
        track.validate()?;
        if self.audio_tracks.contains_key(&track.track_id) {
            return Err(MxfOp1aSpecError::DuplicateTrackId {
                track_kind: "音频",
                track_id: track.track_id,
            });
        }
        self.audio_tracks.insert(track.track_id, track);
        Ok(())
    }

    pub fn add_timecode_track(&mut self, track: TimecodeTrackSpec) -> Result<(), MxfOp1aSpecError> {
        track.validate()?;
        if self.timecode_tracks.contains_key(&track.track_id) {
            return Err(MxfOp1aSpecError::DuplicateTrackId {
                track_kind: "时间码",
                track_id: track.track_id,
            });
        }
        self.timecode_tracks.insert(track.track_id, track);
        Ok(())
    }

    pub fn add_index_segment(
        &mut self,
        segment: IndexTableSegment,
    ) -> Result<(), MxfOp1aSpecError> {
        segment.validate()?;
        self.index_segments.insert(segment.index_sid, segment);
        Ok(())
    }

    pub fn audit(&self) -> Result<MxfOp1aAuditReport, MxfOp1aSpecError> {
        validate_partition_chain(&self.partitions)?;
        let mut warnings = Vec::new();
        let mut referenced_sids = BTreeSet::new();
        let mut total_audio_channels = 0u32;
        let mut max_duration = 0u64;
        let mut partition_offsets = BTreeSet::new();

        for part in &self.partitions {
            partition_offsets.insert(part.this_partition);
            if part.body_sid != 0 {
                referenced_sids.insert(part.body_sid);
            }
            if part.index_sid != 0 {
                referenced_sids.insert(part.index_sid);
            }
        }

        if let Some(rip) = &self.rip {
            for entry in &rip.entries {
                if !partition_offsets.contains(&entry.byte_offset) {
                    return Err(MxfOp1aSpecError::InvalidRandomIndexPack {
                        reason: format!("RIP 指向未知分区偏移 {}", entry.byte_offset),
                    });
                }
            }
        } else {
            warnings.push("缺少随机索引包（RIP），随机寻址需顺序扫描分区".to_string());
        }

        for track in self.audio_tracks.values() {
            track.validate()?;
            total_audio_channels =
                total_audio_channels.saturating_add(u32::from(track.channel_count));
            max_duration = max_duration.max(track.duration_edit_units);
            if !track.locked_to_video {
                warnings.push(format!(
                    "音频轨 {} 未标记锁定视频时钟（locked_to_video=false）",
                    track.track_id
                ));
            }
            if track.wrapping == WrappingKind::ClipWrapped {
                warnings.push(format!(
                    "音频轨 {} 使用 Clip 封装，广播交换通常建议 Frame 封装",
                    track.track_id
                ));
            }
        }

        for tc in self.timecode_tracks.values() {
            tc.validate()?;
        }

        for seg in self.index_segments.values() {
            seg.validate()?;
        }

        if self.timecode_tracks.is_empty() {
            warnings.push("缺少时间码轨，无法提供 SMPTE 时间基准".to_string());
        }

        let has_closed_footer = self.partitions.last().is_some_and(|p| {
            p.kind == PartitionKind::Footer && p.status == PartitionStatus::ClosedComplete
        });
        if !has_closed_footer {
            warnings.push("缺少 ClosedComplete 状态的 Footer 分区".to_string());
        }

        let is_broadcast_compliant = has_closed_footer
            && self.rip.is_some()
            && !self.audio_tracks.is_empty()
            && !self.timecode_tracks.is_empty()
            && self.audio_tracks.values().all(|t| t.locked_to_video);

        let fingerprint = self.compute_fingerprint();

        Ok(MxfOp1aAuditReport {
            is_broadcast_compliant,
            partition_count: self.partitions.len(),
            audio_track_count: self.audio_tracks.len(),
            timecode_track_count: self.timecode_tracks.len(),
            index_segment_count: self.index_segments.len(),
            total_audio_channels,
            max_audio_duration_edit_units: max_duration,
            referenced_sids,
            warnings,
            fingerprint,
        })
    }

    fn compute_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        let feed_u64 = |h: &mut u64, v: u64| {
            for b in v.to_be_bytes() {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(FNV_PRIME);
            }
        };
        feed_u64(&mut hash, self.partitions.len() as u64);
        for part in &self.partitions {
            feed_u64(&mut hash, part.this_partition);
            feed_u64(&mut hash, u64::from(part.body_sid));
            feed_u64(&mut hash, u64::from(part.index_sid));
        }
        for (id, track) in &self.audio_tracks {
            feed_u64(&mut hash, u64::from(*id));
            feed_u64(&mut hash, u64::from(track.channel_count));
            feed_u64(&mut hash, u64::from(track.bit_depth));
            feed_u64(&mut hash, track.duration_edit_units);
        }
        for (id, tc) in &self.timecode_tracks {
            feed_u64(&mut hash, u64::from(*id));
            feed_u64(&mut hash, tc.duration_frames);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MxfOp1aAuditReport {
    pub is_broadcast_compliant: bool,
    pub partition_count: usize,
    pub audio_track_count: usize,
    pub timecode_track_count: usize,
    pub index_segment_count: usize,
    pub total_audio_channels: u32,
    pub max_audio_duration_edit_units: u64,
    pub referenced_sids: BTreeSet<u32>,
    pub warnings: Vec<String>,
    pub fingerprint: u64,
}

#[cfg(test)]
mod tests;
