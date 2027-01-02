use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const UNIVERSAL_NON_REALTIME: u8 = 0x7E;
const UNIVERSAL_REALTIME: u8 = 0x7F;
const INQUIRY_SUB_ID_1: u8 = 0x06;
const INQUIRY_REQUEST_SUB_ID_2: u8 = 0x01;
const INQUIRY_REPLY_SUB_ID_2: u8 = 0x02;
const HANDSHAKE_EOF_SUB_ID: u8 = 0x7B;
const HANDSHAKE_WAIT_SUB_ID: u8 = 0x7C;
const HANDSHAKE_CANCEL_SUB_ID: u8 = 0x7D;
const HANDSHAKE_NAK_SUB_ID: u8 = 0x7E;
const HANDSHAKE_ACK_SUB_ID: u8 = 0x7F;
const STANDARD_MIDI_BAUD: u32 = 31_250;
const BITS_PER_SERIAL_BYTE: u64 = 10;
const MAX_DEFAULT_FRAME_BYTES: usize = 65_536;
const MAX_DEFAULT_CHUNK_BYTES: usize = 256;
const MIN_INTER_MESSAGE_GAP_MS: u64 = 1;
const MAX_INTER_MESSAGE_GAP_MS: u64 = 5_000;
const MAX_BANK_SLOTS: usize = 256;
const DEFAULT_RETRY_LIMIT: u32 = 3;
const DEFAULT_ACK_TIMEOUT_MS: u64 = 1_500;
const DEFAULT_PATCH_NAME_MAX_LEN: usize = 32;
const FNV1A_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01B3;
const CRC7_POLY: u8 = 0x09;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysexLibrarianError {
    EmptyFrame,
    MissingStartByte(u8),
    MissingEndByte(u8),
    NonDataByteInPayload(usize, u8),
    FrameTooShort(usize, usize),
    FrameTooLarge(usize, usize),
    NestedStartByte(usize),
    UnexpectedEndByte,
    InvalidManufacturerId(String),
    ManufacturerMismatch(String, String),
    ChecksumMismatch(ChecksumAlgorithm, u8, u8),
    ChecksumPairMismatch([u8; 2], [u8; 2]),
    ChecksumRangeOutOfBounds(usize, usize, usize),
    ChecksumPolicyViolation(String),
    InvalidDeviceId(u8),
    InvalidChannel(u8),
    InvalidPacketNumber(u32),
    SequenceOutOfOrder(u32, u32),
    UnexpectedHandshake(String, String),
    UnsupportedSubId(u8, u8),
    InvalidSevenBitByte(usize, u8),
    InvalidPackedLength(usize, String),
    InvalidNibblizedByte(usize, u8),
    InvalidPatchIndex(u16, u16),
    PatchNameInvalid(String),
    InvalidBaudRate(u32),
    InvalidGapMillis(u64),
    InvalidChunkSize(usize),
    InvalidRange(String),
    PacingBudgetExceeded(String),
    BankFull(u16),
    PatchNotFound(u16),
    DuplicatePatchSlot(u16),
    DuplicatePacketConflict(u32),
    PatchHashMismatch(u16, u64, u64),
    BankCapacityMismatch(u16, u16),
}

impl fmt::Display for SysexLibrarianError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyFrame => write!(f, "系统专有消息帧为空"),
            Self::MissingStartByte(v) => write!(f, "缺少起始字节 0xF0，实际 0x{v:02X}"),
            Self::MissingEndByte(v) => write!(f, "缺少结束字节 0xF7，实际 0x{v:02X}"),
            Self::NonDataByteInPayload(o, b) => write!(f, "偏移 {o} 处非法字节 0x{b:02X}"),
            Self::FrameTooShort(len, min) => write!(f, "帧长度 {len} 小于最小值 {min}"),
            Self::FrameTooLarge(len, max) => write!(f, "帧长度 {len} 超过最大值 {max}"),
            Self::NestedStartByte(o) => write!(f, "偏移 {o} 处检测到嵌套 0xF0"),
            Self::UnexpectedEndByte => write!(f, "帧外检测到意外结束字节 0xF7"),
            Self::InvalidManufacturerId(d) => write!(f, "无效制造商标识：{d}"),
            Self::ManufacturerMismatch(e, a) => write!(f, "制造商不匹配：期望 {e}，实际 {a}"),
            Self::ChecksumMismatch(alg, e, a) => {
                write!(f, "校验和不匹配（{}）：0x{e:02X} != 0x{a:02X}", alg.label())
            }
            Self::ChecksumPairMismatch(e, a) => {
                write!(
                    f,
                    "双字节校验和不匹配：[0x{:02X},0x{:02X}] != [0x{:02X},0x{:02X}]",
                    e[0], e[1], a[0], a[1]
                )
            }
            Self::ChecksumRangeOutOfBounds(s, e, l) => {
                write!(f, "校验和区间 [{s},{e}) 越界（长度 {l}）")
            }
            Self::ChecksumPolicyViolation(d) => write!(f, "校验和策略冲突：{d}"),
            Self::InvalidDeviceId(id) => write!(f, "无效设备编号 0x{id:02X}"),
            Self::InvalidChannel(ch) => write!(f, "无效通道编号 {ch}"),
            Self::InvalidPacketNumber(n) => write!(f, "无效包序号 {n}"),
            Self::SequenceOutOfOrder(e, a) => write!(f, "包序号乱序：期望 {e}，实际 {a}"),
            Self::UnexpectedHandshake(s, k) => write!(f, "握手状态 {s} 不允许接收 {k}"),
            Self::UnsupportedSubId(a, b) => write!(f, "不支持的子标识 0x{a:02X} 0x{b:02X}"),
            Self::InvalidSevenBitByte(o, b) => write!(f, "偏移 {o} 处字节 0x{b:02X} 非七位"),
            Self::InvalidPackedLength(l, d) => write!(f, "编码长度 {l} 无效：{d}"),
            Self::InvalidNibblizedByte(o, b) => write!(f, "偏移 {o} 处半字节 0x{b:02X} 非法"),
            Self::InvalidPatchIndex(s, c) => write!(f, "音色槽位 {s} 超出容量 {c}"),
            Self::PatchNameInvalid(d) => write!(f, "音色名称无效：{d}"),
            Self::InvalidBaudRate(r) => write!(f, "无效波特率 {r}"),
            Self::InvalidGapMillis(g) => write!(f, "无效包间隔 {g} 毫秒"),
            Self::InvalidChunkSize(c) => write!(f, "无效分包大小 {c}"),
            Self::InvalidRange(d) => write!(f, "无效范围：{d}"),
            Self::PacingBudgetExceeded(d) => write!(f, "超出限速预算：{d}"),
            Self::BankFull(c) => write!(f, "音色库已满（容量 {c}）"),
            Self::PatchNotFound(s) => write!(f, "音色槽位 {s} 不存在"),
            Self::DuplicatePatchSlot(s) => write!(f, "音色槽位 {s} 重复"),
            Self::DuplicatePacketConflict(n) => write!(f, "分包 {n} 内容冲突"),
            Self::PatchHashMismatch(s, e, a) => {
                write!(f, "槽位 {s} 摘要不匹配：0x{e:016X} != 0x{a:016X}")
            }
            Self::BankCapacityMismatch(e, a) => write!(f, "音色库容量不一致：{e} != {a}"),
        }
    }
}

impl Error for SysexLibrarianError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ManufacturerId {
    OneByte(u8),
    ThreeByte([u8; 3]),
    UniversalNonRealTime,
    UniversalRealTime,
}

impl ManufacturerId {
    pub fn from_one_byte(id: u8) -> Result<Self, SysexLibrarianError> {
        if id == 0x00 || id >= 0x80 {
            return Err(SysexLibrarianError::InvalidManufacturerId(format!(
                "单字节标识 0x{id:02X} 非法"
            )));
        }
        Ok(match id {
            UNIVERSAL_NON_REALTIME => Self::UniversalNonRealTime,
            UNIVERSAL_REALTIME => Self::UniversalRealTime,
            other => Self::OneByte(other),
        })
    }

    pub fn from_three_bytes(bytes: [u8; 3]) -> Result<Self, SysexLibrarianError> {
        if bytes[0] != 0x00 || bytes[1] >= 0x80 || bytes[2] >= 0x80 || (bytes[1] | bytes[2]) == 0 {
            return Err(SysexLibrarianError::InvalidManufacturerId(String::from(
                "三字节扩展制造商标识非法",
            )));
        }
        Ok(Self::ThreeByte(bytes))
    }

    pub fn parse(bytes: &[u8]) -> Result<(Self, usize), SysexLibrarianError> {
        let Some(&first) = bytes.first() else {
            return Err(SysexLibrarianError::InvalidManufacturerId(String::from(
                "字节序列为空",
            )));
        };
        if first == 0x00 {
            if bytes.len() < 3 {
                return Err(SysexLibrarianError::InvalidManufacturerId(String::from(
                    "扩展标识长度不足",
                )));
            }
            return Ok((Self::from_three_bytes([bytes[0], bytes[1], bytes[2]])?, 3));
        }
        Ok((Self::from_one_byte(first)?, 1))
    }

    pub fn encode(self) -> Vec<u8> {
        match self {
            Self::OneByte(id) => vec![id],
            Self::ThreeByte(b) => b.to_vec(),
            Self::UniversalNonRealTime => vec![UNIVERSAL_NON_REALTIME],
            Self::UniversalRealTime => vec![UNIVERSAL_REALTIME],
        }
    }

    pub fn encoded_len(self) -> usize {
        if matches!(self, Self::ThreeByte(_)) {
            3
        } else {
            1
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::OneByte(0x01) => String::from("Sequential"),
            Self::OneByte(0x04) => String::from("Moog"),
            Self::OneByte(0x41) => String::from("Roland"),
            Self::OneByte(0x42) => String::from("Korg"),
            Self::OneByte(0x43) => String::from("Yamaha"),
            Self::OneByte(id) => format!("制造商-0x{id:02X}"),
            Self::ThreeByte(b) => {
                format!("扩展制造商-0x{:02X}-0x{:02X}-0x{:02X}", b[0], b[1], b[2])
            }
            Self::UniversalNonRealTime => String::from("通用非实时"),
            Self::UniversalRealTime => String::from("通用实时"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChecksumAlgorithm {
    None,
    RolandSevenBit,
    YamahaTwosComplement,
    XorSevenBit,
    SumMod128,
    KorgMod128Complement,
    AdditiveCrc7,
    Fletcher7,
}

impl ChecksumAlgorithm {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "无校验",
            Self::RolandSevenBit => "Roland七位补码",
            Self::YamahaTwosComplement => "Yamaha二进制补码",
            Self::XorSevenBit => "七位异或",
            Self::SumMod128 => "累加模128",
            Self::KorgMod128Complement => "Korg模128反码",
            Self::AdditiveCrc7 => "七位循环冗余",
            Self::Fletcher7 => "Fletcher七位双累加",
        }
    }

    pub fn checksum_byte_len(self) -> usize {
        match self {
            Self::None => 0,
            Self::Fletcher7 => 2,
            _ => 1,
        }
    }

    pub fn is_pair(self) -> bool {
        matches!(self, Self::Fletcher7)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChecksumRange {
    pub start_offset: usize,
    pub tail_exclude: usize,
}

impl ChecksumRange {
    pub fn full() -> Self {
        Self {
            start_offset: 0,
            tail_exclude: 0,
        }
    }

    pub fn slice<'a>(&self, payload: &'a [u8]) -> Result<&'a [u8], SysexLibrarianError> {
        let len = payload.len();
        let end = len.checked_sub(self.tail_exclude).ok_or(
            SysexLibrarianError::ChecksumRangeOutOfBounds(self.start_offset, 0, len),
        )?;
        if self.start_offset > len || end < self.start_offset {
            return Err(SysexLibrarianError::ChecksumRangeOutOfBounds(
                self.start_offset,
                end,
                len,
            ));
        }
        Ok(&payload[self.start_offset..end])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChecksumSpec {
    pub algorithm: ChecksumAlgorithm,
    pub range: ChecksumRange,
}

impl ChecksumSpec {
    pub fn new(algorithm: ChecksumAlgorithm, range: ChecksumRange) -> Self {
        Self { algorithm, range }
    }

    pub fn compute_bytes(&self, payload: &[u8]) -> Result<Vec<u8>, SysexLibrarianError> {
        let slice = self.range.slice(payload)?;
        match self.algorithm {
            ChecksumAlgorithm::None => Ok(Vec::new()),
            ChecksumAlgorithm::Fletcher7 => Ok(compute_fletcher7_pair(slice).to_vec()),
            alg => Ok(vec![compute_checksum(alg, slice)]),
        }
    }

    pub fn verify_bytes(&self, payload: &[u8], expected: &[u8]) -> Result<(), SysexLibrarianError> {
        let slice = self.range.slice(payload)?;
        match self.algorithm {
            ChecksumAlgorithm::None if expected.is_empty() => Ok(()),
            ChecksumAlgorithm::None => Err(SysexLibrarianError::ChecksumPolicyViolation(
                String::from("无校验策略不应附带校验字节"),
            )),
            ChecksumAlgorithm::Fletcher7 if expected.len() == 2 => {
                verify_fletcher7_pair(slice, [expected[0], expected[1]])
            }
            ChecksumAlgorithm::Fletcher7 => Err(SysexLibrarianError::ChecksumPolicyViolation(
                String::from("双字节校验策略期望 2 字节"),
            )),
            alg if expected.len() == 1 => verify_checksum(alg, slice, expected[0]),
            _ => Err(SysexLibrarianError::ChecksumPolicyViolation(String::from(
                "单字节校验策略期望 1 字节",
            ))),
        }
    }
}

pub fn compute_checksum(algorithm: ChecksumAlgorithm, data: &[u8]) -> u8 {
    match algorithm {
        ChecksumAlgorithm::None => 0,
        ChecksumAlgorithm::RolandSevenBit => {
            let sum: u32 = data.iter().map(|&b| u32::from(b)).sum();
            ((128 - (sum % 128)) % 128) as u8
        }
        ChecksumAlgorithm::YamahaTwosComplement => {
            let sum = data.iter().fold(0u8, |a, &b| a.wrapping_add(b));
            0u8.wrapping_sub(sum & 0x7F) & 0x7F
        }
        ChecksumAlgorithm::XorSevenBit => data.iter().fold(0u8, |a, &b| a ^ b) & 0x7F,
        ChecksumAlgorithm::SumMod128 => data.iter().fold(0u8, |a, &b| a.wrapping_add(b)) & 0x7F,
        ChecksumAlgorithm::KorgMod128Complement => {
            (data.iter().fold(0u8, |a, &b| a.wrapping_add(b)) & 0x7F) ^ 0x7F
        }
        ChecksumAlgorithm::AdditiveCrc7 => compute_crc7(data),
        ChecksumAlgorithm::Fletcher7 => {
            let p = compute_fletcher7_pair(data);
            (p[0] ^ p[1]) & 0x7F
        }
    }
}

pub fn compute_crc7(data: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &byte in data {
        crc ^= byte;
        for _ in 0..8 {
            if (crc & 0x80) != 0 {
                crc ^= CRC7_POLY << 1;
            }
            crc <<= 1;
        }
    }
    (crc >> 1) & 0x7F
}

pub fn compute_fletcher7_pair(data: &[u8]) -> [u8; 2] {
    let (mut s1, mut s2) = (0u32, 0u32);
    for &byte in data {
        s1 = (s1 + u32::from(byte)) % 127;
        s2 = (s2 + s1) % 127;
    }
    [(s1 & 0x7F) as u8, (s2 & 0x7F) as u8]
}

pub fn verify_checksum(
    alg: ChecksumAlgorithm,
    data: &[u8],
    expected: u8,
) -> Result<(), SysexLibrarianError> {
    if expected >= 0x80 && alg != ChecksumAlgorithm::None {
        return Err(SysexLibrarianError::InvalidSevenBitByte(
            data.len(),
            expected,
        ));
    }
    let actual = compute_checksum(alg, data);
    if actual != expected {
        return Err(SysexLibrarianError::ChecksumMismatch(alg, expected, actual));
    }
    Ok(())
}

pub fn verify_fletcher7_pair(data: &[u8], expected: [u8; 2]) -> Result<(), SysexLibrarianError> {
    if expected[0] >= 0x80 || expected[1] >= 0x80 {
        return Err(SysexLibrarianError::ChecksumPolicyViolation(String::from(
            "双字节校验和必须小于 0x80",
        )));
    }
    let actual = compute_fletcher7_pair(data);
    if actual != expected {
        return Err(SysexLibrarianError::ChecksumPairMismatch(expected, actual));
    }
    Ok(())
}

pub fn fnv1a_64(data: &[u8]) -> u64 {
    data.iter().fold(FNV1A_OFFSET_BASIS, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(FNV1A_PRIME)
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SevenBitPacking {
    RawSevenBit,
    MidiPack7to8,
    NibbleHighLow,
    NibbleLowHigh,
}

impl SevenBitPacking {
    pub fn label(self) -> &'static str {
        match self {
            Self::RawSevenBit => "原始七位直传",
            Self::MidiPack7to8 => "标准七转八位封包",
            Self::NibbleHighLow => "半字节高低序",
            Self::NibbleLowHigh => "半字节低高序",
        }
    }

    pub fn encoded_len(self, raw_len: usize) -> usize {
        match self {
            Self::RawSevenBit => raw_len,
            Self::MidiPack7to8 if raw_len == 0 => 0,
            Self::MidiPack7to8 => {
                (raw_len / 7) * 8 + if raw_len % 7 == 0 { 0 } else { raw_len % 7 + 1 }
            }
            Self::NibbleHighLow | Self::NibbleLowHigh => raw_len.saturating_mul(2),
        }
    }

    pub fn encode(self, raw: &[u8]) -> Result<Vec<u8>, SysexLibrarianError> {
        match self {
            Self::RawSevenBit => {
                validate_seven_bit(raw)?;
                Ok(raw.to_vec())
            }
            Self::MidiPack7to8 => Ok(encode_midi_pack_7to8(raw)),
            Self::NibbleHighLow => Ok(encode_nibbles(raw, true)),
            Self::NibbleLowHigh => Ok(encode_nibbles(raw, false)),
        }
    }

    pub fn decode(self, packed: &[u8]) -> Result<Vec<u8>, SysexLibrarianError> {
        match self {
            Self::RawSevenBit => {
                validate_seven_bit(packed)?;
                Ok(packed.to_vec())
            }
            Self::MidiPack7to8 => decode_midi_pack_7to8(packed),
            Self::NibbleHighLow => decode_nibbles(packed, true),
            Self::NibbleLowHigh => decode_nibbles(packed, false),
        }
    }
}

pub fn validate_seven_bit(data: &[u8]) -> Result<(), SysexLibrarianError> {
    for (o, &b) in data.iter().enumerate() {
        if b >= 0x80 {
            return Err(SysexLibrarianError::InvalidSevenBitByte(o, b));
        }
    }
    Ok(())
}

pub fn clamp_seven_bit(data: &[u8]) -> Vec<u8> {
    data.iter().map(|&b| b & 0x7F).collect()
}

pub fn encode_midi_pack_7to8(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(SevenBitPacking::MidiPack7to8.encoded_len(raw.len()));
    for group in raw.chunks(7) {
        let (mut msb, mut payload) = (0u8, [0u8; 7]);
        for (i, &b) in group.iter().enumerate() {
            if (b & 0x80) != 0 {
                msb |= 1u8 << (6 - i);
            }
            payload[i] = b & 0x7F;
        }
        out.push(msb);
        out.extend_from_slice(&payload[..group.len()]);
    }
    out
}

pub fn decode_midi_pack_7to8(packed: &[u8]) -> Result<Vec<u8>, SysexLibrarianError> {
    validate_seven_bit(packed)?;
    if packed.len() % 8 == 1 {
        return Err(SysexLibrarianError::InvalidPackedLength(
            packed.len(),
            String::from("末尾存在孤立高位头字节"),
        ));
    }
    let mut out = Vec::with_capacity((packed.len() / 8 + 1) * 7);
    for group in packed.chunks(8) {
        for (i, &low) in group[1..].iter().enumerate() {
            out.push(
                (if (group[0] & (1u8 << (6 - i))) != 0 {
                    0x80
                } else {
                    0
                }) | low,
            );
        }
    }
    Ok(out)
}

pub fn encode_nibbles(raw: &[u8], high_first: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len().saturating_mul(2));
    for &b in raw {
        let (hi, lo) = ((b >> 4) & 0x0F, b & 0x0F);
        out.extend_from_slice(&if high_first { [hi, lo] } else { [lo, hi] });
    }
    out
}

pub fn decode_nibbles(packed: &[u8], high_first: bool) -> Result<Vec<u8>, SysexLibrarianError> {
    if !packed.len().is_multiple_of(2) {
        return Err(SysexLibrarianError::InvalidPackedLength(
            packed.len(),
            String::from("半字节长度必须为偶数"),
        ));
    }
    let mut out = Vec::with_capacity(packed.len() / 2);
    for (idx, pair) in packed.chunks(2).enumerate() {
        for (j, &val) in pair.iter().enumerate() {
            if val > 0x0F {
                return Err(SysexLibrarianError::InvalidNibblizedByte(idx * 2 + j, val));
            }
        }
        out.push(if high_first {
            (pair[0] << 4) | pair[1]
        } else {
            (pair[1] << 4) | pair[0]
        });
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysexFrame {
    pub manufacturer: ManufacturerId,
    pub body: Vec<u8>,
}

impl SysexFrame {
    pub fn new(manufacturer: ManufacturerId, body: Vec<u8>) -> Result<Self, SysexLibrarianError> {
        validate_seven_bit(&body)?;
        Ok(Self { manufacturer, body })
    }

    pub fn parse(raw: &[u8], max_frame_bytes: usize) -> Result<Self, SysexLibrarianError> {
        if raw.is_empty() {
            return Err(SysexLibrarianError::EmptyFrame);
        }
        if raw.len() > max_frame_bytes {
            return Err(SysexLibrarianError::FrameTooLarge(
                raw.len(),
                max_frame_bytes,
            ));
        }
        if raw[0] != SYSEX_START {
            return Err(SysexLibrarianError::MissingStartByte(raw[0]));
        }
        let last = raw[raw.len() - 1];
        if last != SYSEX_END {
            return Err(SysexLibrarianError::MissingEndByte(last));
        }
        if raw.len() < 3 {
            return Err(SysexLibrarianError::FrameTooShort(raw.len(), 3));
        }
        let inner = &raw[1..raw.len() - 1];
        for (i, &b) in inner.iter().enumerate() {
            if b == SYSEX_START {
                return Err(SysexLibrarianError::NestedStartByte(i + 1));
            }
            if b >= 0x80 {
                return Err(SysexLibrarianError::NonDataByteInPayload(i + 1, b));
            }
        }
        let (manufacturer, consumed) = ManufacturerId::parse(inner)?;
        Ok(Self {
            manufacturer,
            body: inner[consumed..].to_vec(),
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, SysexLibrarianError> {
        validate_seven_bit(&self.body)?;
        let mfr = self.manufacturer.encode();
        let mut out = Vec::with_capacity(2 + mfr.len() + self.body.len());
        out.push(SYSEX_START);
        out.extend_from_slice(&mfr);
        out.extend_from_slice(&self.body);
        out.push(SYSEX_END);
        Ok(out)
    }

    pub fn wire_len(&self) -> usize {
        2 + self.manufacturer.encoded_len() + self.body.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysexDecoderState {
    Idle,
    Capturing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SysexDecoderStats {
    pub frames_completed: u64,
    pub realtime_bytes_skipped: u64,
    pub protocol_errors: u64,
    pub bytes_consumed: u64,
    pub peak_frame_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysexStreamDecoder {
    state: SysexDecoderState,
    buffer: Vec<u8>,
    max_frame_bytes: usize,
    stats: SysexDecoderStats,
}

impl SysexStreamDecoder {
    pub fn new(max_frame_bytes: usize) -> Self {
        Self {
            state: SysexDecoderState::Idle,
            buffer: Vec::new(),
            max_frame_bytes: if max_frame_bytes == 0 {
                MAX_DEFAULT_FRAME_BYTES
            } else {
                max_frame_bytes
            },
            stats: SysexDecoderStats::default(),
        }
    }

    pub fn state(&self) -> SysexDecoderState {
        self.state
    }

    pub fn stats(&self) -> SysexDecoderStats {
        self.stats
    }

    pub fn reset(&mut self) {
        self.state = SysexDecoderState::Idle;
        self.buffer.clear();
    }

    pub fn push_byte(&mut self, byte: u8) -> Result<Option<SysexFrame>, SysexLibrarianError> {
        self.stats.bytes_consumed = self.stats.bytes_consumed.saturating_add(1);
        if byte >= 0xF8 {
            self.stats.realtime_bytes_skipped = self.stats.realtime_bytes_skipped.saturating_add(1);
            return Ok(None);
        }
        match self.state {
            SysexDecoderState::Idle if byte == SYSEX_START => {
                self.buffer.clear();
                self.buffer.push(SYSEX_START);
                self.state = SysexDecoderState::Capturing;
                Ok(None)
            }
            SysexDecoderState::Idle if byte == SYSEX_END => {
                self.stats.protocol_errors += 1;
                Err(SysexLibrarianError::UnexpectedEndByte)
            }
            SysexDecoderState::Idle => Ok(None),
            SysexDecoderState::Capturing if byte == SYSEX_START => {
                let offset = self.buffer.len();
                self.buffer.clear();
                self.buffer.push(SYSEX_START);
                self.stats.protocol_errors += 1;
                Err(SysexLibrarianError::NestedStartByte(offset))
            }
            SysexDecoderState::Capturing if byte == SYSEX_END => {
                self.buffer.push(SYSEX_END);
                self.stats.peak_frame_bytes = self.stats.peak_frame_bytes.max(self.buffer.len());
                let parsed = SysexFrame::parse(&self.buffer, self.max_frame_bytes);
                self.reset();
                match parsed {
                    Ok(frame) => {
                        self.stats.frames_completed += 1;
                        Ok(Some(frame))
                    }
                    Err(err) => {
                        self.stats.protocol_errors += 1;
                        Err(err)
                    }
                }
            }
            SysexDecoderState::Capturing if byte >= 0x80 => {
                let offset = self.buffer.len();
                self.reset();
                self.stats.protocol_errors += 1;
                Err(SysexLibrarianError::NonDataByteInPayload(offset, byte))
            }
            SysexDecoderState::Capturing if self.buffer.len() + 1 >= self.max_frame_bytes => {
                let len = self.buffer.len() + 1;
                self.reset();
                self.stats.protocol_errors += 1;
                Err(SysexLibrarianError::FrameTooLarge(
                    len,
                    self.max_frame_bytes,
                ))
            }
            SysexDecoderState::Capturing => {
                self.buffer.push(byte);
                Ok(None)
            }
        }
    }

    pub fn push_slice(&mut self, bytes: &[u8]) -> (Vec<SysexFrame>, Vec<SysexLibrarianError>) {
        let (mut frames, mut errors) = (Vec::new(), Vec::new());
        for &byte in bytes {
            match self.push_byte(byte) {
                Ok(Some(frame)) => frames.push(frame),
                Ok(None) => {}
                Err(err) => errors.push(err),
            }
        }
        (frames, errors)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniversalIdentityReply {
    pub device_id: u8,
    pub manufacturer: ManufacturerId,
    pub family_code: u16,
    pub model_code: u16,
    pub firmware_version: [u8; 4],
}

impl UniversalIdentityReply {
    pub fn build_inquiry_request(device_id: u8) -> Result<SysexFrame, SysexLibrarianError> {
        validate_device_id(device_id)?;
        SysexFrame::new(
            ManufacturerId::UniversalNonRealTime,
            vec![device_id, INQUIRY_SUB_ID_1, INQUIRY_REQUEST_SUB_ID_2],
        )
    }

    pub fn to_frame(&self) -> Result<SysexFrame, SysexLibrarianError> {
        validate_device_id(self.device_id)?;
        validate_seven_bit(&self.firmware_version)?;
        let mut body = vec![self.device_id, INQUIRY_SUB_ID_1, INQUIRY_REPLY_SUB_ID_2];
        body.extend_from_slice(&self.manufacturer.encode());
        body.extend_from_slice(&[
            (self.family_code & 0x7F) as u8,
            ((self.family_code >> 7) & 0x7F) as u8,
            (self.model_code & 0x7F) as u8,
            ((self.model_code >> 7) & 0x7F) as u8,
        ]);
        body.extend_from_slice(&self.firmware_version);
        SysexFrame::new(ManufacturerId::UniversalNonRealTime, body)
    }

    pub fn parse_frame(frame: &SysexFrame) -> Result<Self, SysexLibrarianError> {
        if frame.manufacturer != ManufacturerId::UniversalNonRealTime {
            return Err(SysexLibrarianError::ManufacturerMismatch(
                ManufacturerId::UniversalNonRealTime.label(),
                frame.manufacturer.label(),
            ));
        }
        if frame.body.len() < 12 {
            return Err(SysexLibrarianError::FrameTooShort(frame.body.len(), 12));
        }
        validate_device_id(frame.body[0])?;
        if frame.body[1] != INQUIRY_SUB_ID_1 || frame.body[2] != INQUIRY_REPLY_SUB_ID_2 {
            return Err(SysexLibrarianError::UnsupportedSubId(
                frame.body[1],
                frame.body[2],
            ));
        }
        let (manufacturer, consumed) = ManufacturerId::parse(&frame.body[3..])?;
        let r = &frame.body[3 + consumed..];
        if r.len() < 8 {
            return Err(SysexLibrarianError::FrameTooShort(r.len(), 8));
        }
        Ok(Self {
            device_id: frame.body[0],
            manufacturer,
            family_code: u16::from(r[0]) | (u16::from(r[1]) << 7),
            model_code: u16::from(r[2]) | (u16::from(r[3]) << 7),
            firmware_version: [r[4], r[5], r[6], r[7]],
        })
    }

    pub fn firmware_label(&self) -> String {
        let v = self.firmware_version;
        format!("{}.{}.{}.{}", v[0], v[1], v[2], v[3])
    }
}

pub fn validate_device_id(id: u8) -> Result<(), SysexLibrarianError> {
    if id >= 0x80 {
        return Err(SysexLibrarianError::InvalidDeviceId(id));
    }
    Ok(())
}

pub fn validate_channel(ch: u8) -> Result<(), SysexLibrarianError> {
    if ch > 15 {
        return Err(SysexLibrarianError::InvalidChannel(ch));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandshakeKind {
    Ack,
    Nak,
    Cancel,
    Wait,
    Eof,
}

impl HandshakeKind {
    pub fn sub_id(self) -> u8 {
        match self {
            Self::Ack => HANDSHAKE_ACK_SUB_ID,
            Self::Nak => HANDSHAKE_NAK_SUB_ID,
            Self::Cancel => HANDSHAKE_CANCEL_SUB_ID,
            Self::Wait => HANDSHAKE_WAIT_SUB_ID,
            Self::Eof => HANDSHAKE_EOF_SUB_ID,
        }
    }

    pub fn from_sub_id(id: u8) -> Option<Self> {
        match id {
            HANDSHAKE_ACK_SUB_ID => Some(Self::Ack),
            HANDSHAKE_NAK_SUB_ID => Some(Self::Nak),
            HANDSHAKE_CANCEL_SUB_ID => Some(Self::Cancel),
            HANDSHAKE_WAIT_SUB_ID => Some(Self::Wait),
            HANDSHAKE_EOF_SUB_ID => Some(Self::Eof),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ack => "确认",
            Self::Nak => "否定重传",
            Self::Cancel => "取消",
            Self::Wait => "等待",
            Self::Eof => "结束",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandshakePacket {
    pub device_id: u8,
    pub kind: HandshakeKind,
    pub packet_number: u8,
}

impl HandshakePacket {
    pub fn new(
        device_id: u8,
        kind: HandshakeKind,
        packet_number: u8,
    ) -> Result<Self, SysexLibrarianError> {
        validate_device_id(device_id)?;
        if packet_number >= 0x80 {
            return Err(SysexLibrarianError::InvalidPacketNumber(u32::from(
                packet_number,
            )));
        }
        Ok(Self {
            device_id,
            kind,
            packet_number,
        })
    }

    pub fn to_frame(&self) -> Result<SysexFrame, SysexLibrarianError> {
        SysexFrame::new(
            ManufacturerId::UniversalNonRealTime,
            vec![self.device_id, self.kind.sub_id(), self.packet_number],
        )
    }

    pub fn parse_frame(frame: &SysexFrame) -> Result<Self, SysexLibrarianError> {
        if frame.manufacturer != ManufacturerId::UniversalNonRealTime {
            return Err(SysexLibrarianError::ManufacturerMismatch(
                ManufacturerId::UniversalNonRealTime.label(),
                frame.manufacturer.label(),
            ));
        }
        if frame.body.len() != 3 {
            return Err(SysexLibrarianError::FrameTooShort(frame.body.len(), 3));
        }
        let kind = HandshakeKind::from_sub_id(frame.body[1]).ok_or(
            SysexLibrarianError::UnsupportedSubId(frame.body[1], frame.body[2]),
        )?;
        Self::new(frame.body[0], kind, frame.body[2])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandshakeState {
    Idle,
    AwaitingIdentity,
    ReadyForDump,
    Transferring,
    WaitingRemote,
    Completed,
    Aborted,
    TimedOut,
}

impl HandshakeState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::AwaitingIdentity => "等待身份响应",
            Self::ReadyForDump => "就绪",
            Self::Transferring => "传输中",
            Self::WaitingRemote => "等待远端",
            Self::Completed => "已完成",
            Self::Aborted => "已中止",
            Self::TimedOut => "已超时",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandshakeStateMachine {
    state: HandshakeState,
    last_packet_number: u32,
    wait_count: u32,
    nak_count: u32,
}

impl HandshakeStateMachine {
    pub fn new() -> Self {
        Self {
            state: HandshakeState::Idle,
            last_packet_number: 0,
            wait_count: 0,
            nak_count: 0,
        }
    }

    pub fn state(&self) -> HandshakeState {
        self.state
    }

    pub fn wait_count(&self) -> u32 {
        self.wait_count
    }

    pub fn nak_count(&self) -> u32 {
        self.nak_count
    }

    pub fn last_packet_number(&self) -> u32 {
        self.last_packet_number
    }

    pub fn begin_inquiry(&mut self) {
        *self = Self::new();
        self.state = HandshakeState::AwaitingIdentity;
    }

    pub fn accept_identity(&mut self) -> Result<(), SysexLibrarianError> {
        if self.state != HandshakeState::AwaitingIdentity {
            return Err(SysexLibrarianError::UnexpectedHandshake(
                String::from(self.state.label()),
                String::from("身份应答"),
            ));
        }
        self.state = HandshakeState::ReadyForDump;
        Ok(())
    }

    pub fn begin_transfer(&mut self) -> Result<(), SysexLibrarianError> {
        if !matches!(
            self.state,
            HandshakeState::ReadyForDump | HandshakeState::Idle
        ) {
            return Err(SysexLibrarianError::UnexpectedHandshake(
                String::from(self.state.label()),
                String::from("开始转储"),
            ));
        }
        *self = Self::new();
        self.state = HandshakeState::Transferring;
        Ok(())
    }

    pub fn on_packet(&mut self, pkt: HandshakePacket) -> Result<(), SysexLibrarianError> {
        match (self.state, pkt.kind) {
            (HandshakeState::Transferring | HandshakeState::WaitingRemote, HandshakeKind::Ack) => {
                self.state = HandshakeState::Transferring;
                self.last_packet_number = u32::from(pkt.packet_number);
                Ok(())
            }
            (HandshakeState::Transferring | HandshakeState::WaitingRemote, HandshakeKind::Nak) => {
                self.state = HandshakeState::Transferring;
                self.nak_count += 1;
                Ok(())
            }
            (HandshakeState::Transferring | HandshakeState::WaitingRemote, HandshakeKind::Wait) => {
                self.state = HandshakeState::WaitingRemote;
                self.wait_count += 1;
                Ok(())
            }
            (HandshakeState::Transferring | HandshakeState::WaitingRemote, HandshakeKind::Eof) => {
                self.state = HandshakeState::Completed;
                self.last_packet_number = u32::from(pkt.packet_number);
                Ok(())
            }
            (
                HandshakeState::Transferring
                | HandshakeState::WaitingRemote
                | HandshakeState::AwaitingIdentity
                | HandshakeState::ReadyForDump,
                HandshakeKind::Cancel,
            ) => {
                self.state = HandshakeState::Aborted;
                Ok(())
            }
            (st, kind) => Err(SysexLibrarianError::UnexpectedHandshake(
                String::from(st.label()),
                String::from(kind.label()),
            )),
        }
    }

    pub fn mark_timeout(&mut self) {
        self.state = HandshakeState::TimedOut;
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

impl Default for HandshakeStateMachine {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SynthProfile {
    pub name: String,
    pub manufacturer: ManufacturerId,
    pub checksum: ChecksumSpec,
    pub packing: SevenBitPacking,
    pub default_chunk_bytes: usize,
    pub min_gap_ms: u64,
    pub max_frame_bytes: usize,
    pub supports_handshake: bool,
}

impl SynthProfile {
    pub fn validate(&self) -> Result<(), SysexLibrarianError> {
        if self.default_chunk_bytes == 0 || self.default_chunk_bytes > MAX_DEFAULT_CHUNK_BYTES {
            return Err(SysexLibrarianError::InvalidChunkSize(
                self.default_chunk_bytes,
            ));
        }
        if self.min_gap_ms < MIN_INTER_MESSAGE_GAP_MS || self.min_gap_ms > MAX_INTER_MESSAGE_GAP_MS
        {
            return Err(SysexLibrarianError::InvalidGapMillis(self.min_gap_ms));
        }
        if self.max_frame_bytes < 16 {
            return Err(SysexLibrarianError::FrameTooShort(self.max_frame_bytes, 16));
        }
        Ok(())
    }

    pub fn is_compatible_with(&self, reply: &UniversalIdentityReply) -> bool {
        self.manufacturer == reply.manufacturer
    }
}

fn make_profile(
    name: &str,
    mfr: ManufacturerId,
    alg: ChecksumAlgorithm,
    packing: SevenBitPacking,
    chunk: usize,
    gap_ms: u64,
    max_frame: usize,
    hs: bool,
) -> SynthProfile {
    SynthProfile {
        name: String::from(name),
        manufacturer: mfr,
        checksum: ChecksumSpec::new(alg, ChecksumRange::full()),
        packing,
        default_chunk_bytes: chunk,
        min_gap_ms: gap_ms,
        max_frame_bytes: max_frame,
        supports_handshake: hs,
    }
}

pub fn roland_classic_profile() -> SynthProfile {
    make_profile(
        "Roland 经典合成器",
        ManufacturerId::OneByte(0x41),
        ChecksumAlgorithm::RolandSevenBit,
        SevenBitPacking::RawSevenBit,
        128,
        20,
        16_384,
        false,
    )
}

pub fn yamaha_fm_profile() -> SynthProfile {
    make_profile(
        "Yamaha FM 合成器",
        ManufacturerId::OneByte(0x43),
        ChecksumAlgorithm::YamahaTwosComplement,
        SevenBitPacking::RawSevenBit,
        128,
        30,
        16_384,
        true,
    )
}

pub fn korg_poly_profile() -> SynthProfile {
    make_profile(
        "Korg 复音合成器",
        ManufacturerId::OneByte(0x42),
        ChecksumAlgorithm::SumMod128,
        SevenBitPacking::MidiPack7to8,
        192,
        25,
        32_768,
        true,
    )
}

pub fn sequential_analog_profile() -> SynthProfile {
    make_profile(
        "Sequential 模拟合成器",
        ManufacturerId::OneByte(0x01),
        ChecksumAlgorithm::XorSevenBit,
        SevenBitPacking::MidiPack7to8,
        256,
        15,
        32_768,
        true,
    )
}

pub fn moog_mono_profile() -> SynthProfile {
    make_profile(
        "Moog 单音合成器",
        ManufacturerId::OneByte(0x04),
        ChecksumAlgorithm::AdditiveCrc7,
        SevenBitPacking::NibbleHighLow,
        160,
        18,
        32_768,
        true,
    )
}

pub fn extended_mma_profile(mfr: [u8; 3]) -> Result<SynthProfile, SysexLibrarianError> {
    Ok(make_profile(
        "扩展 MMA 合成器",
        ManufacturerId::from_three_bytes(mfr)?,
        ChecksumAlgorithm::Fletcher7,
        SevenBitPacking::MidiPack7to8,
        192,
        20,
        MAX_DEFAULT_FRAME_BYTES,
        true,
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryBackoff {
    Fixed(u64),
    Linear(u64, u64),
    Exponential(u64, u64),
}

impl RetryBackoff {
    pub fn delay_ms(self, attempt: u32) -> u64 {
        match self {
            Self::Fixed(base) => base,
            Self::Linear(base, step) => {
                base.saturating_add(step.saturating_mul(u64::from(attempt)))
            }
            Self::Exponential(base, max) => base.saturating_mul(1u64 << attempt.min(16)).min(max),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacingPolicy {
    pub baud_rate: u32,
    pub chunk_bytes: usize,
    pub inter_message_gap_ms: u64,
    pub max_bytes_per_sec: usize,
    pub ack_timeout_ms: u64,
    pub max_retries: u32,
    pub backoff: RetryBackoff,
}

impl PacingPolicy {
    pub fn standard_din(chunk_bytes: usize, gap_ms: u64) -> Result<Self, SysexLibrarianError> {
        let p = Self {
            baud_rate: STANDARD_MIDI_BAUD,
            chunk_bytes,
            inter_message_gap_ms: gap_ms,
            max_bytes_per_sec: 3_125,
            ack_timeout_ms: DEFAULT_ACK_TIMEOUT_MS,
            max_retries: DEFAULT_RETRY_LIMIT,
            backoff: RetryBackoff::Exponential(120, 2_000),
        };
        p.validate()?;
        Ok(p)
    }

    pub fn usb_midi_fast(chunk_bytes: usize, gap_ms: u64) -> Result<Self, SysexLibrarianError> {
        let p = Self {
            baud_rate: 1_000_000,
            chunk_bytes,
            inter_message_gap_ms: gap_ms,
            max_bytes_per_sec: 64_000,
            ack_timeout_ms: 600,
            max_retries: DEFAULT_RETRY_LIMIT,
            backoff: RetryBackoff::Linear(40, 40),
        };
        p.validate()?;
        Ok(p)
    }

    pub fn validate(&self) -> Result<(), SysexLibrarianError> {
        if self.baud_rate == 0 {
            return Err(SysexLibrarianError::InvalidBaudRate(0));
        }
        if self.chunk_bytes == 0 || self.chunk_bytes > MAX_DEFAULT_CHUNK_BYTES {
            return Err(SysexLibrarianError::InvalidChunkSize(self.chunk_bytes));
        }
        if self.inter_message_gap_ms < MIN_INTER_MESSAGE_GAP_MS
            || self.inter_message_gap_ms > MAX_INTER_MESSAGE_GAP_MS
        {
            return Err(SysexLibrarianError::InvalidGapMillis(
                self.inter_message_gap_ms,
            ));
        }
        if self.max_bytes_per_sec == 0 {
            return Err(SysexLibrarianError::PacingBudgetExceeded(String::from(
                "每秒字节预算必须大于 0",
            )));
        }
        Ok(())
    }

    pub fn wire_tx_duration_us(&self, wire_bytes: usize) -> u64 {
        (wire_bytes as u64)
            .saturating_mul(BITS_PER_SERIAL_BYTE)
            .saturating_mul(1_000_000)
            .div_ceil(u64::from(self.baud_rate.max(1)))
    }

    pub fn rate_cap_gap_ms(&self, wire_bytes: usize) -> u64 {
        (wire_bytes as u64)
            .saturating_mul(1_000)
            .div_ceil(self.max_bytes_per_sec.max(1) as u64)
            .max(self.inter_message_gap_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferPacket {
    pub packet_number: u32,
    pub total_packets: u32,
    pub payload_offset: usize,
    pub packed_chunk: Vec<u8>,
    pub checksum_bytes: Vec<u8>,
    pub wire_frame: Vec<u8>,
    pub tx_duration_us: u64,
    pub gap_after_ms: u64,
    pub earliest_send_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacingSchedule {
    pub packets: Vec<TransferPacket>,
    pub total_wire_bytes: usize,
    pub total_tx_duration_us: u64,
    pub total_elapsed_ms: u64,
    pub effective_bytes_per_sec: u64,
}

impl PacingSchedule {
    pub fn packet_count(&self) -> usize {
        self.packets.len()
    }
}

pub fn build_transfer_schedule(
    profile: &SynthProfile,
    device_id: u8,
    raw_payload: &[u8],
    policy: &PacingPolicy,
    start_ms: u64,
) -> Result<PacingSchedule, SysexLibrarianError> {
    profile.validate()?;
    policy.validate()?;
    validate_device_id(device_id)?;
    let cs = policy.chunk_bytes;
    let chunks: Vec<&[u8]> = if raw_payload.is_empty() {
        vec![&[]]
    } else {
        raw_payload.chunks(cs).collect()
    };
    let total = chunks.len() as u32;
    let mut packets = Vec::with_capacity(chunks.len());
    let (mut cursor, mut wire_sum, mut tx_sum) = (start_ms, 0usize, 0u64);
    for (idx, raw) in chunks.iter().enumerate() {
        let num = idx as u32;
        let packed = profile.packing.encode(raw)?;
        let chk = profile.checksum.compute_bytes(&packed)?;
        let mut body = vec![
            device_id,
            (num & 0x7F) as u8,
            ((num >> 7) & 0x7F) as u8,
            (total & 0x7F) as u8,
            ((total >> 7) & 0x7F) as u8,
        ];
        body.extend_from_slice(&packed);
        body.extend_from_slice(&chk);
        let wire = SysexFrame::new(profile.manufacturer, body)?.encode()?;
        if wire.len() > profile.max_frame_bytes {
            return Err(SysexLibrarianError::FrameTooLarge(
                wire.len(),
                profile.max_frame_bytes,
            ));
        }
        let tx_us = policy.wire_tx_duration_us(wire.len());
        let gap_ms = policy.rate_cap_gap_ms(wire.len());
        wire_sum += wire.len();
        tx_sum += tx_us;
        packets.push(TransferPacket {
            packet_number: num,
            total_packets: total,
            payload_offset: idx * cs,
            packed_chunk: packed,
            checksum_bytes: chk,
            wire_frame: wire,
            tx_duration_us: tx_us,
            gap_after_ms: gap_ms,
            earliest_send_ms: cursor,
        });
        cursor = cursor
            .saturating_add(tx_us.div_ceil(1_000))
            .saturating_add(gap_ms);
    }
    let elapsed = cursor.saturating_sub(start_ms).max(1);
    Ok(PacingSchedule {
        packets,
        total_wire_bytes: wire_sum,
        total_tx_duration_us: tx_sum,
        total_elapsed_ms: elapsed,
        effective_bytes_per_sec: (wire_sum as u64).saturating_mul(1_000) / elapsed,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReassemblyBuffer {
    expected_total: u32,
    checksum: ChecksumSpec,
    packing: SevenBitPacking,
    chunks: BTreeMap<u32, Vec<u8>>,
    duplicates_ignored: u32,
}

impl ReassemblyBuffer {
    pub fn new(
        expected_total: u32,
        checksum: ChecksumSpec,
        packing: SevenBitPacking,
    ) -> Result<Self, SysexLibrarianError> {
        if expected_total == 0 {
            return Err(SysexLibrarianError::InvalidPacketNumber(0));
        }
        Ok(Self {
            expected_total,
            checksum,
            packing,
            chunks: BTreeMap::new(),
            duplicates_ignored: 0,
        })
    }

    pub fn insert_packet(
        &mut self,
        packet_number: u32,
        packed_chunk: &[u8],
        checksum_bytes: &[u8],
    ) -> Result<bool, SysexLibrarianError> {
        if packet_number >= self.expected_total {
            return Err(SysexLibrarianError::InvalidPacketNumber(packet_number));
        }
        self.checksum.verify_bytes(packed_chunk, checksum_bytes)?;
        if let Some(existing) = self.chunks.get(&packet_number) {
            if existing.as_slice() == packed_chunk {
                self.duplicates_ignored += 1;
                return Ok(self.is_complete());
            }
            return Err(SysexLibrarianError::DuplicatePacketConflict(packet_number));
        }
        self.chunks.insert(packet_number, packed_chunk.to_vec());
        Ok(self.is_complete())
    }

    pub fn is_complete(&self) -> bool {
        self.chunks.len() == self.expected_total as usize
    }

    pub fn duplicates_ignored(&self) -> u32 {
        self.duplicates_ignored
    }

    pub fn missing_packets(&self) -> BTreeSet<u32> {
        (0..self.expected_total)
            .filter(|i| !self.chunks.contains_key(i))
            .collect()
    }

    pub fn assemble(&self) -> Result<Vec<u8>, SysexLibrarianError> {
        let mut out = Vec::new();
        for idx in 0..self.expected_total {
            let p = self
                .chunks
                .get(&idx)
                .ok_or(SysexLibrarianError::SequenceOutOfOrder(
                    idx,
                    self.chunks.len() as u32,
                ))?;
            out.extend_from_slice(&self.packing.decode(p)?);
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PatchCategory {
    Lead,
    Bass,
    Pad,
    Keys,
    Brass,
    Strings,
    Pluck,
    Percussion,
    Fx,
    User,
}

impl PatchCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lead => "主音",
            Self::Bass => "贝斯",
            Self::Pad => "铺底",
            Self::Keys => "键盘",
            Self::Brass => "铜管",
            Self::Strings => "弦乐",
            Self::Pluck => "拨弦",
            Self::Percussion => "打击",
            Self::Fx => "音效",
            Self::User => "自定义",
        }
    }
}

pub fn sanitize_patch_name(raw: &str) -> Result<String, SysexLibrarianError> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|ch| ch.is_ascii_graphic() || *ch == ' ')
        .take(DEFAULT_PATCH_NAME_MAX_LEN)
        .collect();
    if cleaned.trim().is_empty() {
        return Err(SysexLibrarianError::PatchNameInvalid(String::from(
            "名称必须包含可打印 ASCII 字符",
        )));
    }
    Ok(cleaned)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchRecord {
    pub slot: u16,
    pub name: String,
    pub category: PatchCategory,
    pub tags: BTreeSet<String>,
    pub raw_payload: Vec<u8>,
    pub fingerprint: u64,
    pub checksum_bytes: Vec<u8>,
    pub revision: u32,
}

impl PatchRecord {
    pub fn new(
        slot: u16,
        name: &str,
        category: PatchCategory,
        tags: BTreeSet<String>,
        raw_payload: Vec<u8>,
        spec: ChecksumSpec,
    ) -> Result<Self, SysexLibrarianError> {
        let fingerprint = fnv1a_64(&raw_payload);
        let checksum_bytes = spec.compute_bytes(&raw_payload)?;
        Ok(Self {
            slot,
            name: sanitize_patch_name(name)?,
            category,
            tags,
            raw_payload,
            fingerprint,
            checksum_bytes,
            revision: 1,
        })
    }

    pub fn verify_integrity(&self) -> Result<(), SysexLibrarianError> {
        let actual = fnv1a_64(&self.raw_payload);
        if actual != self.fingerprint {
            return Err(SysexLibrarianError::PatchHashMismatch(
                self.slot,
                self.fingerprint,
                actual,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchBank {
    pub bank_id: String,
    pub capacity: u16,
    slots: BTreeMap<u16, PatchRecord>,
}

impl PatchBank {
    pub fn new(bank_id: &str, capacity: u16) -> Result<Self, SysexLibrarianError> {
        if capacity == 0 || usize::from(capacity) > MAX_BANK_SLOTS {
            return Err(SysexLibrarianError::InvalidRange(format!(
                "音色库容量 {capacity} 超出范围"
            )));
        }
        Ok(Self {
            bank_id: String::from(bank_id),
            capacity,
            slots: BTreeMap::new(),
        })
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn get(&self, slot: u16) -> Option<&PatchRecord> {
        self.slots.get(&slot)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&u16, &PatchRecord)> {
        self.slots.iter()
    }

    pub fn insert(&mut self, record: PatchRecord) -> Result<(), SysexLibrarianError> {
        if record.slot >= self.capacity {
            return Err(SysexLibrarianError::InvalidPatchIndex(
                record.slot,
                self.capacity,
            ));
        }
        if self.slots.contains_key(&record.slot) {
            return Err(SysexLibrarianError::DuplicatePatchSlot(record.slot));
        }
        if self.slots.len() >= usize::from(self.capacity) {
            return Err(SysexLibrarianError::BankFull(self.capacity));
        }
        self.slots.insert(record.slot, record);
        Ok(())
    }

    pub fn upsert(&mut self, mut record: PatchRecord) -> Result<u32, SysexLibrarianError> {
        if record.slot >= self.capacity {
            return Err(SysexLibrarianError::InvalidPatchIndex(
                record.slot,
                self.capacity,
            ));
        }
        if let Some(ex) = self.slots.get(&record.slot) {
            record.revision = ex.revision.saturating_add(1);
        }
        let rev = record.revision;
        self.slots.insert(record.slot, record);
        Ok(rev)
    }

    pub fn remove(&mut self, slot: u16) -> Result<PatchRecord, SysexLibrarianError> {
        self.slots
            .remove(&slot)
            .ok_or(SysexLibrarianError::PatchNotFound(slot))
    }

    pub fn swap(&mut self, a: u16, b: u16) -> Result<(), SysexLibrarianError> {
        if a >= self.capacity || b >= self.capacity {
            return Err(SysexLibrarianError::InvalidPatchIndex(
                a.max(b),
                self.capacity,
            ));
        }
        if a == b {
            return Ok(());
        }
        let (ra, rb) = (self.slots.remove(&a), self.slots.remove(&b));
        if let Some(mut r) = ra {
            r.slot = b;
            self.slots.insert(b, r);
        }
        if let Some(mut r) = rb {
            r.slot = a;
            self.slots.insert(a, r);
        }
        Ok(())
    }

    pub fn compact(&mut self) -> usize {
        let items: Vec<PatchRecord> = self.slots.values().cloned().collect();
        self.slots.clear();
        for (i, mut r) in items.into_iter().enumerate() {
            r.slot = i as u16;
            self.slots.insert(r.slot, r);
        }
        self.slots.len()
    }

    pub fn find_by_name(&self, needle: &str) -> Vec<&PatchRecord> {
        let lower = needle.to_ascii_lowercase();
        self.slots
            .values()
            .filter(|r| r.name.to_ascii_lowercase().contains(&lower))
            .collect()
    }

    pub fn filter_by_category(&self, cat: PatchCategory) -> Vec<&PatchRecord> {
        self.slots.values().filter(|r| r.category == cat).collect()
    }

    pub fn filter_by_tag(&self, tag: &str) -> Vec<&PatchRecord> {
        self.slots
            .values()
            .filter(|r| r.tags.contains(tag))
            .collect()
    }

    pub fn bank_fingerprint(&self) -> u64 {
        let mut acc = FNV1A_OFFSET_BASIS;
        for (slot, rec) in &self.slots {
            for b in slot
                .to_le_bytes()
                .into_iter()
                .chain(rec.fingerprint.to_le_bytes())
            {
                acc = (acc ^ u64::from(b)).wrapping_mul(FNV1A_PRIME);
            }
        }
        acc
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotDiffKind {
    Added,
    Removed,
    Modified,
    Identical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotDiff {
    pub slot: u16,
    pub kind: SlotDiffKind,
    pub local_bytes: usize,
    pub remote_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankDiff {
    pub entries: Vec<SlotDiff>,
    pub added_count: usize,
    pub removed_count: usize,
    pub modified_count: usize,
    pub identical_count: usize,
    pub bytes_to_push: usize,
}

impl BankDiff {
    pub fn slots_to_push(&self) -> Vec<u16> {
        self.entries
            .iter()
            .filter(|e| matches!(e.kind, SlotDiffKind::Added | SlotDiffKind::Modified))
            .map(|e| e.slot)
            .collect()
    }

    pub fn unchanged_ratio(&self) -> f64 {
        if self.entries.is_empty() {
            1.0
        } else {
            self.identical_count as f64 / self.entries.len() as f64
        }
    }
}

pub fn diff_banks(local: &PatchBank, remote: &PatchBank) -> Result<BankDiff, SysexLibrarianError> {
    if local.capacity != remote.capacity {
        return Err(SysexLibrarianError::BankCapacityMismatch(
            local.capacity,
            remote.capacity,
        ));
    }
    let mut keys = BTreeSet::new();
    keys.extend(local.iter().map(|(&k, _)| k));
    keys.extend(remote.iter().map(|(&k, _)| k));
    let (mut entries, mut added, mut removed, mut modified, mut identical, mut bytes_to_push) =
        (Vec::with_capacity(keys.len()), 0, 0, 0, 0, 0);
    for slot in keys {
        match (local.get(slot), remote.get(slot)) {
            (Some(l), None) => {
                added += 1;
                bytes_to_push += l.raw_payload.len();
                entries.push(SlotDiff {
                    slot,
                    kind: SlotDiffKind::Added,
                    local_bytes: l.raw_payload.len(),
                    remote_bytes: 0,
                });
            }
            (None, Some(r)) => {
                removed += 1;
                entries.push(SlotDiff {
                    slot,
                    kind: SlotDiffKind::Removed,
                    local_bytes: 0,
                    remote_bytes: r.raw_payload.len(),
                });
            }
            (Some(l), Some(r)) if l.fingerprint == r.fingerprint && l.name == r.name => {
                identical += 1;
                entries.push(SlotDiff {
                    slot,
                    kind: SlotDiffKind::Identical,
                    local_bytes: l.raw_payload.len(),
                    remote_bytes: r.raw_payload.len(),
                });
            }
            (Some(l), Some(r)) => {
                modified += 1;
                bytes_to_push += l.raw_payload.len();
                entries.push(SlotDiff {
                    slot,
                    kind: SlotDiffKind::Modified,
                    local_bytes: l.raw_payload.len(),
                    remote_bytes: r.raw_payload.len(),
                });
            }
            (None, None) => {}
        }
    }
    Ok(BankDiff {
        entries,
        added_count: added,
        removed_count: removed,
        modified_count: modified,
        identical_count: identical,
        bytes_to_push,
    })
}

#[cfg(test)]
mod tests;
