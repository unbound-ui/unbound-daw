use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const AES3_BLOCK_BYTES: usize = 24;
const AES3_PAYLOAD_BYTES: usize = 23;
const AES3_BLOCK_BITS: usize = 192;
const AES3_CRC_POLY_LSB: u8 = 0xB8;
const AES3_CRC_POLY_MSB: u8 = 0x1D;
const AES3_CRC_INIT: u8 = 0xFF;
const FNV1A_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01B3;
const MAX_ASCII_ID_LEN: usize = 4;
const SAMPLE_RATE_PULL_DENOM: u64 = 1001;
const SAMPLE_RATE_PULL_NUM: u64 = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aes3Error {
    InvalidBlockLength {
        expected: usize,
        actual: usize,
    },
    ByteIndexOutOfRange {
        index: usize,
        max: usize,
    },
    BitIndexOutOfRange {
        index: usize,
        max: usize,
    },
    CrcMismatch {
        expected: u8,
        actual: u8,
    },
    UnsupportedUseMode {
        expected: ChannelStatusUse,
        actual: ChannelStatusUse,
    },
    InvalidSampleRateCode {
        code: u8,
    },
    SampleRateConflict {
        base_hz: u32,
        extended_hz: u32,
    },
    InvalidWordLength {
        code: u8,
    },
    InvalidChannelMode {
        code: u8,
    },
    InvalidUserBitsManagement {
        code: u8,
    },
    InvalidAlignmentLevel {
        code: u8,
    },
    InvalidEmphasisMode {
        code: u8,
    },
    InvalidReferenceSignal {
        code: u8,
    },
    InvalidAsciiCharacter {
        field: &'static str,
        byte: u8,
    },
    AsciiIdTooLong {
        field: &'static str,
        len: usize,
        max: usize,
    },
    InvalidHexLength {
        expected: usize,
        actual: usize,
    },
    InvalidHexDigit {
        byte: u8,
        position: usize,
    },
    SubframeParityMismatch {
        channel: ChannelSlot,
        frame_index: usize,
    },
    MissingBlockSync {
        channel: ChannelSlot,
    },
    BlockIncomplete {
        channel: ChannelSlot,
        bits_collected: usize,
    },
    AudioSampleOverflow {
        value: u32,
    },
    StreamNotRegistered {
        stream_id: u32,
    },
    StreamAlreadyRegistered {
        stream_id: u32,
    },
    UncorrectableCrcError {
        syndrome: u8,
    },
    InvalidReliabilityMask {
        mask: u8,
    },
    InvalidMultiChannelNumber {
        number: u8,
    },
}

impl Aes3Error {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidBlockLength { expected, actual } => {
                format!("通道状态块长度无效，期望 {expected} 字节，实际 {actual} 字节")
            }
            Self::ByteIndexOutOfRange { index, max } => {
                format!("字节索引超出范围，索引 {index} 大于最大索引 {max}")
            }
            Self::BitIndexOutOfRange { index, max } => {
                format!("比特索引超出范围，索引 {index} 大于最大索引 {max}")
            }
            Self::CrcMismatch { expected, actual } => {
                format!("通道状态校验和不一致，期望 0x{expected:02X}，实际 0x{actual:02X}")
            }
            Self::UnsupportedUseMode { expected, actual } => {
                format!(
                    "通道状态用途模式不匹配，期望{}，实际{}",
                    expected.label_zh(),
                    actual.label_zh()
                )
            }
            Self::InvalidSampleRateCode { code } => {
                format!("采样率编码无效，编码值 {code}")
            }
            Self::SampleRateConflict {
                base_hz,
                extended_hz,
            } => {
                format!("基础采样率 {base_hz} 赫兹与扩展采样率 {extended_hz} 赫兹冲突")
            }
            Self::InvalidWordLength { code } => {
                format!("源字长编码无效，编码值 {code}")
            }
            Self::InvalidChannelMode { code } => {
                format!("通道模式编码无效，编码值 {code}")
            }
            Self::InvalidUserBitsManagement { code } => {
                format!("用户比特管理模式编码无效，编码值 {code}")
            }
            Self::InvalidAlignmentLevel { code } => {
                format!("校准电平编码无效，编码值 {code}")
            }
            Self::InvalidEmphasisMode { code } => {
                format!("预加重模式编码无效，编码值 {code}")
            }
            Self::InvalidReferenceSignal { code } => {
                format!("参考信号等级编码无效，编码值 {code}")
            }
            Self::InvalidAsciiCharacter { field, byte } => {
                format!("字段{field}包含非法字符，字节值 0x{byte:02X}")
            }
            Self::AsciiIdTooLong { field, len, max } => {
                format!("字段{field}长度超限，当前 {len} 字节，上限 {max} 字节")
            }
            Self::InvalidHexLength { expected, actual } => {
                format!("十六进制字符串长度无效，期望 {expected} 字符，实际 {actual} 字符")
            }
            Self::InvalidHexDigit { byte, position } => {
                format!("位置 {position} 包含非法十六进制字符 0x{byte:02X}")
            }
            Self::SubframeParityMismatch {
                channel,
                frame_index,
            } => {
                format!(
                    "通道{}第 {frame_index} 帧子帧偶校验失败",
                    channel.label_zh()
                )
            }
            Self::MissingBlockSync { channel } => {
                format!("通道{}尚未检测到块起始同步前导码", channel.label_zh())
            }
            Self::BlockIncomplete {
                channel,
                bits_collected,
            } => {
                format!(
                    "通道{}通道状态块尚未集齐，当前已收集 {bits_collected} 比特",
                    channel.label_zh()
                )
            }
            Self::AudioSampleOverflow { value } => {
                format!("音频样本值超出 24 位无符号范围，当前值 0x{value:X}")
            }
            Self::StreamNotRegistered { stream_id } => {
                format!("数字音频流 {stream_id} 尚未注册")
            }
            Self::StreamAlreadyRegistered { stream_id } => {
                format!("数字音频流 {stream_id} 已存在，无法重复注册")
            }
            Self::UncorrectableCrcError { syndrome } => {
                format!("校验和错误无法通过单比特纠错修复，伴随式 0x{syndrome:02X}")
            }
            Self::InvalidReliabilityMask { mask } => {
                format!("可靠性标志掩码包含保留位，掩码值 0x{mask:02X}")
            }
            Self::InvalidMultiChannelNumber { number } => {
                format!("多声道编号超出范围，当前值 {number}")
            }
        }
    }
}

impl fmt::Display for Aes3Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for Aes3Error {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelSlot {
    A,
    B,
}

impl ChannelSlot {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::A => "甲",
            Self::B => "乙",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubframePreamble {
    Z,
    X,
    Y,
}

impl SubframePreamble {
    pub fn is_block_start(self) -> bool {
        matches!(self, Self::Z)
    }

    pub fn channel(self) -> ChannelSlot {
        match self {
            Self::Z | Self::X => ChannelSlot::A,
            Self::Y => ChannelSlot::B,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelStatusUse {
    Consumer,
    Professional,
}

impl ChannelStatusUse {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Consumer => "消费级",
            Self::Professional => "专业级",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioSignalType {
    LinearPcm,
    NonAudioData,
}

impl AudioSignalType {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LinearPcm => "线性脉冲编码调制音频",
            Self::NonAudioData => "非音频数据",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EmphasisMode {
    NotIndicated,
    None,
    FiftyFifteenMicros,
    CcittJ17,
}

impl EmphasisMode {
    pub fn from_code(code: u8) -> Result<Self, Aes3Error> {
        match code & 0x07 {
            0x00 => Ok(Self::NotIndicated),
            0x04 => Ok(Self::None),
            0x06 => Ok(Self::FiftyFifteenMicros),
            0x07 => Ok(Self::CcittJ17),
            other => Err(Aes3Error::InvalidEmphasisMode { code: other }),
        }
    }

    pub fn to_code(self) -> u8 {
        match self {
            Self::NotIndicated => 0x00,
            Self::None => 0x04,
            Self::FiftyFifteenMicros => 0x06,
            Self::CcittJ17 => 0x07,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NotIndicated => "未指示",
            Self::None => "无预加重",
            Self::FiftyFifteenMicros => "五十与十五微秒预加重",
            Self::CcittJ17 => "国际电报电话咨询委员会十七号预加重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LockIndication {
    Locked,
    Unlocked,
}

impl LockIndication {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Locked => "已锁定",
            Self::Unlocked => "未锁定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BaseSampleRate {
    NotIndicated,
    Rate48000,
    Rate44100,
    Rate32000,
}

impl BaseSampleRate {
    pub fn from_code(code: u8) -> Result<Self, Aes3Error> {
        match code & 0x03 {
            0x00 => Ok(Self::NotIndicated),
            0x01 => Ok(Self::Rate48000),
            0x02 => Ok(Self::Rate44100),
            0x03 => Ok(Self::Rate32000),
            other => Err(Aes3Error::InvalidSampleRateCode { code: other }),
        }
    }

    pub fn to_code(self) -> u8 {
        match self {
            Self::NotIndicated => 0x00,
            Self::Rate48000 => 0x01,
            Self::Rate44100 => 0x02,
            Self::Rate32000 => 0x03,
        }
    }

    pub fn hz(self) -> Option<u32> {
        match self {
            Self::NotIndicated => None,
            Self::Rate48000 => Some(48_000),
            Self::Rate44100 => Some(44_100),
            Self::Rate32000 => Some(32_000),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExtendedSampleRate {
    NotIndicated,
    Rate24000,
    Rate96000,
    Rate192000,
    Rate22050,
    Rate88200,
    Rate176400,
    UserDefined,
}

impl ExtendedSampleRate {
    pub fn from_code(code: u8) -> Result<Self, Aes3Error> {
        match code & 0x0F {
            0x00 => Ok(Self::NotIndicated),
            0x01 => Ok(Self::Rate24000),
            0x02 => Ok(Self::Rate96000),
            0x03 => Ok(Self::Rate192000),
            0x09 => Ok(Self::Rate22050),
            0x0A => Ok(Self::Rate88200),
            0x0B => Ok(Self::Rate176400),
            0x0F => Ok(Self::UserDefined),
            other => Err(Aes3Error::InvalidSampleRateCode { code: other }),
        }
    }

    pub fn to_code(self) -> u8 {
        match self {
            Self::NotIndicated => 0x00,
            Self::Rate24000 => 0x01,
            Self::Rate96000 => 0x02,
            Self::Rate192000 => 0x03,
            Self::Rate22050 => 0x09,
            Self::Rate88200 => 0x0A,
            Self::Rate176400 => 0x0B,
            Self::UserDefined => 0x0F,
        }
    }

    pub fn hz(self) -> Option<u32> {
        match self {
            Self::NotIndicated | Self::UserDefined => None,
            Self::Rate24000 => Some(24_000),
            Self::Rate96000 => Some(96_000),
            Self::Rate192000 => Some(192_000),
            Self::Rate22050 => Some(22_050),
            Self::Rate88200 => Some(88_200),
            Self::Rate176400 => Some(176_400),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelMode {
    NotIndicated,
    TwoChannel,
    SingleChannel,
    PrimarySecondary,
    Stereophonic,
    UserDefined,
    VectorToByte3,
}

impl ChannelMode {
    pub fn from_code(code: u8) -> Result<Self, Aes3Error> {
        match code & 0x0F {
            0x00 => Ok(Self::NotIndicated),
            0x01 => Ok(Self::TwoChannel),
            0x02 => Ok(Self::SingleChannel),
            0x03 => Ok(Self::PrimarySecondary),
            0x04 => Ok(Self::Stereophonic),
            0x0E => Ok(Self::UserDefined),
            0x0F => Ok(Self::VectorToByte3),
            other => Err(Aes3Error::InvalidChannelMode { code: other }),
        }
    }

    pub fn to_code(self) -> u8 {
        match self {
            Self::NotIndicated => 0x00,
            Self::TwoChannel => 0x01,
            Self::SingleChannel => 0x02,
            Self::PrimarySecondary => 0x03,
            Self::Stereophonic => 0x04,
            Self::UserDefined => 0x0E,
            Self::VectorToByte3 => 0x0F,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NotIndicated => "未指示",
            Self::TwoChannel => "双声道独立模式",
            Self::SingleChannel => "单声道模式",
            Self::PrimarySecondary => "主从双声道模式",
            Self::Stereophonic => "立体声模式",
            Self::UserDefined => "用户自定义模式",
            Self::VectorToByte3 => "多声道扩展指向第三字节",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UserBitsManagement {
    NotIndicated,
    Block192Bit,
    PacketBased,
    UserDefined,
    MetadataMessages,
}

impl UserBitsManagement {
    pub fn from_code(code: u8) -> Result<Self, Aes3Error> {
        match code & 0x0F {
            0x00 => Ok(Self::NotIndicated),
            0x01 => Ok(Self::Block192Bit),
            0x02 => Ok(Self::PacketBased),
            0x03 => Ok(Self::UserDefined),
            0x04 => Ok(Self::MetadataMessages),
            other => Err(Aes3Error::InvalidUserBitsManagement { code: other }),
        }
    }

    pub fn to_code(self) -> u8 {
        match self {
            Self::NotIndicated => 0x00,
            Self::Block192Bit => 0x01,
            Self::PacketBased => 0x02,
            Self::UserDefined => 0x03,
            Self::MetadataMessages => 0x04,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuxSampleBitsUse {
    Max20BitsNoAux,
    Max24BitsMainAudio,
    CoordinationAudio,
}

impl AuxSampleBitsUse {
    pub fn from_code(code: u8) -> Result<Self, Aes3Error> {
        match code & 0x07 {
            0x00 => Ok(Self::Max20BitsNoAux),
            0x01 => Ok(Self::Max24BitsMainAudio),
            0x02 => Ok(Self::CoordinationAudio),
            other => Err(Aes3Error::InvalidWordLength { code: other }),
        }
    }

    pub fn to_code(self) -> u8 {
        match self {
            Self::Max20BitsNoAux => 0x00,
            Self::Max24BitsMainAudio => 0x01,
            Self::CoordinationAudio => 0x02,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SourceWordLength {
    NotIndicated,
    Bits20Or16,
    Bits22Or18,
    Bits23Or19,
    Bits24Or20,
    Bits21Or17,
}

impl SourceWordLength {
    pub fn from_code(code: u8) -> Result<Self, Aes3Error> {
        match code & 0x07 {
            0x00 => Ok(Self::NotIndicated),
            0x01 => Ok(Self::Bits20Or16),
            0x02 => Ok(Self::Bits22Or18),
            0x04 => Ok(Self::Bits23Or19),
            0x05 => Ok(Self::Bits24Or20),
            0x06 => Ok(Self::Bits21Or17),
            other => Err(Aes3Error::InvalidWordLength { code: other }),
        }
    }

    pub fn to_code(self) -> u8 {
        match self {
            Self::NotIndicated => 0x00,
            Self::Bits20Or16 => 0x01,
            Self::Bits22Or18 => 0x02,
            Self::Bits23Or19 => 0x04,
            Self::Bits24Or20 => 0x05,
            Self::Bits21Or17 => 0x06,
        }
    }

    pub fn effective_bits(self, aux: AuxSampleBitsUse) -> Option<u8> {
        let twenty_four_cap = matches!(aux, AuxSampleBitsUse::Max24BitsMainAudio);
        match self {
            Self::NotIndicated => None,
            Self::Bits20Or16 => Some(if twenty_four_cap { 20 } else { 16 }),
            Self::Bits22Or18 => Some(if twenty_four_cap { 22 } else { 18 }),
            Self::Bits23Or19 => Some(if twenty_four_cap { 23 } else { 19 }),
            Self::Bits24Or20 => Some(if twenty_four_cap { 24 } else { 20 }),
            Self::Bits21Or17 => Some(if twenty_four_cap { 21 } else { 17 }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlignmentLevel {
    NotIndicated,
    Minus20Dbfs,
    Minus18Dbfs,
}

impl AlignmentLevel {
    pub fn from_code(code: u8) -> Result<Self, Aes3Error> {
        match code & 0x03 {
            0x00 => Ok(Self::NotIndicated),
            0x01 => Ok(Self::Minus20Dbfs),
            0x02 => Ok(Self::Minus18Dbfs),
            other => Err(Aes3Error::InvalidAlignmentLevel { code: other }),
        }
    }

    pub fn to_code(self) -> u8 {
        match self {
            Self::NotIndicated => 0x00,
            Self::Minus20Dbfs => 0x01,
            Self::Minus18Dbfs => 0x02,
        }
    }

    pub fn dbfs(self) -> Option<i8> {
        match self {
            Self::NotIndicated => None,
            Self::Minus20Dbfs => Some(-20),
            Self::Minus18Dbfs => Some(-18),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReferenceSignal {
    NotReference,
    Grade1,
    Grade2,
}

impl ReferenceSignal {
    pub fn from_code(code: u8) -> Result<Self, Aes3Error> {
        match code & 0x03 {
            0x00 => Ok(Self::NotReference),
            0x01 => Ok(Self::Grade1),
            0x02 => Ok(Self::Grade2),
            other => Err(Aes3Error::InvalidReferenceSignal { code: other }),
        }
    }

    pub fn to_code(self) -> u8 {
        match self {
            Self::NotReference => 0x00,
            Self::Grade1 => 0x01,
            Self::Grade2 => 0x02,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NotReference => "非参考信号",
            Self::Grade1 => "一级参考信号",
            Self::Grade2 => "二级参考信号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MultiChannelSpec {
    pub defined: bool,
    pub mode: u8,
    pub channel_number: u8,
}

impl MultiChannelSpec {
    pub fn from_byte(byte: u8) -> Self {
        Self {
            defined: (byte & 0x80) != 0,
            mode: (byte >> 4) & 0x07,
            channel_number: byte & 0x0F,
        }
    }

    pub fn to_byte(self) -> Result<u8, Aes3Error> {
        if self.channel_number > 0x0F {
            return Err(Aes3Error::InvalidMultiChannelNumber {
                number: self.channel_number,
            });
        }
        let def_bit = if self.defined { 0x80 } else { 0x00 };
        Ok(def_bit | ((self.mode & 0x07) << 4) | (self.channel_number & 0x0F))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReliabilityFlags {
    pub bytes_0_to_5_unreliable: bool,
    pub bytes_6_to_13_unreliable: bool,
    pub bytes_14_to_17_unreliable: bool,
    pub bytes_18_to_21_unreliable: bool,
}

impl ReliabilityFlags {
    pub fn all_reliable() -> Self {
        Self {
            bytes_0_to_5_unreliable: false,
            bytes_6_to_13_unreliable: false,
            bytes_14_to_17_unreliable: false,
            bytes_18_to_21_unreliable: false,
        }
    }

    pub fn from_byte(byte: u8) -> Result<Self, Aes3Error> {
        if (byte & 0xF0) != 0 {
            return Err(Aes3Error::InvalidReliabilityMask { mask: byte });
        }
        Ok(Self {
            bytes_0_to_5_unreliable: (byte & 0x01) != 0,
            bytes_6_to_13_unreliable: (byte & 0x02) != 0,
            bytes_14_to_17_unreliable: (byte & 0x04) != 0,
            bytes_18_to_21_unreliable: (byte & 0x08) != 0,
        })
    }

    pub fn to_byte(self) -> u8 {
        let mut b = 0u8;
        if self.bytes_0_to_5_unreliable {
            b |= 0x01;
        }
        if self.bytes_6_to_13_unreliable {
            b |= 0x02;
        }
        if self.bytes_14_to_17_unreliable {
            b |= 0x04;
        }
        if self.bytes_18_to_21_unreliable {
            b |= 0x08;
        }
        b
    }

    pub fn any_unreliable(self) -> bool {
        self.to_byte() != 0
    }
}

pub fn bit_reverse_u8(mut value: u8) -> u8 {
    let mut reversed = 0u8;
    for _ in 0..8 {
        reversed = (reversed << 1) | (value & 1);
        value >>= 1;
    }
    reversed
}

pub fn crc8_aes3_lsb_first(bytes: &[u8]) -> u8 {
    let mut reg = AES3_CRC_INIT;
    for &byte in bytes {
        reg ^= byte;
        for _ in 0..8 {
            if (reg & 0x01) != 0 {
                reg = (reg >> 1) ^ AES3_CRC_POLY_LSB;
            } else {
                reg >>= 1;
            }
        }
    }
    reg
}

pub fn crc8_aes3_msb_first(bytes: &[u8]) -> u8 {
    let mut reg = AES3_CRC_INIT;
    for &byte in bytes {
        reg ^= byte;
        for _ in 0..8 {
            if (reg & 0x80) != 0 {
                reg = (reg << 1) ^ AES3_CRC_POLY_MSB;
            } else {
                reg <<= 1;
            }
        }
    }
    reg
}

pub fn compute_block_crc8(payload: &[u8; AES3_PAYLOAD_BYTES]) -> u8 {
    crc8_aes3_lsb_first(payload)
}

pub fn verify_block_crc8(block: &[u8; AES3_BLOCK_BYTES]) -> Result<(), Aes3Error> {
    let mut payload = [0u8; AES3_PAYLOAD_BYTES];
    payload.copy_from_slice(&block[..AES3_PAYLOAD_BYTES]);
    let expected = compute_block_crc8(&payload);
    let actual = block[AES3_PAYLOAD_BYTES];
    if expected != actual {
        return Err(Aes3Error::CrcMismatch { expected, actual });
    }
    Ok(())
}

pub fn build_single_bit_syndrome_table() -> BTreeMap<u8, usize> {
    let mut table = BTreeMap::new();
    let baseline = [0u8; AES3_BLOCK_BYTES];
    let base_rem = crc8_aes3_lsb_first(&baseline);
    for bit_pos in 0..AES3_BLOCK_BITS {
        let mut flipped = baseline;
        let byte_idx = bit_pos / 8;
        let bit_idx = bit_pos % 8;
        flipped[byte_idx] ^= 1u8 << bit_idx;
        let syndrome = crc8_aes3_lsb_first(&flipped) ^ base_rem;
        table.entry(syndrome).or_insert(bit_pos);
    }
    table
}

pub fn locate_single_bit_error(block: &[u8; AES3_BLOCK_BYTES]) -> Option<usize> {
    let mut payload = [0u8; AES3_PAYLOAD_BYTES];
    payload.copy_from_slice(&block[..AES3_PAYLOAD_BYTES]);
    let expected = compute_block_crc8(&payload);
    if expected == block[AES3_PAYLOAD_BYTES] {
        return None;
    }
    let syndrome = crc8_aes3_lsb_first(block);
    let table = build_single_bit_syndrome_table();
    let candidate = table.get(&syndrome).copied()?;
    let mut repaired = *block;
    repaired[candidate / 8] ^= 1u8 << (candidate % 8);
    if verify_block_crc8(&repaired).is_ok() {
        Some(candidate)
    } else {
        None
    }
}

pub fn correct_single_bit_error(
    block: &mut [u8; AES3_BLOCK_BYTES],
) -> Result<Option<usize>, Aes3Error> {
    if verify_block_crc8(block).is_ok() {
        return Ok(None);
    }
    let syndrome = crc8_aes3_lsb_first(block);
    let table = build_single_bit_syndrome_table();
    if let Some(&bit_pos) = table.get(&syndrome) {
        let mut repaired = *block;
        repaired[bit_pos / 8] ^= 1u8 << (bit_pos % 8);
        if verify_block_crc8(&repaired).is_ok() {
            *block = repaired;
            return Ok(Some(bit_pos));
        }
    }
    Err(Aes3Error::UncorrectableCrcError { syndrome })
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn validate_ascii_id(field: &'static str, id: &str) -> Result<[u8; MAX_ASCII_ID_LEN], Aes3Error> {
    let raw = id.as_bytes();
    if raw.len() > MAX_ASCII_ID_LEN {
        return Err(Aes3Error::AsciiIdTooLong {
            field,
            len: raw.len(),
            max: MAX_ASCII_ID_LEN,
        });
    }
    let mut buf = [b' '; MAX_ASCII_ID_LEN];
    for (idx, &b) in raw.iter().enumerate() {
        if !(0x20..=0x7E).contains(&b) {
            return Err(Aes3Error::InvalidAsciiCharacter { field, byte: b });
        }
        buf[idx] = b;
    }
    Ok(buf)
}

fn decode_ascii_id(field: &'static str, bytes: &[u8]) -> Result<String, Aes3Error> {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if b == 0 {
            continue;
        }
        if !(0x20..=0x7E).contains(&b) {
            return Err(Aes3Error::InvalidAsciiCharacter { field, byte: b });
        }
        out.push(b as char);
    }
    Ok(out.trim_end().to_string())
}

fn hex_nibble(b: u8, pos: usize) -> Result<u8, Aes3Error> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        other => Err(Aes3Error::InvalidHexDigit {
            byte: other,
            position: pos,
        }),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelStatusBlock {
    bytes: [u8; AES3_BLOCK_BYTES],
}

impl ChannelStatusBlock {
    pub fn new_professional_default() -> Self {
        let mut block = Self {
            bytes: [0u8; AES3_BLOCK_BYTES],
        };
        block.set_use_mode(ChannelStatusUse::Professional);
        block.set_audio_signal_type(AudioSignalType::LinearPcm);
        block.set_emphasis(EmphasisMode::None);
        block.set_lock(LockIndication::Locked);
        block.set_base_sample_rate(BaseSampleRate::Rate48000);
        block.set_channel_mode(ChannelMode::Stereophonic);
        block.set_user_bits_management(UserBitsManagement::NotIndicated);
        block.set_aux_sample_bits_use(AuxSampleBitsUse::Max24BitsMainAudio);
        block.set_source_word_length(SourceWordLength::Bits24Or20);
        block.set_alignment_level(AlignmentLevel::Minus20Dbfs);
        block.set_reference_signal(ReferenceSignal::NotReference);
        block.recompute_crc();
        block
    }

    pub fn from_bytes(bytes: [u8; AES3_BLOCK_BYTES]) -> Self {
        Self { bytes }
    }

    pub fn from_slice(slice: &[u8]) -> Result<Self, Aes3Error> {
        if slice.len() != AES3_BLOCK_BYTES {
            return Err(Aes3Error::InvalidBlockLength {
                expected: AES3_BLOCK_BYTES,
                actual: slice.len(),
            });
        }
        let mut bytes = [0u8; AES3_BLOCK_BYTES];
        bytes.copy_from_slice(slice);
        Ok(Self { bytes })
    }

    pub fn from_hex_string(hex: &str) -> Result<Self, Aes3Error> {
        let cleaned: Vec<u8> = hex
            .bytes()
            .filter(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b':' | b'-'))
            .collect();
        let expected_len = AES3_BLOCK_BYTES * 2;
        if cleaned.len() != expected_len {
            return Err(Aes3Error::InvalidHexLength {
                expected: expected_len,
                actual: cleaned.len(),
            });
        }
        let mut bytes = [0u8; AES3_BLOCK_BYTES];
        for i in 0..AES3_BLOCK_BYTES {
            let hi = hex_nibble(cleaned[i * 2], i * 2)?;
            let lo = hex_nibble(cleaned[i * 2 + 1], i * 2 + 1)?;
            bytes[i] = (hi << 4) | lo;
        }
        Ok(Self { bytes })
    }

    pub fn to_hex_string(&self) -> String {
        let mut out = String::with_capacity(AES3_BLOCK_BYTES * 2);
        for &b in &self.bytes {
            out.push_str(&format!("{b:02X}"));
        }
        out
    }

    pub fn as_bytes(&self) -> &[u8; AES3_BLOCK_BYTES] {
        &self.bytes
    }

    pub fn as_bytes_mut(&mut self) -> &mut [u8; AES3_BLOCK_BYTES] {
        &mut self.bytes
    }

    pub fn get_byte(&self, index: usize) -> Result<u8, Aes3Error> {
        if index >= AES3_BLOCK_BYTES {
            return Err(Aes3Error::ByteIndexOutOfRange {
                index,
                max: AES3_BLOCK_BYTES - 1,
            });
        }
        Ok(self.bytes[index])
    }

    pub fn set_byte(&mut self, index: usize, value: u8) -> Result<(), Aes3Error> {
        if index >= AES3_BLOCK_BYTES {
            return Err(Aes3Error::ByteIndexOutOfRange {
                index,
                max: AES3_BLOCK_BYTES - 1,
            });
        }
        self.bytes[index] = value;
        Ok(())
    }

    pub fn get_bit(&self, bit_index: usize) -> Result<bool, Aes3Error> {
        if bit_index >= AES3_BLOCK_BITS {
            return Err(Aes3Error::BitIndexOutOfRange {
                index: bit_index,
                max: AES3_BLOCK_BITS - 1,
            });
        }
        Ok(((self.bytes[bit_index / 8] >> (bit_index % 8)) & 1) != 0)
    }

    pub fn set_bit(&mut self, bit_index: usize, value: bool) -> Result<(), Aes3Error> {
        if bit_index >= AES3_BLOCK_BITS {
            return Err(Aes3Error::BitIndexOutOfRange {
                index: bit_index,
                max: AES3_BLOCK_BITS - 1,
            });
        }
        let mask = 1u8 << (bit_index % 8);
        if value {
            self.bytes[bit_index / 8] |= mask;
        } else {
            self.bytes[bit_index / 8] &= !mask;
        }
        Ok(())
    }

    pub fn use_mode(&self) -> ChannelStatusUse {
        if (self.bytes[0] & 0x01) != 0 {
            ChannelStatusUse::Professional
        } else {
            ChannelStatusUse::Consumer
        }
    }

    pub fn set_use_mode(&mut self, mode: ChannelStatusUse) {
        if matches!(mode, ChannelStatusUse::Professional) {
            self.bytes[0] |= 0x01;
        } else {
            self.bytes[0] &= !0x01;
        }
    }

    pub fn audio_signal_type(&self) -> AudioSignalType {
        if (self.bytes[0] & 0x02) != 0 {
            AudioSignalType::NonAudioData
        } else {
            AudioSignalType::LinearPcm
        }
    }

    pub fn set_audio_signal_type(&mut self, sig: AudioSignalType) {
        if matches!(sig, AudioSignalType::NonAudioData) {
            self.bytes[0] |= 0x02;
        } else {
            self.bytes[0] &= !0x02;
        }
    }

    pub fn emphasis(&self) -> Result<EmphasisMode, Aes3Error> {
        EmphasisMode::from_code((self.bytes[0] >> 2) & 0x07)
    }

    pub fn set_emphasis(&mut self, mode: EmphasisMode) {
        self.bytes[0] = (self.bytes[0] & !(0x07 << 2)) | ((mode.to_code() & 0x07) << 2);
    }

    pub fn lock(&self) -> LockIndication {
        if (self.bytes[0] & 0x20) != 0 {
            LockIndication::Unlocked
        } else {
            LockIndication::Locked
        }
    }

    pub fn set_lock(&mut self, lock: LockIndication) {
        if matches!(lock, LockIndication::Unlocked) {
            self.bytes[0] |= 0x20;
        } else {
            self.bytes[0] &= !0x20;
        }
    }

    pub fn base_sample_rate(&self) -> Result<BaseSampleRate, Aes3Error> {
        BaseSampleRate::from_code((self.bytes[0] >> 6) & 0x03)
    }

    pub fn set_base_sample_rate(&mut self, rate: BaseSampleRate) {
        self.bytes[0] = (self.bytes[0] & !(0x03 << 6)) | ((rate.to_code() & 0x03) << 6);
    }

    pub fn channel_mode(&self) -> Result<ChannelMode, Aes3Error> {
        ChannelMode::from_code(self.bytes[1] & 0x0F)
    }

    pub fn set_channel_mode(&mut self, mode: ChannelMode) {
        self.bytes[1] = (self.bytes[1] & 0xF0) | (mode.to_code() & 0x0F);
    }

    pub fn user_bits_management(&self) -> Result<UserBitsManagement, Aes3Error> {
        UserBitsManagement::from_code((self.bytes[1] >> 4) & 0x0F)
    }

    pub fn set_user_bits_management(&mut self, mode: UserBitsManagement) {
        self.bytes[1] = (self.bytes[1] & 0x0F) | ((mode.to_code() & 0x0F) << 4);
    }

    pub fn aux_sample_bits_use(&self) -> Result<AuxSampleBitsUse, Aes3Error> {
        AuxSampleBitsUse::from_code(self.bytes[2] & 0x07)
    }

    pub fn set_aux_sample_bits_use(&mut self, aux: AuxSampleBitsUse) {
        self.bytes[2] = (self.bytes[2] & !0x07) | (aux.to_code() & 0x07);
    }

    pub fn source_word_length(&self) -> Result<SourceWordLength, Aes3Error> {
        SourceWordLength::from_code((self.bytes[2] >> 3) & 0x07)
    }

    pub fn set_source_word_length(&mut self, len: SourceWordLength) {
        self.bytes[2] = (self.bytes[2] & !(0x07 << 3)) | ((len.to_code() & 0x07) << 3);
    }

    pub fn alignment_level(&self) -> Result<AlignmentLevel, Aes3Error> {
        AlignmentLevel::from_code((self.bytes[2] >> 6) & 0x03)
    }

    pub fn set_alignment_level(&mut self, level: AlignmentLevel) {
        self.bytes[2] = (self.bytes[2] & !(0x03 << 6)) | ((level.to_code() & 0x03) << 6);
    }

    pub fn multi_channel_spec(&self) -> MultiChannelSpec {
        MultiChannelSpec::from_byte(self.bytes[3])
    }

    pub fn set_multi_channel_spec(&mut self, spec: MultiChannelSpec) -> Result<(), Aes3Error> {
        self.bytes[3] = spec.to_byte()?;
        Ok(())
    }

    pub fn reference_signal(&self) -> Result<ReferenceSignal, Aes3Error> {
        ReferenceSignal::from_code(self.bytes[4] & 0x03)
    }

    pub fn set_reference_signal(&mut self, reference: ReferenceSignal) {
        self.bytes[4] = (self.bytes[4] & !0x03) | (reference.to_code() & 0x03);
    }

    pub fn extended_sample_rate(&self) -> Result<ExtendedSampleRate, Aes3Error> {
        ExtendedSampleRate::from_code((self.bytes[4] >> 3) & 0x0F)
    }

    pub fn set_extended_sample_rate(&mut self, rate: ExtendedSampleRate) {
        self.bytes[4] = (self.bytes[4] & !(0x0F << 3)) | ((rate.to_code() & 0x0F) << 3);
    }

    pub fn pull_down_scaling(&self) -> bool {
        (self.bytes[4] & 0x80) != 0
    }

    pub fn set_pull_down_scaling(&mut self, enabled: bool) {
        if enabled {
            self.bytes[4] |= 0x80;
        } else {
            self.bytes[4] &= !0x80;
        }
    }

    pub fn resolved_sample_rate_hz(&self) -> Result<Option<f64>, Aes3Error> {
        let base = self.base_sample_rate()?.hz();
        let ext = self.extended_sample_rate()?.hz();
        let raw_hz = match (base, ext) {
            (Some(b), Some(e)) => {
                let ratio_ok = e == b * 2 || e == b * 4 || b == e * 2;
                if !ratio_ok {
                    return Err(Aes3Error::SampleRateConflict {
                        base_hz: b,
                        extended_hz: e,
                    });
                }
                Some(e)
            }
            (None, Some(e)) => Some(e),
            (Some(b), None) => Some(b),
            (None, None) => None,
        };
        Ok(raw_hz.map(|hz| {
            if self.pull_down_scaling() {
                (f64::from(hz) * (SAMPLE_RATE_PULL_NUM as f64)) / (SAMPLE_RATE_PULL_DENOM as f64)
            } else {
                f64::from(hz)
            }
        }))
    }

    pub fn origin_id(&self) -> Result<String, Aes3Error> {
        decode_ascii_id("源端标识", &self.bytes[6..10])
    }

    pub fn set_origin_id(&mut self, id: &str) -> Result<(), Aes3Error> {
        let buf = validate_ascii_id("源端标识", id)?;
        self.bytes[6..10].copy_from_slice(&buf);
        Ok(())
    }

    pub fn destination_id(&self) -> Result<String, Aes3Error> {
        decode_ascii_id("目标端标识", &self.bytes[10..14])
    }

    pub fn set_destination_id(&mut self, id: &str) -> Result<(), Aes3Error> {
        let buf = validate_ascii_id("目标端标识", id)?;
        self.bytes[10..14].copy_from_slice(&buf);
        Ok(())
    }

    pub fn local_sample_address(&self) -> u32 {
        u32::from_le_bytes([
            self.bytes[14],
            self.bytes[15],
            self.bytes[16],
            self.bytes[17],
        ])
    }

    pub fn set_local_sample_address(&mut self, addr: u32) {
        self.bytes[14..18].copy_from_slice(&addr.to_le_bytes());
    }

    pub fn time_of_day_address(&self) -> u32 {
        u32::from_le_bytes([
            self.bytes[18],
            self.bytes[19],
            self.bytes[20],
            self.bytes[21],
        ])
    }

    pub fn set_time_of_day_address(&mut self, addr: u32) {
        self.bytes[18..22].copy_from_slice(&addr.to_le_bytes());
    }

    pub fn reliability_flags(&self) -> Result<ReliabilityFlags, Aes3Error> {
        ReliabilityFlags::from_byte(self.bytes[22])
    }

    pub fn set_reliability_flags(&mut self, flags: ReliabilityFlags) {
        self.bytes[22] = flags.to_byte();
    }

    pub fn crc8(&self) -> u8 {
        self.bytes[AES3_PAYLOAD_BYTES]
    }

    pub fn compute_expected_crc8(&self) -> u8 {
        let mut payload = [0u8; AES3_PAYLOAD_BYTES];
        payload.copy_from_slice(&self.bytes[..AES3_PAYLOAD_BYTES]);
        compute_block_crc8(&payload)
    }

    pub fn recompute_crc(&mut self) -> u8 {
        let crc = self.compute_expected_crc8();
        self.bytes[AES3_PAYLOAD_BYTES] = crc;
        crc
    }

    pub fn verify_crc(&self) -> Result<(), Aes3Error> {
        verify_block_crc8(&self.bytes)
    }

    pub fn validate_professional(&self) -> Result<(), Aes3Error> {
        if self.use_mode() != ChannelStatusUse::Professional {
            return Err(Aes3Error::UnsupportedUseMode {
                expected: ChannelStatusUse::Professional,
                actual: self.use_mode(),
            });
        }
        let _ = self.emphasis()?;
        let _ = self.base_sample_rate()?;
        let _ = self.channel_mode()?;
        let _ = self.user_bits_management()?;
        let _ = self.aux_sample_bits_use()?;
        let _ = self.source_word_length()?;
        let _ = self.alignment_level()?;
        let _ = self.reference_signal()?;
        let _ = self.extended_sample_rate()?;
        let _ = self.resolved_sample_rate_hz()?;
        let _ = self.origin_id()?;
        let _ = self.destination_id()?;
        let _ = self.reliability_flags()?;
        self.verify_crc()?;
        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        fnv1a_64(&self.bytes)
    }

    pub fn diff(&self, other: &Self) -> ChannelStatusDiff {
        let mut byte_changes = BTreeMap::new();
        let mut changed_fields = BTreeSet::new();
        for idx in 0..AES3_BLOCK_BYTES {
            let lhs = self.bytes[idx];
            let rhs = other.bytes[idx];
            if lhs != rhs {
                byte_changes.insert(idx, (lhs, rhs));
                let field_name = match idx {
                    0 => "基础控制字节",
                    1 => "通道与用户比特管理",
                    2 => "字长与校准电平",
                    3 => "多声道扩展",
                    4 => "参考信号与扩展采样率",
                    5 => "保留字节",
                    6..=9 => "源端标识",
                    10..=13 => "目标端标识",
                    14..=17 => "本地采样地址",
                    18..=21 => "日时间采样地址",
                    22 => "可靠性标志",
                    23 => "循环冗余校验字节",
                    _ => "未知字段",
                };
                changed_fields.insert(field_name.to_string());
            }
        }
        ChannelStatusDiff {
            byte_changes,
            changed_fields,
        }
    }

    pub fn audit(&self) -> ChannelStatusAuditReport {
        let mut findings = Vec::new();
        let mut crc_ok = true;
        if let Err(err) = self.verify_crc() {
            crc_ok = false;
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "AES3-CRC-001",
                message_zh: err.message_zh(),
            });
        }
        if self.use_mode() != ChannelStatusUse::Professional {
            findings.push(AuditFinding {
                severity: AuditSeverity::Warning,
                code: "AES3-MODE-001",
                message_zh: "当前块为消费级格式，非专业广播格式".to_string(),
            });
        }
        if let Err(err) = self.emphasis() {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "AES3-EMP-001",
                message_zh: err.message_zh(),
            });
        }
        if let Err(err) = self.resolved_sample_rate_hz() {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "AES3-SR-001",
                message_zh: err.message_zh(),
            });
        }
        if let Err(err) = self.channel_mode() {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "AES3-CH-001",
                message_zh: err.message_zh(),
            });
        }
        if let Err(err) = self.user_bits_management() {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "AES3-UB-001",
                message_zh: err.message_zh(),
            });
        }
        if let Err(err) = self.aux_sample_bits_use() {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "AES3-AUX-001",
                message_zh: err.message_zh(),
            });
        }
        if let Err(err) = self.source_word_length() {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "AES3-WL-001",
                message_zh: err.message_zh(),
            });
        }
        if let Err(err) = self.alignment_level() {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "AES3-AL-001",
                message_zh: err.message_zh(),
            });
        }
        if let Err(err) = self.reference_signal() {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "AES3-REF-001",
                message_zh: err.message_zh(),
            });
        }
        if let Err(err) = self.origin_id() {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "AES3-ORG-001",
                message_zh: err.message_zh(),
            });
        }
        if let Err(err) = self.destination_id() {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "AES3-DST-001",
                message_zh: err.message_zh(),
            });
        }
        match self.reliability_flags() {
            Ok(flags) if flags.any_unreliable() => {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Warning,
                    code: "AES3-REL-001",
                    message_zh: "块内部分字节被标记为不可靠".to_string(),
                });
            }
            Ok(_) => {}
            Err(err) => {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Error,
                    code: "AES3-REL-002",
                    message_zh: err.message_zh(),
                });
            }
        }
        if self.lock() == LockIndication::Unlocked {
            findings.push(AuditFinding {
                severity: AuditSeverity::Warning,
                code: "AES3-LOCK-001",
                message_zh: "源端采样时钟处于未锁定状态".to_string(),
            });
        }
        let has_error = findings.iter().any(|f| f.severity == AuditSeverity::Error);
        ChannelStatusAuditReport {
            valid: !has_error,
            crc_ok,
            fingerprint: self.fingerprint(),
            findings,
        }
    }

    pub fn summary_zh(&self) -> String {
        let rate_text = match self.resolved_sample_rate_hz() {
            Ok(Some(hz)) => format!("{hz:.2} 赫兹"),
            Ok(None) => "未指示".to_string(),
            Err(_) => "冲突".to_string(),
        };
        let origin = self.origin_id().unwrap_or_else(|_| "非法".to_string());
        let dest = self.destination_id().unwrap_or_else(|_| "非法".to_string());
        let crc_state = if self.verify_crc().is_ok() {
            "校验通过"
        } else {
            "校验失败"
        };
        format!(
            "用途={}, 信号={}, 锁定={}, 采样率={}, 源端={}, 目标={}, 校验={}(0x{:02X})",
            self.use_mode().label_zh(),
            self.audio_signal_type().label_zh(),
            self.lock().label_zh(),
            rate_text,
            origin,
            dest,
            crc_state,
            self.crc8()
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelStatusDiff {
    pub byte_changes: BTreeMap<usize, (u8, u8)>,
    pub changed_fields: BTreeSet<String>,
}

impl ChannelStatusDiff {
    pub fn is_empty(&self) -> bool {
        self.byte_changes.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub code: &'static str,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelStatusAuditReport {
    pub valid: bool,
    pub crc_ok: bool,
    pub fingerprint: u64,
    pub findings: Vec<AuditFinding>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubframeBits {
    pub preamble: SubframePreamble,
    pub audio_sample_24: u32,
    pub validity: bool,
    pub user: bool,
    pub channel_status: bool,
    pub parity: bool,
}

pub fn compute_even_parity(
    audio_sample_24: u32,
    validity: bool,
    user: bool,
    channel_status: bool,
) -> bool {
    let mut ones = (audio_sample_24 & 0x00FF_FFFF).count_ones();
    if validity {
        ones += 1;
    }
    if user {
        ones += 1;
    }
    if channel_status {
        ones += 1;
    }
    (ones % 2) == 1
}

impl SubframeBits {
    pub fn new(
        preamble: SubframePreamble,
        audio_sample_24: u32,
        validity: bool,
        user: bool,
        channel_status: bool,
    ) -> Result<Self, Aes3Error> {
        if audio_sample_24 > 0x00FF_FFFF {
            return Err(Aes3Error::AudioSampleOverflow {
                value: audio_sample_24,
            });
        }
        let parity = compute_even_parity(audio_sample_24, validity, user, channel_status);
        Ok(Self {
            preamble,
            audio_sample_24,
            validity,
            user,
            channel_status,
            parity,
        })
    }

    pub fn verify_parity(&self) -> bool {
        self.parity
            == compute_even_parity(
                self.audio_sample_24,
                self.validity,
                self.user,
                self.channel_status,
            )
    }
}

#[derive(Debug, Clone)]
pub struct BlockAccumulator {
    channel: ChannelSlot,
    synced: bool,
    bits_collected: usize,
    buffer: [u8; AES3_BLOCK_BYTES],
    completed_blocks: u64,
    sync_loss_events: u64,
    parity_errors: u64,
}

impl BlockAccumulator {
    pub fn new(channel: ChannelSlot) -> Self {
        Self {
            channel,
            synced: false,
            bits_collected: 0,
            buffer: [0u8; AES3_BLOCK_BYTES],
            completed_blocks: 0,
            sync_loss_events: 0,
            parity_errors: 0,
        }
    }

    pub fn reset(&mut self) {
        self.synced = false;
        self.bits_collected = 0;
        self.buffer = [0u8; AES3_BLOCK_BYTES];
    }

    pub fn push_subframe(
        &mut self,
        subframe: &SubframeBits,
    ) -> Result<Option<ChannelStatusBlock>, Aes3Error> {
        if !subframe.verify_parity() {
            self.parity_errors += 1;
            return Err(Aes3Error::SubframeParityMismatch {
                channel: self.channel,
                frame_index: self.bits_collected,
            });
        }
        if subframe.preamble.is_block_start() {
            if self.synced && self.bits_collected > 0 && self.bits_collected < AES3_BLOCK_BITS {
                self.sync_loss_events += 1;
            }
            self.synced = true;
            self.bits_collected = 0;
            self.buffer = [0u8; AES3_BLOCK_BYTES];
        } else if !self.synced {
            return Err(Aes3Error::MissingBlockSync {
                channel: self.channel,
            });
        }
        let bit_pos = self.bits_collected;
        if subframe.channel_status {
            self.buffer[bit_pos / 8] |= 1u8 << (bit_pos % 8);
        } else {
            self.buffer[bit_pos / 8] &= !(1u8 << (bit_pos % 8));
        }
        self.bits_collected += 1;
        if self.bits_collected == AES3_BLOCK_BITS {
            let block = ChannelStatusBlock::from_bytes(self.buffer);
            self.completed_blocks += 1;
            self.bits_collected = 0;
            self.buffer = [0u8; AES3_BLOCK_BYTES];
            return Ok(Some(block));
        }
        Ok(None)
    }

    pub fn finalize_partial(&self) -> Result<ChannelStatusBlock, Aes3Error> {
        if !self.synced {
            return Err(Aes3Error::MissingBlockSync {
                channel: self.channel,
            });
        }
        if self.bits_collected < AES3_BLOCK_BITS {
            return Err(Aes3Error::BlockIncomplete {
                channel: self.channel,
                bits_collected: self.bits_collected,
            });
        }
        Ok(ChannelStatusBlock::from_bytes(self.buffer))
    }

    pub fn completed_blocks(&self) -> u64 {
        self.completed_blocks
    }

    pub fn sync_loss_events(&self) -> u64 {
        self.sync_loss_events
    }

    pub fn parity_errors(&self) -> u64 {
        self.parity_errors
    }

    pub fn bits_collected(&self) -> usize {
        self.bits_collected
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelStreamState {
    pub stream_id: u32,
    pub total_blocks: u64,
    pub valid_blocks: u64,
    pub crc_error_blocks: u64,
    pub corrected_single_bit_blocks: u64,
    pub rate_change_events: u64,
    pub last_sample_rate_millihz: Option<u64>,
    pub last_fingerprint: Option<u64>,
}

#[derive(Debug, Clone, Default)]
pub struct ChannelStatusSessionTracker {
    streams: BTreeMap<u32, ChannelStreamState>,
}

impl ChannelStatusSessionTracker {
    pub fn new() -> Self {
        Self {
            streams: BTreeMap::new(),
        }
    }

    pub fn register_stream(&mut self, stream_id: u32) -> Result<(), Aes3Error> {
        if self.streams.contains_key(&stream_id) {
            return Err(Aes3Error::StreamAlreadyRegistered { stream_id });
        }
        self.streams.insert(
            stream_id,
            ChannelStreamState {
                stream_id,
                total_blocks: 0,
                valid_blocks: 0,
                crc_error_blocks: 0,
                corrected_single_bit_blocks: 0,
                rate_change_events: 0,
                last_sample_rate_millihz: None,
                last_fingerprint: None,
            },
        );
        Ok(())
    }

    pub fn ingest_block(
        &mut self,
        stream_id: u32,
        block: &mut ChannelStatusBlock,
        attempt_single_bit_repair: bool,
    ) -> Result<ChannelStatusAuditReport, Aes3Error> {
        let state = self
            .streams
            .get_mut(&stream_id)
            .ok_or(Aes3Error::StreamNotRegistered { stream_id })?;
        state.total_blocks += 1;
        if block.verify_crc().is_err() {
            state.crc_error_blocks += 1;
            if attempt_single_bit_repair && correct_single_bit_error(block.as_bytes_mut()).is_ok() {
                state.corrected_single_bit_blocks += 1;
            }
        }
        let report = block.audit();
        if report.valid {
            state.valid_blocks += 1;
        }
        let current_millihz = block
            .resolved_sample_rate_hz()
            .ok()
            .flatten()
            .map(|hz| (hz * 1000.0).round() as u64);
        if state.last_sample_rate_millihz.is_some()
            && state.last_sample_rate_millihz != current_millihz
        {
            state.rate_change_events += 1;
        }
        state.last_sample_rate_millihz = current_millihz;
        state.last_fingerprint = Some(report.fingerprint);
        Ok(report)
    }

    pub fn stream_state(&self, stream_id: u32) -> Option<&ChannelStreamState> {
        self.streams.get(&stream_id)
    }

    pub fn stream_ids(&self) -> Vec<u32> {
        self.streams.keys().copied().collect()
    }

    pub fn export_manifest(&self) -> String {
        let mut lines = Vec::new();
        lines.push("AUDIO_IO_AES3_EBU_CHANNEL_STATUS_CRC_SPEC_V1".to_string());
        for state in self.streams.values() {
            lines.push(format!(
                "stream={} total={} valid={} crc_err={} repaired={} rate_chg={} fp={}",
                state.stream_id,
                state.total_blocks,
                state.valid_blocks,
                state.crc_error_blocks,
                state.corrected_single_bit_blocks,
                state.rate_change_events,
                state
                    .last_fingerprint
                    .map(|v| format!("0x{v:016X}"))
                    .unwrap_or_else(|| "NONE".to_string())
            ));
        }
        let body = lines.join("\n");
        let digest = fnv1a_64(body.as_bytes());
        format!("{body}\nchecksum=0x{digest:016X}")
    }
}

#[cfg(test)]
mod tests;
