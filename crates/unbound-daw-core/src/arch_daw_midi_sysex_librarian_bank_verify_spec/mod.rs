use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const DATA_BYTE_MASK: u8 = 0x7F;
const MAGIC_HEADER_LEN: usize = 4;
const BANK_MAGIC: [u8; 4] = [0x55, 0x44, 0x42, 0x31];
const SNAPSHOT_MAGIC: [u8; 4] = [0x53, 0x59, 0x58, 0x31];
const PACKET_CMD_DATA: u8 = 0x42;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;
const FNV1A_32_OFFSET: u32 = 0x811c9dc5;
const FNV1A_32_PRIME: u32 = 0x01000193;
const PROTOCOL_VERSION: u8 = 1;
const MAX_PATCH_NAME_BYTES: usize = 64;
const MAX_CATEGORY_BYTES: usize = 32;
const MAX_BANK_NAME_BYTES: usize = 64;
const MAX_PACKET_SIZE_HARD_LIMIT: usize = 4096;
const MIN_CHUNK_PAYLOAD_BYTES: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysexVerifyError {
    EmptyMessage,
    InvalidStartByte(u8),
    InvalidEndByte(u8),
    UnexpectedStatusByte {
        offset: usize,
        byte: u8,
    },
    MessageTooShort {
        actual: usize,
        expected_min: usize,
    },
    MessageTooLong {
        actual: usize,
        max: usize,
    },
    InvalidManufacturerId(String),
    ManufacturerMismatch {
        expected: String,
        actual: String,
    },
    DeviceIdMismatch {
        expected: u8,
        actual: u8,
    },
    ModelIdMismatch {
        expected: u16,
        actual: u16,
    },
    InvalidPacketSequence {
        index: u16,
        total: u16,
    },
    DuplicatePacket(u16),
    MissingPackets(Vec<u16>),
    PacketLimitExceeded {
        actual: usize,
        max: usize,
    },
    ChunkSizeOutOfRange {
        size: usize,
        min: usize,
        max: usize,
    },
    PayloadSizeMismatch {
        expected: usize,
        actual: usize,
    },
    EmptyBankPayload,
    ChecksumMismatch {
        packet_index: u16,
        expected: u8,
        actual: u8,
    },
    UnsupportedChecksumAlgorithm(String),
    InvalidPackedLength(usize),
    InvalidBankHeader,
    UnsupportedBankVersion(u8),
    EmptyName(String),
    NameTooLong {
        field: String,
        len: usize,
        max: usize,
    },
    InvalidPatchIndex {
        index: u16,
        max: u16,
    },
    SessionNotOpen,
    SessionAlreadyComplete,
    SessionAborted,
    InvalidStateTransition {
        from: String,
        to: String,
    },
    UnsafePacketSize {
        packet_bytes: usize,
        device_max_bytes: usize,
    },
    UnsafeInterPacketDelay {
        actual_ms: u32,
        min_required_ms: u32,
    },
    UnsafeBandwidthRate {
        actual_bps: u32,
        max_allowed_bps: u32,
    },
    FactoryWriteProtected(u16),
    BackupRequiredBeforeWrite,
    RetryLimitExceeded {
        packet_index: u16,
        retries: u16,
        max: u16,
    },
    RoundTripMismatch {
        expected_fp: u64,
        actual_fp: u64,
        diff_count: usize,
    },
    SnapshotTampered,
    InternalOverflow(String),
}

impl SysexVerifyError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyMessage => String::from("系统专有消息为空，无法解析"),
            Self::InvalidStartByte(b) => {
                format!("系统专有消息起始字节无效：0x{b:02X}，必须为 0xF0")
            }
            Self::InvalidEndByte(b) => format!("系统专有消息结束字节无效：0x{b:02X}，必须为 0xF7"),
            Self::UnexpectedStatusByte { offset, byte } => {
                format!(
                    "消息体第 {offset} 字节出现非法状态字节：0x{byte:02X}，数据字节不得大于 0x7F"
                )
            }
            Self::MessageTooShort {
                actual,
                expected_min,
            } => {
                format!("消息长度过短：实际 {actual} 字节，最小要求 {expected_min} 字节")
            }
            Self::MessageTooLong { actual, max } => {
                format!("消息长度超限：实际 {actual} 字节，最大允许 {max} 字节")
            }
            Self::InvalidManufacturerId(detail) => format!("厂商标识无效：{detail}"),
            Self::ManufacturerMismatch { expected, actual } => {
                format!("厂商标识不匹配：期望 {expected}，实际 {actual}")
            }
            Self::DeviceIdMismatch { expected, actual } => {
                format!("设备编号不匹配：期望 {expected}，实际 {actual}")
            }
            Self::ModelIdMismatch { expected, actual } => {
                format!("机型编号不匹配：期望 {expected}，实际 {actual}")
            }
            Self::InvalidPacketSequence { index, total } => {
                format!("分包序号无效：序号 {index}，总包数 {total}")
            }
            Self::DuplicatePacket(index) => format!("检测到重复分包：序号 {index}"),
            Self::MissingPackets(list) => format!("音色库分包不完整，缺失分包序号：{list:?}"),
            Self::PacketLimitExceeded { actual, max } => {
                format!("分包数量超限：实际 {actual} 包，最大允许 {max} 包")
            }
            Self::ChunkSizeOutOfRange { size, min, max } => {
                format!("分包负载长度越界：实际 {size} 字节，允许范围 {min}..={max}")
            }
            Self::PayloadSizeMismatch { expected, actual } => {
                format!("重组负载长度不一致：期望 {expected} 字节，实际 {actual} 字节")
            }
            Self::EmptyBankPayload => String::from("音色库负载数据为空"),
            Self::ChecksumMismatch {
                packet_index,
                expected,
                actual,
            } => {
                format!(
                    "第 {packet_index} 包校验和核对失败：期望 0x{expected:02X}，实际 0x{actual:02X}"
                )
            }
            Self::UnsupportedChecksumAlgorithm(name) => format!("不支持的校验和算法：{name}"),
            Self::InvalidPackedLength(len) => format!("7 位编码数据长度非法：{len} 字节"),
            Self::InvalidBankHeader => String::from("音色库二进制魔数头无效"),
            Self::UnsupportedBankVersion(v) => format!("不支持的音色库格式版本：{v}"),
            Self::EmptyName(field) => format!("字段 {field} 名称不能为空"),
            Self::NameTooLong { field, len, max } => {
                format!("字段 {field} 长度超限：实际 {len} 字节，最大允许 {max} 字节")
            }
            Self::InvalidPatchIndex { index, max } => {
                format!("音色索引越界：索引 {index}，最大允许 {max}")
            }
            Self::SessionNotOpen => String::from("接收会话尚未打开或未处于接收状态"),
            Self::SessionAlreadyComplete => String::from("接收会话已完成校验，禁止重复写入"),
            Self::SessionAborted => String::from("接收会话已中止，无法继续操作"),
            Self::InvalidStateTransition { from, to } => {
                format!("非法会话状态转换：不能从 {from} 转换到 {to}")
            }
            Self::UnsafePacketSize {
                packet_bytes,
                device_max_bytes,
            } => {
                format!(
                    "单包字节数超出设备接收缓冲安全上限：{packet_bytes} 字节 > {device_max_bytes} 字节"
                )
            }
            Self::UnsafeInterPacketDelay {
                actual_ms,
                min_required_ms,
            } => {
                format!("包间隔时间过短：实际 {actual_ms} 毫秒，安全下限 {min_required_ms} 毫秒")
            }
            Self::UnsafeBandwidthRate {
                actual_bps,
                max_allowed_bps,
            } => {
                format!(
                    "传输速率超出安全阈值：实际 {actual_bps} 字节/秒，上限 {max_allowed_bps} 字节/秒"
                )
            }
            Self::FactoryWriteProtected(bank_id) => {
                format!("音色库 {bank_id} 为出厂保护库，当前安全策略禁止覆盖回传")
            }
            Self::BackupRequiredBeforeWrite => {
                String::from("安全策略要求在回传覆盖前完成原库备份确认")
            }
            Self::RetryLimitExceeded {
                packet_index,
                retries,
                max,
            } => {
                format!("第 {packet_index} 包重传次数超限：已重传 {retries} 次，上限 {max} 次")
            }
            Self::RoundTripMismatch {
                expected_fp,
                actual_fp,
                diff_count,
            } => {
                format!(
                    "安全回传核对失败：期望指纹 0x{expected_fp:016X}，回读指纹 0x{actual_fp:016X}，差异音色数 {diff_count}"
                )
            }
            Self::SnapshotTampered => String::from("会话快照校验失败，数据可能已被篡改"),
            Self::InternalOverflow(ctx) => format!("内部计数或偏移溢出：{ctx}"),
        }
    }
}

impl fmt::Display for SysexVerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for SysexVerifyError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ManufacturerId {
    OneByte(u8),
    ThreeByte([u8; 3]),
}

impl ManufacturerId {
    pub fn validate(&self) -> Result<(), SysexVerifyError> {
        match *self {
            Self::OneByte(b) => {
                if b == 0 || b > DATA_BYTE_MASK {
                    return Err(SysexVerifyError::InvalidManufacturerId(format!(
                        "单字节厂商标识越界：0x{b:02X}"
                    )));
                }
                Ok(())
            }
            Self::ThreeByte(bytes) => {
                if bytes[0] != 0 {
                    return Err(SysexVerifyError::InvalidManufacturerId(String::from(
                        "三字节扩展厂商标识首字节必须为 0x00",
                    )));
                }
                for (i, b) in bytes.iter().enumerate() {
                    if *b > DATA_BYTE_MASK {
                        return Err(SysexVerifyError::InvalidManufacturerId(format!(
                            "第 {i} 字节非法：0x{b:02X}"
                        )));
                    }
                }
                if bytes[1] == 0 && bytes[2] == 0 {
                    return Err(SysexVerifyError::InvalidManufacturerId(String::from(
                        "三字节扩展厂商标识不能全为零",
                    )));
                }
                Ok(())
            }
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        match *self {
            Self::OneByte(b) => vec![b],
            Self::ThreeByte(arr) => vec![arr[0], arr[1], arr[2]],
        }
    }

    pub fn from_slice(bytes: &[u8]) -> Result<(Self, usize), SysexVerifyError> {
        let Some(&first) = bytes.first() else {
            return Err(SysexVerifyError::InvalidManufacturerId(String::from(
                "缺少厂商标识字节",
            )));
        };
        if first == 0 {
            if bytes.len() < 3 {
                return Err(SysexVerifyError::InvalidManufacturerId(String::from(
                    "三字节扩展厂商标识长度不足",
                )));
            }
            let id = Self::ThreeByte([bytes[0], bytes[1], bytes[2]]);
            id.validate()?;
            Ok((id, 3))
        } else {
            let id = Self::OneByte(first);
            id.validate()?;
            Ok((id, 1))
        }
    }

    pub fn label(&self) -> String {
        match *self {
            Self::OneByte(b) => format!("{b:02X}"),
            Self::ThreeByte([a, b, c]) => format!("{a:02X}-{b:02X}-{c:02X}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceIdentity {
    pub manufacturer_id: ManufacturerId,
    pub device_id: u8,
    pub family_id: u16,
    pub model_id: u16,
    pub firmware_revision: u16,
}

impl DeviceIdentity {
    pub fn validate(&self) -> Result<(), SysexVerifyError> {
        self.manufacturer_id.validate()?;
        if self.device_id > DATA_BYTE_MASK {
            return Err(SysexVerifyError::UnexpectedStatusByte {
                offset: 0,
                byte: self.device_id,
            });
        }
        Ok(())
    }

    pub fn matches_device_id(&self, incoming: u8) -> bool {
        self.device_id == DATA_BYTE_MASK || incoming == DATA_BYTE_MASK || self.device_id == incoming
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChecksumAlgorithm {
    RolandSevenBit,
    YamahaTwosComplement,
    AdditiveSevenBit,
    XorSevenBit,
    Fnv1a32Fold7,
}

impl ChecksumAlgorithm {
    pub fn code(&self) -> u8 {
        match self {
            Self::RolandSevenBit => 1,
            Self::YamahaTwosComplement => 2,
            Self::AdditiveSevenBit => 3,
            Self::XorSevenBit => 4,
            Self::Fnv1a32Fold7 => 5,
        }
    }

    pub fn from_code(code: u8) -> Result<Self, SysexVerifyError> {
        match code {
            1 => Ok(Self::RolandSevenBit),
            2 => Ok(Self::YamahaTwosComplement),
            3 => Ok(Self::AdditiveSevenBit),
            4 => Ok(Self::XorSevenBit),
            5 => Ok(Self::Fnv1a32Fold7),
            _ => Err(SysexVerifyError::UnsupportedChecksumAlgorithm(format!(
                "代码 {code}"
            ))),
        }
    }

    pub fn name_zh(&self) -> &'static str {
        match self {
            Self::RolandSevenBit => "罗兰七位补码校验",
            Self::YamahaTwosComplement => "雅马哈二补数七位校验",
            Self::AdditiveSevenBit => "七位累加和校验",
            Self::XorSevenBit => "七位异或校验",
            Self::Fnv1a32Fold7 => "FNV1a 三十二位折叠七位校验",
        }
    }
}

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a32(bytes: &[u8]) -> u32 {
    let mut hash = FNV1A_32_OFFSET;
    for &b in bytes {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(FNV1A_32_PRIME);
    }
    hash
}

pub fn compute_checksum_byte(algorithm: ChecksumAlgorithm, data: &[u8]) -> u8 {
    match algorithm {
        ChecksumAlgorithm::RolandSevenBit => {
            let mut sum: u32 = 0;
            for &b in data {
                sum = sum.wrapping_add(u32::from(b));
            }
            ((128 - (sum & 0x7F)) & 0x7F) as u8
        }
        ChecksumAlgorithm::YamahaTwosComplement => {
            let mut sum: u8 = 0;
            for &b in data {
                sum = sum.wrapping_add(b);
            }
            (!sum).wrapping_add(1) & DATA_BYTE_MASK
        }
        ChecksumAlgorithm::AdditiveSevenBit => {
            let mut sum: u8 = 0;
            for &b in data {
                sum = sum.wrapping_add(b);
            }
            sum & DATA_BYTE_MASK
        }
        ChecksumAlgorithm::XorSevenBit => {
            let mut acc: u8 = 0;
            for &b in data {
                acc ^= b;
            }
            acc & DATA_BYTE_MASK
        }
        ChecksumAlgorithm::Fnv1a32Fold7 => {
            let h = fnv1a32(data);
            let folded = (h ^ (h >> 7) ^ (h >> 14) ^ (h >> 21) ^ (h >> 28)) & 0x7F;
            folded as u8
        }
    }
}

pub fn validate_7bit_data(bytes: &[u8]) -> Result<(), SysexVerifyError> {
    for (i, &b) in bytes.iter().enumerate() {
        if b > DATA_BYTE_MASK {
            return Err(SysexVerifyError::UnexpectedStatusByte { offset: i, byte: b });
        }
    }
    Ok(())
}

pub fn encode_7bit_packed(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() + raw.len() / 7 + 1);
    for chunk in raw.chunks(7) {
        let mut msb: u8 = 0;
        let msb_pos = out.len();
        out.push(0);
        for (i, &b) in chunk.iter().enumerate() {
            if (b & 0x80) != 0 {
                msb |= 1 << i;
            }
            out.push(b & DATA_BYTE_MASK);
        }
        out[msb_pos] = msb;
    }
    out
}

pub fn decode_7bit_packed(packed: &[u8]) -> Result<Vec<u8>, SysexVerifyError> {
    validate_7bit_data(packed)?;
    let mut out = Vec::with_capacity(packed.len());
    let mut cursor = 0;
    while cursor < packed.len() {
        let msb = packed[cursor];
        cursor += 1;
        if cursor == packed.len() {
            return Err(SysexVerifyError::InvalidPackedLength(packed.len()));
        }
        let end = (cursor + 7).min(packed.len());
        let group = &packed[cursor..end];
        for (i, &low) in group.iter().enumerate() {
            let high = ((msb >> i) & 1) << 7;
            out.push(high | low);
        }
        cursor = end;
    }
    Ok(out)
}

fn push_u16_7bit(out: &mut Vec<u8>, value: u16) {
    out.push((value & 0x7F) as u8);
    out.push(((value >> 7) & 0x7F) as u8);
    out.push(((value >> 14) & 0x03) as u8);
}

fn read_u16_7bit(data: &[u8], offset: usize) -> Result<(u16, usize), SysexVerifyError> {
    if offset + 3 > data.len() {
        return Err(SysexVerifyError::MessageTooShort {
            actual: data.len(),
            expected_min: offset + 3,
        });
    }
    let b0 = data[offset];
    let b1 = data[offset + 1];
    let b2 = data[offset + 2];
    if b0 > DATA_BYTE_MASK || b1 > DATA_BYTE_MASK || b2 > 0x03 {
        return Err(SysexVerifyError::InvalidPacketSequence { index: 0, total: 0 });
    }
    let val = u16::from(b0) | (u16::from(b1) << 7) | (u16::from(b2) << 14);
    Ok((val, offset + 3))
}

fn push_u32_7bit(out: &mut Vec<u8>, value: u32) {
    for shift in [0, 7, 14, 21, 28] {
        out.push(((value >> shift) & 0x7F) as u8);
    }
}

fn read_u32_7bit(data: &[u8], offset: usize) -> Result<(u32, usize), SysexVerifyError> {
    if offset + 5 > data.len() {
        return Err(SysexVerifyError::MessageTooShort {
            actual: data.len(),
            expected_min: offset + 5,
        });
    }
    let mut val: u32 = 0;
    for (idx, shift) in [0, 7, 14, 21, 28].iter().enumerate() {
        let b = data[offset + idx];
        if b > DATA_BYTE_MASK {
            return Err(SysexVerifyError::UnexpectedStatusByte {
                offset: offset + idx,
                byte: b,
            });
        }
        val |= u32::from(b) << shift;
    }
    Ok((val, offset + 5))
}

fn push_u16_le(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_u32_le(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_u64_le(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn read_u16_le(data: &[u8], offset: usize) -> Result<(u16, usize), SysexVerifyError> {
    let slice = data
        .get(offset..offset + 2)
        .ok_or(SysexVerifyError::MessageTooShort {
            actual: data.len(),
            expected_min: offset + 2,
        })?;
    Ok((u16::from_le_bytes([slice[0], slice[1]]), offset + 2))
}

fn read_u32_le(data: &[u8], offset: usize) -> Result<(u32, usize), SysexVerifyError> {
    let slice = data
        .get(offset..offset + 4)
        .ok_or(SysexVerifyError::MessageTooShort {
            actual: data.len(),
            expected_min: offset + 4,
        })?;
    Ok((
        u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]),
        offset + 4,
    ))
}

fn read_u64_le(data: &[u8], offset: usize) -> Result<(u64, usize), SysexVerifyError> {
    let slice = data
        .get(offset..offset + 8)
        .ok_or(SysexVerifyError::MessageTooShort {
            actual: data.len(),
            expected_min: offset + 8,
        })?;
    Ok((
        u64::from_le_bytes([
            slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
        ]),
        offset + 8,
    ))
}

fn read_string_utf8(
    data: &[u8],
    offset: usize,
    max_len: usize,
    field: &str,
) -> Result<(String, usize), SysexVerifyError> {
    let (len_u16, next) = read_u16_le(data, offset)?;
    let len = usize::from(len_u16);
    if len == 0 {
        return Err(SysexVerifyError::EmptyName(String::from(field)));
    }
    if len > max_len {
        return Err(SysexVerifyError::NameTooLong {
            field: String::from(field),
            len,
            max: max_len,
        });
    }
    let slice = data
        .get(next..next + len)
        .ok_or(SysexVerifyError::MessageTooShort {
            actual: data.len(),
            expected_min: next + len,
        })?;
    let text =
        String::from_utf8(slice.to_vec()).map_err(|_| SysexVerifyError::InvalidBankHeader)?;
    Ok((text, next + len))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchRecord {
    pub index: u16,
    pub name: String,
    pub category: String,
    pub data: Vec<u8>,
}

impl PatchRecord {
    pub fn new(
        index: u16,
        name: &str,
        category: &str,
        data: Vec<u8>,
    ) -> Result<Self, SysexVerifyError> {
        let trimmed_name = name.trim();
        if trimmed_name.is_empty() {
            return Err(SysexVerifyError::EmptyName(String::from("音色名称")));
        }
        if trimmed_name.len() > MAX_PATCH_NAME_BYTES {
            return Err(SysexVerifyError::NameTooLong {
                field: String::from("音色名称"),
                len: trimmed_name.len(),
                max: MAX_PATCH_NAME_BYTES,
            });
        }
        let trimmed_cat = category.trim();
        if trimmed_cat.is_empty() {
            return Err(SysexVerifyError::EmptyName(String::from("音色分类")));
        }
        if trimmed_cat.len() > MAX_CATEGORY_BYTES {
            return Err(SysexVerifyError::NameTooLong {
                field: String::from("音色分类"),
                len: trimmed_cat.len(),
                max: MAX_CATEGORY_BYTES,
            });
        }
        Ok(Self {
            index,
            name: String::from(trimmed_name),
            category: String::from(trimmed_cat),
            data,
        })
    }

    pub fn fingerprint(&self) -> u64 {
        let mut buf = Vec::new();
        push_u16_le(&mut buf, self.index);
        buf.extend_from_slice(self.name.as_bytes());
        buf.push(0);
        buf.extend_from_slice(self.category.as_bytes());
        buf.push(0);
        buf.extend_from_slice(&self.data);
        fnv1a64(&buf)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundBank {
    pub bank_id: u16,
    pub name: String,
    pub identity: DeviceIdentity,
    pub format_version: u8,
    pub write_protected: bool,
    pub patches: BTreeMap<u16, PatchRecord>,
}

impl SoundBank {
    pub fn new(
        bank_id: u16,
        name: &str,
        identity: DeviceIdentity,
        write_protected: bool,
    ) -> Result<Self, SysexVerifyError> {
        identity.validate()?;
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(SysexVerifyError::EmptyName(String::from("音色库名称")));
        }
        if trimmed.len() > MAX_BANK_NAME_BYTES {
            return Err(SysexVerifyError::NameTooLong {
                field: String::from("音色库名称"),
                len: trimmed.len(),
                max: MAX_BANK_NAME_BYTES,
            });
        }
        Ok(Self {
            bank_id,
            name: String::from(trimmed),
            identity,
            format_version: PROTOCOL_VERSION,
            write_protected,
            patches: BTreeMap::new(),
        })
    }

    pub fn insert_patch(&mut self, patch: PatchRecord) -> Result<(), SysexVerifyError> {
        if patch.index > 1023 {
            return Err(SysexVerifyError::InvalidPatchIndex {
                index: patch.index,
                max: 1023,
            });
        }
        self.patches.insert(patch.index, patch);
        Ok(())
    }

    pub fn to_payload(&self) -> Result<Vec<u8>, SysexVerifyError> {
        if self.patches.is_empty() {
            return Err(SysexVerifyError::EmptyBankPayload);
        }
        let mut out = Vec::new();
        out.extend_from_slice(&BANK_MAGIC);
        out.push(self.format_version);
        out.push(u8::from(self.write_protected));
        push_u16_le(&mut out, self.bank_id);
        let mfr_bytes = self.identity.manufacturer_id.to_bytes();
        out.push(mfr_bytes.len() as u8);
        out.extend_from_slice(&mfr_bytes);
        out.push(self.identity.device_id);
        push_u16_le(&mut out, self.identity.family_id);
        push_u16_le(&mut out, self.identity.model_id);
        push_u16_le(&mut out, self.identity.firmware_revision);
        push_u16_le(&mut out, self.name.len() as u16);
        out.extend_from_slice(self.name.as_bytes());
        push_u16_le(&mut out, self.patches.len() as u16);
        for patch in self.patches.values() {
            push_u16_le(&mut out, patch.index);
            push_u16_le(&mut out, patch.name.len() as u16);
            out.extend_from_slice(patch.name.as_bytes());
            push_u16_le(&mut out, patch.category.len() as u16);
            out.extend_from_slice(patch.category.as_bytes());
            push_u32_le(&mut out, patch.data.len() as u32);
            out.extend_from_slice(&patch.data);
        }
        let fp = fnv1a64(&out);
        push_u64_le(&mut out, fp);
        Ok(out)
    }

    pub fn from_payload(data: &[u8]) -> Result<Self, SysexVerifyError> {
        if data.len() < MAGIC_HEADER_LEN + 8 {
            return Err(SysexVerifyError::MessageTooShort {
                actual: data.len(),
                expected_min: MAGIC_HEADER_LEN + 8,
            });
        }
        let body_len = data.len() - 8;
        let body = &data[..body_len];
        let (stored_fp, _) = read_u64_le(data, body_len)?;
        let calc_fp = fnv1a64(body);
        if stored_fp != calc_fp {
            return Err(SysexVerifyError::RoundTripMismatch {
                expected_fp: stored_fp,
                actual_fp: calc_fp,
                diff_count: 1,
            });
        }
        if body[..4] != BANK_MAGIC {
            return Err(SysexVerifyError::InvalidBankHeader);
        }
        let version = body[4];
        if version != PROTOCOL_VERSION {
            return Err(SysexVerifyError::UnsupportedBankVersion(version));
        }
        let write_protected = body[5] != 0;
        let (bank_id, mut cur) = read_u16_le(body, 6)?;
        let &mfr_len = body.get(cur).ok_or(SysexVerifyError::InvalidBankHeader)?;
        cur += 1;
        let mfr_slice = body
            .get(cur..cur + usize::from(mfr_len))
            .ok_or(SysexVerifyError::InvalidBankHeader)?;
        let (manufacturer_id, used) = ManufacturerId::from_slice(mfr_slice)?;
        if used != usize::from(mfr_len) {
            return Err(SysexVerifyError::InvalidManufacturerId(String::from(
                "音色库厂商标识长度与实际内容不符",
            )));
        }
        cur += usize::from(mfr_len);
        let &device_id = body.get(cur).ok_or(SysexVerifyError::InvalidBankHeader)?;
        cur += 1;
        let (family_id, next) = read_u16_le(body, cur)?;
        let (model_id, next) = read_u16_le(body, next)?;
        let (firmware_revision, next) = read_u16_le(body, next)?;
        let identity = DeviceIdentity {
            manufacturer_id,
            device_id,
            family_id,
            model_id,
            firmware_revision,
        };
        let (name, next) = read_string_utf8(body, next, MAX_BANK_NAME_BYTES, "音色库名称")?;
        let (patch_count, mut cur) = read_u16_le(body, next)?;
        let mut bank = Self::new(bank_id, &name, identity, write_protected)?;
        for _ in 0..patch_count {
            let (index, next) = read_u16_le(body, cur)?;
            let (p_name, next) = read_string_utf8(body, next, MAX_PATCH_NAME_BYTES, "音色名称")?;
            let (p_cat, next) = read_string_utf8(body, next, MAX_CATEGORY_BYTES, "音色分类")?;
            let (data_len_u32, next) = read_u32_le(body, next)?;
            let data_len = usize::try_from(data_len_u32)
                .map_err(|_| SysexVerifyError::InternalOverflow(String::from("音色数据长度")))?;
            let p_data = body
                .get(next..next + data_len)
                .ok_or(SysexVerifyError::MessageTooShort {
                    actual: body.len(),
                    expected_min: next + data_len,
                })?
                .to_vec();
            cur = next + data_len;
            bank.insert_patch(PatchRecord::new(index, &p_name, &p_cat, p_data)?)?;
        }
        Ok(bank)
    }

    pub fn fingerprint(&self) -> Result<u64, SysexVerifyError> {
        let payload = self.to_payload()?;
        Ok(fnv1a64(&payload))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketizationConfig {
    pub chunk_payload_bytes: usize,
    pub max_packet_bytes: usize,
    pub max_packets_per_bank: usize,
    pub checksum_algorithm: ChecksumAlgorithm,
    pub min_inter_packet_delay_ms: u32,
}

impl PacketizationConfig {
    pub fn studio_default() -> Self {
        Self {
            chunk_payload_bytes: 128,
            max_packet_bytes: 512,
            max_packets_per_bank: 2048,
            checksum_algorithm: ChecksumAlgorithm::RolandSevenBit,
            min_inter_packet_delay_ms: 10,
        }
    }

    pub fn validate(&self) -> Result<(), SysexVerifyError> {
        if self.chunk_payload_bytes < MIN_CHUNK_PAYLOAD_BYTES
            || self.chunk_payload_bytes > self.max_packet_bytes
            || self.max_packet_bytes > MAX_PACKET_SIZE_HARD_LIMIT
        {
            return Err(SysexVerifyError::ChunkSizeOutOfRange {
                size: self.chunk_payload_bytes,
                min: MIN_CHUNK_PAYLOAD_BYTES,
                max: MAX_PACKET_SIZE_HARD_LIMIT.min(self.max_packet_bytes),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketHeader {
    pub session_id: u16,
    pub bank_id: u16,
    pub packet_index: u16,
    pub total_packets: u16,
    pub byte_offset: u32,
    pub total_raw_len: u32,
    pub algorithm: ChecksumAlgorithm,
    pub expected_checksum: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysexBankPacket {
    pub identity: DeviceIdentity,
    pub header: PacketHeader,
    pub encoded_payload: Vec<u8>,
    pub wire_bytes: Vec<u8>,
}

impl SysexBankPacket {
    pub fn encode(
        identity: DeviceIdentity,
        header: PacketHeader,
        encoded_payload: Vec<u8>,
    ) -> Result<Self, SysexVerifyError> {
        identity.validate()?;
        validate_7bit_data(&encoded_payload)?;
        if header.total_packets == 0 || header.packet_index >= header.total_packets {
            return Err(SysexVerifyError::InvalidPacketSequence {
                index: header.packet_index,
                total: header.total_packets,
            });
        }
        let checksum = compute_checksum_byte(header.algorithm, &encoded_payload);
        let mut final_header = header;
        final_header.expected_checksum = checksum;
        let mut wire = Vec::with_capacity(encoded_payload.len() + 32);
        wire.push(SYSEX_START);
        wire.extend_from_slice(&identity.manufacturer_id.to_bytes());
        wire.push(identity.device_id);
        push_u16_7bit(&mut wire, identity.model_id);
        wire.push(PACKET_CMD_DATA);
        push_u16_7bit(&mut wire, final_header.session_id);
        push_u16_7bit(&mut wire, final_header.bank_id);
        push_u16_7bit(&mut wire, final_header.packet_index);
        push_u16_7bit(&mut wire, final_header.total_packets);
        push_u32_7bit(&mut wire, final_header.byte_offset);
        push_u32_7bit(&mut wire, final_header.total_raw_len);
        wire.push(final_header.algorithm.code());
        wire.extend_from_slice(&encoded_payload);
        wire.push(checksum);
        wire.push(SYSEX_END);
        if wire.len() > MAX_PACKET_SIZE_HARD_LIMIT {
            return Err(SysexVerifyError::MessageTooLong {
                actual: wire.len(),
                max: MAX_PACKET_SIZE_HARD_LIMIT,
            });
        }
        Ok(Self {
            identity,
            header: final_header,
            encoded_payload,
            wire_bytes: wire,
        })
    }

    pub fn decode(wire: &[u8]) -> Result<Self, SysexVerifyError> {
        if wire.is_empty() {
            return Err(SysexVerifyError::EmptyMessage);
        }
        if wire[0] != SYSEX_START {
            return Err(SysexVerifyError::InvalidStartByte(wire[0]));
        }
        let last = wire[wire.len() - 1];
        if last != SYSEX_END {
            return Err(SysexVerifyError::InvalidEndByte(last));
        }
        if wire.len() < 28 {
            return Err(SysexVerifyError::MessageTooShort {
                actual: wire.len(),
                expected_min: 28,
            });
        }
        if wire.len() > MAX_PACKET_SIZE_HARD_LIMIT {
            return Err(SysexVerifyError::MessageTooLong {
                actual: wire.len(),
                max: MAX_PACKET_SIZE_HARD_LIMIT,
            });
        }
        let body = &wire[1..wire.len() - 1];
        validate_7bit_data(body)?;
        let (manufacturer_id, mfr_len) = ManufacturerId::from_slice(body)?;
        let mut cur = mfr_len;
        let &device_id = body.get(cur).ok_or(SysexVerifyError::MessageTooShort {
            actual: wire.len(),
            expected_min: cur + 2,
        })?;
        cur += 1;
        let (model_id, next) = read_u16_7bit(body, cur)?;
        let &cmd = body.get(next).ok_or(SysexVerifyError::MessageTooShort {
            actual: wire.len(),
            expected_min: next + 2,
        })?;
        if cmd != PACKET_CMD_DATA {
            return Err(SysexVerifyError::InvalidBankHeader);
        }
        cur = next + 1;
        let (session_id, cur) = read_u16_7bit(body, cur)?;
        let (bank_id, cur) = read_u16_7bit(body, cur)?;
        let (packet_index, cur) = read_u16_7bit(body, cur)?;
        let (total_packets, cur) = read_u16_7bit(body, cur)?;
        let (byte_offset, cur) = read_u32_7bit(body, cur)?;
        let (total_raw_len, cur) = read_u32_7bit(body, cur)?;
        let &algo_code = body.get(cur).ok_or(SysexVerifyError::MessageTooShort {
            actual: wire.len(),
            expected_min: cur + 2,
        })?;
        let algorithm = ChecksumAlgorithm::from_code(algo_code)?;
        let payload_start = cur + 1;
        if payload_start >= body.len() {
            return Err(SysexVerifyError::MessageTooShort {
                actual: wire.len(),
                expected_min: payload_start + 3,
            });
        }
        let checksum_pos = body.len() - 1;
        let encoded_payload = body[payload_start..checksum_pos].to_vec();
        let wire_checksum = body[checksum_pos];
        let actual_checksum = compute_checksum_byte(algorithm, &encoded_payload);
        if wire_checksum != actual_checksum {
            return Err(SysexVerifyError::ChecksumMismatch {
                packet_index,
                expected: wire_checksum,
                actual: actual_checksum,
            });
        }
        if total_packets == 0 || packet_index >= total_packets {
            return Err(SysexVerifyError::InvalidPacketSequence {
                index: packet_index,
                total: total_packets,
            });
        }
        let identity = DeviceIdentity {
            manufacturer_id,
            device_id,
            family_id: 0,
            model_id,
            firmware_revision: 0,
        };
        Ok(Self {
            identity,
            header: PacketHeader {
                session_id,
                bank_id,
                packet_index,
                total_packets,
                byte_offset,
                total_raw_len,
                algorithm,
                expected_checksum: wire_checksum,
            },
            encoded_payload,
            wire_bytes: wire.to_vec(),
        })
    }
}

pub fn packetize_bank(
    bank: &SoundBank,
    session_id: u16,
    config: PacketizationConfig,
) -> Result<Vec<SysexBankPacket>, SysexVerifyError> {
    config.validate()?;
    let raw_payload = bank.to_payload()?;
    let chunks: Vec<&[u8]> = raw_payload.chunks(config.chunk_payload_bytes).collect();
    if chunks.len() > config.max_packets_per_bank {
        return Err(SysexVerifyError::PacketLimitExceeded {
            actual: chunks.len(),
            max: config.max_packets_per_bank,
        });
    }
    let total_packets = u16::try_from(chunks.len())
        .map_err(|_| SysexVerifyError::InternalOverflow(String::from("总包数超出 u16 上限")))?;
    let total_raw_len = u32::try_from(raw_payload.len())
        .map_err(|_| SysexVerifyError::InternalOverflow(String::from("总负载长度超出 u32 上限")))?;
    let mut packets = Vec::with_capacity(chunks.len());
    let mut offset: u32 = 0;
    for (idx, chunk) in chunks.iter().enumerate() {
        let packet_index = u16::try_from(idx).map_err(|_| {
            SysexVerifyError::InternalOverflow(String::from("分包序号超出 u16 上限"))
        })?;
        let encoded = encode_7bit_packed(chunk);
        let header = PacketHeader {
            session_id,
            bank_id: bank.bank_id,
            packet_index,
            total_packets,
            byte_offset: offset,
            total_raw_len,
            algorithm: config.checksum_algorithm,
            expected_checksum: 0,
        };
        let packet = SysexBankPacket::encode(bank.identity, header, encoded)?;
        if packet.wire_bytes.len() > config.max_packet_bytes {
            return Err(SysexVerifyError::UnsafePacketSize {
                packet_bytes: packet.wire_bytes.len(),
                device_max_bytes: config.max_packet_bytes,
            });
        }
        offset = offset
            .checked_add(chunk.len() as u32)
            .ok_or_else(|| SysexVerifyError::InternalOverflow(String::from("字节偏移")))?;
        packets.push(packet);
    }
    Ok(packets)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Idle,
    Receiving,
    Verifying,
    Verified,
    Failed,
    Aborted,
}

impl SessionState {
    pub fn name_zh(&self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Receiving => "接收中",
            Self::Verifying => "校验中",
            Self::Verified => "已验证",
            Self::Failed => "失败",
            Self::Aborted => "已中止",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedBankPayload {
    pub session_id: u16,
    pub bank_id: u16,
    pub raw_bytes: Vec<u8>,
    pub bank: SoundBank,
    pub fingerprint: u64,
    pub total_packets: u16,
    pub retried_packets: u16,
}

#[derive(Debug, Clone)]
pub struct BankReceiveSession {
    pub session_id: u16,
    pub bank_id: u16,
    pub expected_identity: DeviceIdentity,
    pub state: SessionState,
    pub total_packets: u16,
    pub total_raw_len: u32,
    received: BTreeMap<u16, (u32, Vec<u8>)>,
    corrupted_indices: BTreeSet<u16>,
    retry_counts: BTreeMap<u16, u16>,
    pub max_retries_per_packet: u16,
    pub duplicate_count: u32,
    pub checksum_error_count: u32,
}

impl BankReceiveSession {
    pub fn open(
        session_id: u16,
        bank_id: u16,
        expected_identity: DeviceIdentity,
        total_packets: u16,
        total_raw_len: u32,
        max_retries_per_packet: u16,
    ) -> Result<Self, SysexVerifyError> {
        expected_identity.validate()?;
        if total_packets == 0 {
            return Err(SysexVerifyError::InvalidPacketSequence { index: 0, total: 0 });
        }
        Ok(Self {
            session_id,
            bank_id,
            expected_identity,
            state: SessionState::Receiving,
            total_packets,
            total_raw_len,
            received: BTreeMap::new(),
            corrupted_indices: BTreeSet::new(),
            retry_counts: BTreeMap::new(),
            max_retries_per_packet,
            duplicate_count: 0,
            checksum_error_count: 0,
        })
    }

    pub fn ingest_wire_packet(&mut self, wire: &[u8]) -> Result<(), SysexVerifyError> {
        match self.state {
            SessionState::Receiving => {}
            SessionState::Verified => return Err(SysexVerifyError::SessionAlreadyComplete),
            SessionState::Aborted => return Err(SysexVerifyError::SessionAborted),
            _ => return Err(SysexVerifyError::SessionNotOpen),
        }
        let packet = match SysexBankPacket::decode(wire) {
            Ok(p) => p,
            Err(err) => {
                if let SysexVerifyError::ChecksumMismatch { packet_index, .. } = &err {
                    self.checksum_error_count = self.checksum_error_count.saturating_add(1);
                    self.corrupted_indices.insert(*packet_index);
                    let retries = self.retry_counts.entry(*packet_index).or_insert(0);
                    *retries = retries.saturating_add(1);
                    if *retries > self.max_retries_per_packet {
                        self.state = SessionState::Failed;
                        return Err(SysexVerifyError::RetryLimitExceeded {
                            packet_index: *packet_index,
                            retries: *retries,
                            max: self.max_retries_per_packet,
                        });
                    }
                }
                return Err(err);
            }
        };
        if packet.identity.manufacturer_id != self.expected_identity.manufacturer_id {
            return Err(SysexVerifyError::ManufacturerMismatch {
                expected: self.expected_identity.manufacturer_id.label(),
                actual: packet.identity.manufacturer_id.label(),
            });
        }
        if !self
            .expected_identity
            .matches_device_id(packet.identity.device_id)
        {
            return Err(SysexVerifyError::DeviceIdMismatch {
                expected: self.expected_identity.device_id,
                actual: packet.identity.device_id,
            });
        }
        if self.expected_identity.model_id != 0
            && packet.identity.model_id != self.expected_identity.model_id
        {
            return Err(SysexVerifyError::ModelIdMismatch {
                expected: self.expected_identity.model_id,
                actual: packet.identity.model_id,
            });
        }
        if packet.header.total_packets != self.total_packets
            || packet.header.packet_index >= self.total_packets
        {
            return Err(SysexVerifyError::InvalidPacketSequence {
                index: packet.header.packet_index,
                total: packet.header.total_packets,
            });
        }
        if packet.header.total_raw_len != self.total_raw_len {
            return Err(SysexVerifyError::PayloadSizeMismatch {
                expected: self.total_raw_len as usize,
                actual: packet.header.total_raw_len as usize,
            });
        }
        if self.received.contains_key(&packet.header.packet_index) {
            self.duplicate_count = self.duplicate_count.saturating_add(1);
            return Err(SysexVerifyError::DuplicatePacket(
                packet.header.packet_index,
            ));
        }
        let decoded_chunk = decode_7bit_packed(&packet.encoded_payload)?;
        self.corrupted_indices.remove(&packet.header.packet_index);
        self.received.insert(
            packet.header.packet_index,
            (packet.header.byte_offset, decoded_chunk),
        );
        Ok(())
    }

    pub fn missing_packets(&self) -> Vec<u16> {
        let mut missing = Vec::new();
        for idx in 0..self.total_packets {
            if !self.received.contains_key(&idx) {
                missing.push(idx);
            }
        }
        missing
    }

    pub fn retransmit_request_indices(&self) -> Vec<u16> {
        let mut req: BTreeSet<u16> = self.corrupted_indices.clone();
        for idx in self.missing_packets() {
            req.insert(idx);
        }
        req.into_iter().collect()
    }

    pub fn received_count(&self) -> usize {
        self.received.len()
    }

    pub fn total_retries(&self) -> u16 {
        let mut total: u16 = 0;
        for &c in self.retry_counts.values() {
            total = total.saturating_add(c);
        }
        total
    }

    pub fn abort(&mut self) -> Result<(), SysexVerifyError> {
        if self.state == SessionState::Verified {
            return Err(SysexVerifyError::InvalidStateTransition {
                from: String::from(self.state.name_zh()),
                to: String::from(SessionState::Aborted.name_zh()),
            });
        }
        self.state = SessionState::Aborted;
        Ok(())
    }

    pub fn finalize_and_verify(
        &mut self,
        expected_fingerprint: Option<u64>,
    ) -> Result<VerifiedBankPayload, SysexVerifyError> {
        if self.state == SessionState::Aborted {
            return Err(SysexVerifyError::SessionAborted);
        }
        if self.state != SessionState::Receiving {
            return Err(SysexVerifyError::InvalidStateTransition {
                from: String::from(self.state.name_zh()),
                to: String::from(SessionState::Verifying.name_zh()),
            });
        }
        let missing = self.missing_packets();
        if !missing.is_empty() {
            return Err(SysexVerifyError::MissingPackets(missing));
        }
        self.state = SessionState::Verifying;
        let mut raw = vec![0u8; self.total_raw_len as usize];
        let mut covered: usize = 0;
        for (idx, (offset, chunk)) in &self.received {
            let start = *offset as usize;
            let end = start.checked_add(chunk.len()).ok_or_else(|| {
                SysexVerifyError::InternalOverflow(format!("分包 {idx} 偏移越界"))
            })?;
            if end > raw.len() {
                self.state = SessionState::Failed;
                return Err(SysexVerifyError::PayloadSizeMismatch {
                    expected: raw.len(),
                    actual: end,
                });
            }
            raw[start..end].copy_from_slice(chunk);
            covered += chunk.len();
        }
        if covered != raw.len() {
            self.state = SessionState::Failed;
            return Err(SysexVerifyError::PayloadSizeMismatch {
                expected: raw.len(),
                actual: covered,
            });
        }
        let bank = match SoundBank::from_payload(&raw) {
            Ok(b) => b,
            Err(e) => {
                self.state = SessionState::Failed;
                return Err(e);
            }
        };
        let fp = fnv1a64(&raw);
        if let Some(exp) = expected_fingerprint
            && exp != fp
        {
            self.state = SessionState::Failed;
            return Err(SysexVerifyError::RoundTripMismatch {
                expected_fp: exp,
                actual_fp: fp,
                diff_count: 1,
            });
        }
        self.state = SessionState::Verified;
        Ok(VerifiedBankPayload {
            session_id: self.session_id,
            bank_id: self.bank_id,
            raw_bytes: raw,
            bank,
            fingerprint: fp,
            total_packets: self.total_packets,
            retried_packets: self.total_retries(),
        })
    }

    pub fn export_snapshot(&self) -> SessionSnapshot {
        let mut buf = Vec::new();
        buf.extend_from_slice(&SNAPSHOT_MAGIC);
        buf.push(PROTOCOL_VERSION);
        push_u16_le(&mut buf, self.session_id);
        push_u16_le(&mut buf, self.bank_id);
        push_u16_le(&mut buf, self.total_packets);
        push_u32_le(&mut buf, self.total_raw_len);
        push_u16_le(&mut buf, self.received.len() as u16);
        for (&idx, (offset, chunk)) in &self.received {
            push_u16_le(&mut buf, idx);
            push_u32_le(&mut buf, *offset);
            push_u32_le(&mut buf, fnv1a32(chunk));
        }
        push_u32_le(&mut buf, self.duplicate_count);
        push_u32_le(&mut buf, self.checksum_error_count);
        let checksum = fnv1a64(&buf);
        SessionSnapshot {
            bytes: buf,
            checksum,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSnapshot {
    pub bytes: Vec<u8>,
    pub checksum: u64,
}

impl SessionSnapshot {
    pub fn verify_integrity(&self) -> Result<(), SysexVerifyError> {
        if self.bytes.len() < 16 || self.bytes[..4] != SNAPSHOT_MAGIC {
            return Err(SysexVerifyError::SnapshotTampered);
        }
        let actual = fnv1a64(&self.bytes);
        if actual != self.checksum {
            return Err(SysexVerifyError::SnapshotTampered);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceSafetyProfile {
    pub max_rx_buffer_bytes: usize,
    pub min_gap_ms: u32,
    pub max_bandwidth_bps: u32,
    pub allow_overwrite_factory: bool,
    pub require_backup_before_write: bool,
}

impl DeviceSafetyProfile {
    pub fn hardware_safe_default() -> Self {
        Self {
            max_rx_buffer_bytes: 512,
            min_gap_ms: 10,
            max_bandwidth_bps: 3125,
            allow_overwrite_factory: false,
            require_backup_before_write: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeReturnPlan {
    pub bank_id: u16,
    pub total_packets: usize,
    pub total_wire_bytes: usize,
    pub inter_packet_delay_ms: u32,
    pub effective_bandwidth_bps: u32,
    pub estimated_duration_ms: u32,
    pub backup_confirmed: bool,
}

pub fn build_safe_return_plan(
    bank: &SoundBank,
    packets: &[SysexBankPacket],
    profile: DeviceSafetyProfile,
    requested_gap_ms: u32,
    backup_confirmed: bool,
) -> Result<SafeReturnPlan, SysexVerifyError> {
    if bank.write_protected && !profile.allow_overwrite_factory {
        return Err(SysexVerifyError::FactoryWriteProtected(bank.bank_id));
    }
    if profile.require_backup_before_write && !backup_confirmed {
        return Err(SysexVerifyError::BackupRequiredBeforeWrite);
    }
    if requested_gap_ms < profile.min_gap_ms {
        return Err(SysexVerifyError::UnsafeInterPacketDelay {
            actual_ms: requested_gap_ms,
            min_required_ms: profile.min_gap_ms,
        });
    }
    let mut total_wire_bytes: usize = 0;
    let mut max_packet_len: usize = 0;
    for packet in packets {
        let len = packet.wire_bytes.len();
        if len > profile.max_rx_buffer_bytes {
            return Err(SysexVerifyError::UnsafePacketSize {
                packet_bytes: len,
                device_max_bytes: profile.max_rx_buffer_bytes,
            });
        }
        max_packet_len = max_packet_len.max(len);
        total_wire_bytes = total_wire_bytes.saturating_add(len);
    }
    let gap_count = packets.len().saturating_sub(1) as u32;
    let min_midi_wire_ms = ((total_wire_bytes as u64).saturating_mul(1000) / 3125).max(1) as u32;
    let estimated_duration_ms =
        min_midi_wire_ms.saturating_add(gap_count.saturating_mul(requested_gap_ms));
    let effective_bandwidth_bps = ((total_wire_bytes as u64).saturating_mul(1000)
        / u64::from(estimated_duration_ms.max(1))) as u32;
    if effective_bandwidth_bps > profile.max_bandwidth_bps {
        return Err(SysexVerifyError::UnsafeBandwidthRate {
            actual_bps: effective_bandwidth_bps,
            max_allowed_bps: profile.max_bandwidth_bps,
        });
    }
    Ok(SafeReturnPlan {
        bank_id: bank.bank_id,
        total_packets: packets.len(),
        total_wire_bytes,
        inter_packet_delay_ms: requested_gap_ms,
        effective_bandwidth_bps,
        estimated_duration_ms,
        backup_confirmed,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchDiffKind {
    MissingInReadback,
    ExtraInReadback,
    DataChanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchDiffEntry {
    pub patch_index: u16,
    pub kind: PatchDiffKind,
    pub expected_fp: Option<u64>,
    pub actual_fp: Option<u64>,
}

pub fn diff_sound_banks(expected: &SoundBank, actual: &SoundBank) -> Vec<PatchDiffEntry> {
    let mut all_indices: BTreeSet<u16> = BTreeSet::new();
    for &k in expected.patches.keys() {
        all_indices.insert(k);
    }
    for &k in actual.patches.keys() {
        all_indices.insert(k);
    }
    let mut diffs = Vec::new();
    for idx in all_indices {
        match (expected.patches.get(&idx), actual.patches.get(&idx)) {
            (Some(e), None) => diffs.push(PatchDiffEntry {
                patch_index: idx,
                kind: PatchDiffKind::MissingInReadback,
                expected_fp: Some(e.fingerprint()),
                actual_fp: None,
            }),
            (None, Some(a)) => diffs.push(PatchDiffEntry {
                patch_index: idx,
                kind: PatchDiffKind::ExtraInReadback,
                expected_fp: None,
                actual_fp: Some(a.fingerprint()),
            }),
            (Some(e), Some(a)) => {
                let ef = e.fingerprint();
                let af = a.fingerprint();
                if ef != af {
                    diffs.push(PatchDiffEntry {
                        patch_index: idx,
                        kind: PatchDiffKind::DataChanged,
                        expected_fp: Some(ef),
                        actual_fp: Some(af),
                    });
                }
            }
            (None, None) => {}
        }
    }
    diffs
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundTripReceipt {
    pub session_id: u16,
    pub bank_id: u16,
    pub sent_packets: u16,
    pub verified_packets: u16,
    pub retried_packets: u16,
    pub sent_fingerprint: u64,
    pub readback_fingerprint: u64,
    pub rollback_required: bool,
    pub diffs: Vec<PatchDiffEntry>,
}

pub fn verify_round_trip(
    original: &SoundBank,
    readback: &VerifiedBankPayload,
) -> Result<RoundTripReceipt, SysexVerifyError> {
    let sent_fp = original.fingerprint()?;
    let readback_fp = readback.bank.fingerprint()?;
    let diffs = diff_sound_banks(original, &readback.bank);
    let rollback_required = sent_fp != readback_fp || !diffs.is_empty();
    Ok(RoundTripReceipt {
        session_id: readback.session_id,
        bank_id: readback.bank_id,
        sent_packets: readback.total_packets,
        verified_packets: readback.total_packets,
        retried_packets: readback.retried_packets,
        sent_fingerprint: sent_fp,
        readback_fingerprint: readback_fp,
        rollback_required,
        diffs,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibrarianAuditReport {
    pub total_banks: usize,
    pub verified_banks: usize,
    pub failed_banks: usize,
    pub total_packets_checked: usize,
    pub total_checksum_errors: u32,
    pub total_duplicates: u32,
    pub health_score_bps: u16,
    pub summary_zh: String,
}

pub fn audit_librarian_transfers(
    receipts: &[RoundTripReceipt],
    checksum_errors: u32,
    duplicates: u32,
) -> LibrarianAuditReport {
    let total_banks = receipts.len();
    let mut verified_banks = 0usize;
    let mut failed_banks = 0usize;
    let mut total_packets_checked = 0usize;
    for r in receipts {
        total_packets_checked =
            total_packets_checked.saturating_add(usize::from(r.verified_packets));
        if r.rollback_required {
            failed_banks += 1;
        } else {
            verified_banks += 1;
        }
    }
    let health_score_bps = if total_banks == 0 {
        10_000
    } else {
        let base = (verified_banks as u64 * 10_000) / total_banks as u64;
        let penalty = u64::from(checksum_errors.saturating_mul(100))
            .saturating_add(u64::from(duplicates.saturating_mul(25)));
        base.saturating_sub(penalty) as u16
    };
    let summary_zh = format!(
        "共核对 {total_banks} 个音色库（通过 {verified_banks}，需回滚 {failed_banks}），校验分包 {total_packets_checked} 个，校验和错误 {checksum_errors} 次，重复包 {duplicates} 个，健康度 {health_score_bps} bps"
    );
    LibrarianAuditReport {
        total_banks,
        verified_banks,
        failed_banks,
        total_packets_checked,
        total_checksum_errors: checksum_errors,
        total_duplicates: duplicates,
        health_score_bps,
        summary_zh,
    }
}

#[cfg(test)]
mod tests;
