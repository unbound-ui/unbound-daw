use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

const CHANNEL_STATUS_BYTES: usize = 24;
const CHANNEL_STATUS_CRC_INPUT_BYTES: usize = 23;
const AES3_CRC8_POLY: u8 = 0x1D;
const AES3_CRC8_INIT: u8 = 0xFF;
const PCM24_MIN: i32 = -(1 << 23);
const PCM24_MAX: i32 = (1 << 23) - 1;
const SUBFRAMES_PER_BLOCK: usize = 192;

#[derive(Debug, Clone, PartialEq)]
pub enum AudioClockSpecError {
    InvalidBlockLength {
        actual: usize,
    },
    CrcMismatch {
        computed: u8,
        embedded: u8,
    },
    UnsupportedSampleRateCode {
        byte0_bits: u8,
        byte4_bits: u8,
    },
    InvalidWordLengthEncoding {
        aux_bits: u8,
        length_code: u8,
    },
    InvalidWordLengthBits {
        bits: u8,
    },
    InvalidAsciiTag {
        field_zh: &'static str,
        index: usize,
        byte: u8,
    },
    ModeMismatch {
        required_professional: bool,
    },
    InvalidChannelModeCode {
        code: u8,
    },
    InvalidEmphasisCode {
        code: u8,
    },
    InvalidConsumerClockAccuracy {
        code: u8,
    },
    InvalidConsumerSampleRateCode {
        code: u8,
    },
    InvalidConsumerSourceOrChannel {
        field_zh: &'static str,
        value: u8,
    },
    SubframeSampleOutOfRange {
        sample: i32,
    },
    SubframeParityError {
        subframe: u32,
    },
    InvalidPreambleCode {
        code: u8,
    },
    InvalidBlockStartPreamble {
        found: SubframePreamble,
    },
    DuplicateClockNode {
        node_id: String,
    },
    UnknownClockNode {
        node_id: String,
    },
    ClockLoopDetected {
        cycle: Vec<String>,
    },
    MultipleClockMasters {
        masters: Vec<String>,
    },
    MissingClockMaster,
    IncompatibleClockMultiplier {
        master_hz: u32,
        slave_hz: u32,
        source_kind: ClockSourceKind,
    },
    InvalidSampleRateHz {
        hz: u32,
    },
    InvalidPllThreshold {
        detail_zh: &'static str,
    },
    NonFiniteMeasurement {
        field_zh: &'static str,
    },
}

impl Display for AudioClockSpecError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBlockLength { actual } => write!(
                f,
                "通道状态块长度非法：要求固定 24 字节，实际输入 {} 字节",
                actual
            ),
            Self::CrcMismatch { computed, embedded } => write!(
                f,
                "专业模式通道状态块校验失败：计算校验值为 0x{:02X}，嵌入校验值为 0x{:02X}",
                computed, embedded
            ),
            Self::UnsupportedSampleRateCode {
                byte0_bits,
                byte4_bits,
            } => write!(
                f,
                "不支持的采样率编码组合：第 0 字节编码 0x{:02X}，第 4 字节扩展编码 0x{:02X}",
                byte0_bits, byte4_bits
            ),
            Self::InvalidWordLengthEncoding {
                aux_bits,
                length_code,
            } => write!(
                f,
                "辅助位与有效采样字长编码非法：辅助位编码 0x{:02X}，字长编码 0x{:02X}",
                aux_bits, length_code
            ),
            Self::InvalidWordLengthBits { bits } => write!(
                f,
                "有效采样字长越界：仅支持 16 至 24 位，当前为 {} 位",
                bits
            ),
            Self::InvalidAsciiTag {
                field_zh,
                index,
                byte,
            } => write!(
                f,
                "{}标识第 {} 字节包含非法字符编码 0x{:02X}（仅允许可打印字符）",
                field_zh, index, byte
            ),
            Self::ModeMismatch {
                required_professional,
            } => {
                if *required_professional {
                    write!(f, "通道状态块模式不匹配：要求专业模式，实际为消费级模式")
                } else {
                    write!(f, "通道状态块模式不匹配：要求消费级模式，实际为专业模式")
                }
            }
            Self::InvalidChannelModeCode { code } => {
                write!(f, "非法的专业模式声道模式编码：0x{:02X}", code)
            }
            Self::InvalidEmphasisCode { code } => {
                write!(f, "非法的预加重类型编码：0x{:02X}", code)
            }
            Self::InvalidConsumerClockAccuracy { code } => {
                write!(f, "非法的消费级时钟精度等级编码：0x{:02X}", code)
            }
            Self::InvalidConsumerSampleRateCode { code } => {
                write!(f, "非法的消费级标称采样率编码：0x{:02X}", code)
            }
            Self::InvalidConsumerSourceOrChannel { field_zh, value } => write!(
                f,
                "消费级{}编号越界：允许范围为 0 至 15，当前为 {}",
                field_zh, value
            ),
            Self::SubframeSampleOutOfRange { sample } => write!(
                f,
                "子帧采样值越界：24 位有符号整型范围为 -8388608 至 8388607，当前为 {}",
                sample
            ),
            Self::SubframeParityError { subframe } => {
                write!(f, "子帧偶校验失败：原始子帧字为 0x{:08X}", subframe)
            }
            Self::InvalidPreambleCode { code } => {
                write!(f, "非法的子帧前导码编码：0x{:02X}", code)
            }
            Self::InvalidBlockStartPreamble { found } => write!(
                f,
                "通道状态块首帧前导码非法：要求块起始前导码，实际为 {:?}",
                found
            ),
            Self::DuplicateClockNode { node_id } => {
                write!(f, "时钟拓扑存在重复节点标识：{}", node_id)
            }
            Self::UnknownClockNode { node_id } => {
                write!(f, "时钟拓扑引用了不存在的上游节点标识：{}", node_id)
            }
            Self::ClockLoopDetected { cycle } => {
                write!(f, "检测到时钟同步环路：{}", cycle.join(" -> "))
            }
            Self::MultipleClockMasters { masters } => {
                write!(f, "时钟拓扑存在多个主时钟源：{}", masters.join("、"))
            }
            Self::MissingClockMaster => write!(f, "时钟拓扑缺少有效主时钟源"),
            Self::IncompatibleClockMultiplier {
                master_hz,
                slave_hz,
                source_kind,
            } => write!(
                f,
                "主从时钟采样率倍率不兼容：主时钟 {} 赫兹无法通过{}驱动从时钟 {} 赫兹",
                master_hz,
                source_kind.label_zh(),
                slave_hz
            ),
            Self::InvalidSampleRateHz { hz } => {
                write!(f, "采样率数值非法：当前为 {} 赫兹，必须大于 0", hz)
            }
            Self::InvalidPllThreshold { detail_zh } => {
                write!(f, "锁相环参数配置非法：{}", detail_zh)
            }
            Self::NonFiniteMeasurement { field_zh } => {
                write!(f, "锁相观测数据包含无效浮点值：{}", field_zh)
            }
        }
    }
}

impl Error for AudioClockSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelStatusMode {
    Consumer,
    Professional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioPayloadKind {
    LinearPcm,
    NonAudio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmphasisMode {
    NotIndicated,
    None,
    MicroSeconds50_15,
    CcittJ17,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NominalSampleRate {
    NotIndicated,
    Hz32000,
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
}

impl NominalSampleRate {
    pub fn as_hz(self) -> Option<u32> {
        match self {
            Self::NotIndicated => None,
            Self::Hz32000 => Some(32_000),
            Self::Hz44100 => Some(44_100),
            Self::Hz48000 => Some(48_000),
            Self::Hz88200 => Some(88_200),
            Self::Hz96000 => Some(96_000),
            Self::Hz176400 => Some(176_400),
            Self::Hz192000 => Some(192_000),
        }
    }

    pub fn from_hz(hz: u32) -> Result<Self, AudioClockSpecError> {
        match hz {
            32_000 => Ok(Self::Hz32000),
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            88_200 => Ok(Self::Hz88200),
            96_000 => Ok(Self::Hz96000),
            176_400 => Ok(Self::Hz176400),
            192_000 => Ok(Self::Hz192000),
            _ => Err(AudioClockSpecError::InvalidSampleRateHz { hz }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfessionalChannelMode {
    NotIndicated,
    TwoChannel,
    SingleChannelMono,
    PrimarySecondary,
    Stereophonic,
    SingleChannelDoubleFreq,
}

impl ProfessionalChannelMode {
    fn to_code(self) -> u8 {
        match self {
            Self::NotIndicated => 0b0000,
            Self::TwoChannel => 0b0001,
            Self::SingleChannelMono => 0b0010,
            Self::PrimarySecondary => 0b0011,
            Self::Stereophonic => 0b0100,
            Self::SingleChannelDoubleFreq => 0b0101,
        }
    }

    fn from_code(code: u8) -> Result<Self, AudioClockSpecError> {
        match code {
            0b0000 => Ok(Self::NotIndicated),
            0b0001 => Ok(Self::TwoChannel),
            0b0010 => Ok(Self::SingleChannelMono),
            0b0011 => Ok(Self::PrimarySecondary),
            0b0100 => Ok(Self::Stereophonic),
            0b0101 => Ok(Self::SingleChannelDoubleFreq),
            _ => Err(AudioClockSpecError::InvalidChannelModeCode { code }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserBitsManagement {
    Default,
    Packet192Bit,
    Aes18Packet,
    UserDefined,
    Metadata,
}

impl UserBitsManagement {
    fn to_code(self) -> u8 {
        match self {
            Self::Default => 0b0000,
            Self::Packet192Bit => 0b0001,
            Self::Aes18Packet => 0b0010,
            Self::UserDefined => 0b0011,
            Self::Metadata => 0b0100,
        }
    }

    fn from_code(code: u8) -> Self {
        match code {
            0b0001 => Self::Packet192Bit,
            0b0010 => Self::Aes18Packet,
            0b0011 => Self::UserDefined,
            0b0100 => Self::Metadata,
            _ => Self::Default,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuxBitsUsage {
    Max20BitAudio,
    Max24BitAudio,
    AuxCoordinated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleWordLength {
    NotIndicated,
    Bits16,
    Bits17,
    Bits18,
    Bits19,
    Bits20,
    Bits21,
    Bits22,
    Bits23,
    Bits24,
}

impl SampleWordLength {
    pub fn as_bits(self) -> Option<u8> {
        match self {
            Self::NotIndicated => None,
            Self::Bits16 => Some(16),
            Self::Bits17 => Some(17),
            Self::Bits18 => Some(18),
            Self::Bits19 => Some(19),
            Self::Bits20 => Some(20),
            Self::Bits21 => Some(21),
            Self::Bits22 => Some(22),
            Self::Bits23 => Some(23),
            Self::Bits24 => Some(24),
        }
    }

    pub fn from_bits(bits: u8) -> Result<Self, AudioClockSpecError> {
        match bits {
            16 => Ok(Self::Bits16),
            17 => Ok(Self::Bits17),
            18 => Ok(Self::Bits18),
            19 => Ok(Self::Bits19),
            20 => Ok(Self::Bits20),
            21 => Ok(Self::Bits21),
            22 => Ok(Self::Bits22),
            23 => Ok(Self::Bits23),
            24 => Ok(Self::Bits24),
            _ => Err(AudioClockSpecError::InvalidWordLengthBits { bits }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignmentLevel {
    NotIndicated,
    Minus20Dbfs,
    Minus18Dbfs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigitalAudioReferenceGrade {
    NotReference,
    Grade1,
    Grade2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChannelStatusReliability {
    pub bytes_0_to_5_unreliable: bool,
    pub bytes_6_to_13_unreliable: bool,
    pub bytes_14_to_17_unreliable: bool,
    pub bytes_18_to_21_unreliable: bool,
}

impl ChannelStatusReliability {
    pub fn to_byte(self) -> u8 {
        let mut value = 0u8;
        if self.bytes_0_to_5_unreliable {
            value |= 1 << 4;
        }
        if self.bytes_6_to_13_unreliable {
            value |= 1 << 5;
        }
        if self.bytes_14_to_17_unreliable {
            value |= 1 << 6;
        }
        if self.bytes_18_to_21_unreliable {
            value |= 1 << 7;
        }
        value
    }

    pub fn from_byte(byte: u8) -> Self {
        Self {
            bytes_0_to_5_unreliable: (byte & (1 << 4)) != 0,
            bytes_6_to_13_unreliable: (byte & (1 << 5)) != 0,
            bytes_14_to_17_unreliable: (byte & (1 << 6)) != 0,
            bytes_18_to_21_unreliable: (byte & (1 << 7)) != 0,
        }
    }

    pub fn is_all_reliable(self) -> bool {
        !self.bytes_0_to_5_unreliable
            && !self.bytes_6_to_13_unreliable
            && !self.bytes_14_to_17_unreliable
            && !self.bytes_18_to_21_unreliable
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aes3ProfessionalStatus {
    pub payload_kind: AudioPayloadKind,
    pub emphasis: EmphasisMode,
    pub sample_rate_locked: bool,
    pub sample_rate: NominalSampleRate,
    pub pull_down_1001: bool,
    pub channel_mode: ProfessionalChannelMode,
    pub user_bits: UserBitsManagement,
    pub aux_usage: AuxBitsUsage,
    pub word_length: SampleWordLength,
    pub alignment_level: AlignmentLevel,
    pub multichannel_mode: u8,
    pub reference_grade: DigitalAudioReferenceGrade,
    pub origin_id: [u8; 4],
    pub destination_id: [u8; 4],
    pub local_sample_address: u32,
    pub time_of_day_sample_address: u32,
    pub reliability: ChannelStatusReliability,
}

impl Aes3ProfessionalStatus {
    pub fn encode(&self) -> Result<[u8; CHANNEL_STATUS_BYTES], AudioClockSpecError> {
        validate_ascii_tag(&self.origin_id, "源设备")?;
        validate_ascii_tag(&self.destination_id, "目标设备")?;

        let mut bytes = [0u8; CHANNEL_STATUS_BYTES];

        let mut b0 = 0x01u8;
        if self.payload_kind == AudioPayloadKind::NonAudio {
            b0 |= 1 << 1;
        }
        let emphasis_bits = match self.emphasis {
            EmphasisMode::NotIndicated => 0b000,
            EmphasisMode::None => 0b100,
            EmphasisMode::MicroSeconds50_15 => 0b110,
            EmphasisMode::CcittJ17 => 0b111,
        };
        b0 |= (emphasis_bits & 0x07) << 2;
        if !self.sample_rate_locked {
            b0 |= 1 << 5;
        }
        let (sr_b0, sr_b4) = encode_aes3_sample_rate(self.sample_rate);
        b0 |= (sr_b0 & 0x03) << 6;
        bytes[0] = b0;

        let b1 = (self.channel_mode.to_code() & 0x0F) | ((self.user_bits.to_code() & 0x0F) << 4);
        bytes[1] = b1;

        let (aux_code, len_code) = encode_aes3_word_length(self.aux_usage, self.word_length)?;
        let align_code = match self.alignment_level {
            AlignmentLevel::NotIndicated => 0b00,
            AlignmentLevel::Minus20Dbfs => 0b01,
            AlignmentLevel::Minus18Dbfs => 0b10,
        };
        bytes[2] = (aux_code & 0x07) | ((len_code & 0x07) << 3) | ((align_code & 0x03) << 6);

        bytes[3] = self.multichannel_mode;

        let ref_code = match self.reference_grade {
            DigitalAudioReferenceGrade::NotReference => 0b00,
            DigitalAudioReferenceGrade::Grade1 => 0b01,
            DigitalAudioReferenceGrade::Grade2 => 0b10,
        };
        let mut b4 = (ref_code & 0x03) | ((sr_b4 & 0x0F) << 3);
        if self.pull_down_1001 {
            b4 |= 1 << 7;
        }
        bytes[4] = b4;

        bytes[6..10].copy_from_slice(&self.origin_id);
        bytes[10..14].copy_from_slice(&self.destination_id);
        bytes[14..18].copy_from_slice(&self.local_sample_address.to_le_bytes());
        bytes[18..22].copy_from_slice(&self.time_of_day_sample_address.to_le_bytes());
        bytes[22] = self.reliability.to_byte();

        let mut crc_input = [0u8; CHANNEL_STATUS_CRC_INPUT_BYTES];
        crc_input.copy_from_slice(&bytes[0..CHANNEL_STATUS_CRC_INPUT_BYTES]);
        bytes[23] = compute_aes3_crc8(&crc_input);

        Ok(bytes)
    }

    pub fn decode(bytes: &[u8; CHANNEL_STATUS_BYTES]) -> Result<Self, AudioClockSpecError> {
        if (bytes[0] & 0x01) == 0 {
            return Err(AudioClockSpecError::ModeMismatch {
                required_professional: true,
            });
        }

        verify_aes3_crc8(bytes)?;

        let payload_kind = if (bytes[0] & (1 << 1)) != 0 {
            AudioPayloadKind::NonAudio
        } else {
            AudioPayloadKind::LinearPcm
        };

        let emphasis_bits = (bytes[0] >> 2) & 0x07;
        let emphasis = match emphasis_bits {
            0b000 => EmphasisMode::NotIndicated,
            0b100 => EmphasisMode::None,
            0b110 => EmphasisMode::MicroSeconds50_15,
            0b111 => EmphasisMode::CcittJ17,
            other => return Err(AudioClockSpecError::InvalidEmphasisCode { code: other }),
        };

        let sample_rate_locked = (bytes[0] & (1 << 5)) == 0;
        let sr_b0 = (bytes[0] >> 6) & 0x03;
        let sr_b4 = (bytes[4] >> 3) & 0x0F;
        let sample_rate = decode_aes3_sample_rate(sr_b0, sr_b4)?;
        let pull_down_1001 = (bytes[4] & (1 << 7)) != 0;

        let channel_mode = ProfessionalChannelMode::from_code(bytes[1] & 0x0F)?;
        let user_bits = UserBitsManagement::from_code((bytes[1] >> 4) & 0x0F);

        let aux_bits = bytes[2] & 0x07;
        let length_code = (bytes[2] >> 3) & 0x07;
        let (aux_usage, word_length) = decode_aes3_word_length(aux_bits, length_code)?;

        let alignment_level = match (bytes[2] >> 6) & 0x03 {
            0b01 => AlignmentLevel::Minus20Dbfs,
            0b10 => AlignmentLevel::Minus18Dbfs,
            _ => AlignmentLevel::NotIndicated,
        };

        let multichannel_mode = bytes[3];
        let reference_grade = match bytes[4] & 0x03 {
            0b01 => DigitalAudioReferenceGrade::Grade1,
            0b10 => DigitalAudioReferenceGrade::Grade2,
            _ => DigitalAudioReferenceGrade::NotReference,
        };

        let mut origin_id = [0u8; 4];
        origin_id.copy_from_slice(&bytes[6..10]);
        validate_ascii_tag(&origin_id, "源设备")?;

        let mut destination_id = [0u8; 4];
        destination_id.copy_from_slice(&bytes[10..14]);
        validate_ascii_tag(&destination_id, "目标设备")?;

        let local_sample_address = u32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]);
        let time_of_day_sample_address =
            u32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
        let reliability = ChannelStatusReliability::from_byte(bytes[22]);

        Ok(Self {
            payload_kind,
            emphasis,
            sample_rate_locked,
            sample_rate,
            pull_down_1001,
            channel_mode,
            user_bits,
            aux_usage,
            word_length,
            alignment_level,
            multichannel_mode,
            reference_grade,
            origin_id,
            destination_id,
            local_sample_address,
            time_of_day_sample_address,
            reliability,
        })
    }
}

pub fn compute_aes3_crc8(data: &[u8; CHANNEL_STATUS_CRC_INPUT_BYTES]) -> u8 {
    let mut crc = AES3_CRC8_INIT;
    for &byte in data {
        crc ^= byte;
        for _ in 0..8 {
            if (crc & 0x80) != 0 {
                crc = (crc << 1) ^ AES3_CRC8_POLY;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

pub fn verify_aes3_crc8(block: &[u8; CHANNEL_STATUS_BYTES]) -> Result<(), AudioClockSpecError> {
    let mut crc_input = [0u8; CHANNEL_STATUS_CRC_INPUT_BYTES];
    crc_input.copy_from_slice(&block[0..CHANNEL_STATUS_CRC_INPUT_BYTES]);
    let computed = compute_aes3_crc8(&crc_input);
    let embedded = block[23];
    if computed != embedded {
        return Err(AudioClockSpecError::CrcMismatch { computed, embedded });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpdifCategoryCode {
    General,
    CompactDisc,
    DigitalAudioTape,
    BroadcastReception,
    Synthesizer,
    AnalogToDigitalConverter,
    SolidStateMemory,
    DigitalMixer,
    Custom(u8),
}

impl SpdifCategoryCode {
    pub fn to_code(self) -> u8 {
        match self {
            Self::General => 0x00,
            Self::CompactDisc => 0x01,
            Self::DigitalAudioTape => 0x03,
            Self::BroadcastReception => 0x04,
            Self::Synthesizer => 0x05,
            Self::AnalogToDigitalConverter => 0x06,
            Self::SolidStateMemory => 0x08,
            Self::DigitalMixer => 0x12,
            Self::Custom(code) => code & 0x7F,
        }
    }

    pub fn from_code(code: u8) -> Self {
        match code & 0x7F {
            0x00 => Self::General,
            0x01 => Self::CompactDisc,
            0x03 => Self::DigitalAudioTape,
            0x04 => Self::BroadcastReception,
            0x05 => Self::Synthesizer,
            0x06 => Self::AnalogToDigitalConverter,
            0x08 => Self::SolidStateMemory,
            0x12 => Self::DigitalMixer,
            other => Self::Custom(other),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScmsCopyPolicy {
    CopyPermittedUnlimited,
    CopyOnceOriginal,
    NoFurtherCopying,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsumerClockAccuracy {
    LevelI,
    LevelII,
    LevelIII,
}

impl ConsumerClockAccuracy {
    pub fn max_tolerance_ppm(self) -> Option<f64> {
        match self {
            Self::LevelI => Some(50.0),
            Self::LevelII => Some(1000.0),
            Self::LevelIII => None,
        }
    }

    fn to_code(self) -> u8 {
        match self {
            Self::LevelII => 0b00,
            Self::LevelIII => 0b01,
            Self::LevelI => 0b10,
        }
    }

    fn from_code(code: u8) -> Result<Self, AudioClockSpecError> {
        match code {
            0b00 => Ok(Self::LevelII),
            0b01 => Ok(Self::LevelIII),
            0b10 => Ok(Self::LevelI),
            other => Err(AudioClockSpecError::InvalidConsumerClockAccuracy { code: other }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpdifConsumerStatus {
    pub payload_kind: AudioPayloadKind,
    pub copyright_not_asserted: bool,
    pub emphasis: EmphasisMode,
    pub category: SpdifCategoryCode,
    pub generation_original: bool,
    pub source_number: u8,
    pub channel_number: u8,
    pub sample_rate: NominalSampleRate,
    pub clock_accuracy: ConsumerClockAccuracy,
    pub word_length: SampleWordLength,
    pub original_sample_rate: NominalSampleRate,
}

impl SpdifConsumerStatus {
    pub fn scms_policy(&self) -> ScmsCopyPolicy {
        if self.copyright_not_asserted {
            ScmsCopyPolicy::CopyPermittedUnlimited
        } else if self.generation_original {
            ScmsCopyPolicy::CopyOnceOriginal
        } else {
            ScmsCopyPolicy::NoFurtherCopying
        }
    }

    pub fn next_copy_generation(&self) -> Option<Self> {
        match self.scms_policy() {
            ScmsCopyPolicy::CopyPermittedUnlimited => Some(self.clone()),
            ScmsCopyPolicy::CopyOnceOriginal => {
                let mut next = self.clone();
                next.generation_original = false;
                Some(next)
            }
            ScmsCopyPolicy::NoFurtherCopying => None,
        }
    }

    pub fn encode(&self) -> Result<[u8; CHANNEL_STATUS_BYTES], AudioClockSpecError> {
        if self.source_number > 15 {
            return Err(AudioClockSpecError::InvalidConsumerSourceOrChannel {
                field_zh: "信号源",
                value: self.source_number,
            });
        }
        if self.channel_number > 15 {
            return Err(AudioClockSpecError::InvalidConsumerSourceOrChannel {
                field_zh: "声道",
                value: self.channel_number,
            });
        }

        let mut bytes = [0u8; CHANNEL_STATUS_BYTES];

        let mut b0 = 0u8;
        if self.payload_kind == AudioPayloadKind::NonAudio {
            b0 |= 1 << 1;
        }
        if self.copyright_not_asserted {
            b0 |= 1 << 2;
        }
        let emphasis_bits = match self.emphasis {
            EmphasisMode::None | EmphasisMode::NotIndicated => 0b000,
            EmphasisMode::MicroSeconds50_15 => 0b001,
            EmphasisMode::CcittJ17 => {
                return Err(AudioClockSpecError::InvalidEmphasisCode { code: 0b111 });
            }
        };
        b0 |= (emphasis_bits & 0x07) << 3;
        bytes[0] = b0;

        let mut b1 = self.category.to_code() & 0x7F;
        if self.generation_original {
            b1 |= 1 << 7;
        }
        bytes[1] = b1;

        bytes[2] = (self.source_number & 0x0F) | ((self.channel_number & 0x0F) << 4);

        let sr_code = encode_spdif_sample_rate(self.sample_rate);
        let acc_code = self.clock_accuracy.to_code();
        bytes[3] = (sr_code & 0x0F) | ((acc_code & 0x03) << 4);

        let wl_code = encode_spdif_word_length(self.word_length);
        let orig_sr_code = encode_spdif_sample_rate(self.original_sample_rate);
        bytes[4] = (wl_code & 0x0F) | ((orig_sr_code & 0x0F) << 4);

        Ok(bytes)
    }

    pub fn decode(bytes: &[u8; CHANNEL_STATUS_BYTES]) -> Result<Self, AudioClockSpecError> {
        if (bytes[0] & 0x01) != 0 {
            return Err(AudioClockSpecError::ModeMismatch {
                required_professional: false,
            });
        }

        let payload_kind = if (bytes[0] & (1 << 1)) != 0 {
            AudioPayloadKind::NonAudio
        } else {
            AudioPayloadKind::LinearPcm
        };

        let copyright_not_asserted = (bytes[0] & (1 << 2)) != 0;

        let emphasis = match (bytes[0] >> 3) & 0x07 {
            0b000 => EmphasisMode::None,
            0b001 => EmphasisMode::MicroSeconds50_15,
            other => return Err(AudioClockSpecError::InvalidEmphasisCode { code: other }),
        };

        let category = SpdifCategoryCode::from_code(bytes[1] & 0x7F);
        let generation_original = (bytes[1] & (1 << 7)) != 0;

        let source_number = bytes[2] & 0x0F;
        let channel_number = (bytes[2] >> 4) & 0x0F;

        let sample_rate = decode_spdif_sample_rate(bytes[3] & 0x0F)?;
        let clock_accuracy = ConsumerClockAccuracy::from_code((bytes[3] >> 4) & 0x03)?;

        let word_length = decode_spdif_word_length(bytes[4] & 0x0F)?;
        let original_sample_rate = decode_spdif_sample_rate((bytes[4] >> 4) & 0x0F)?;

        Ok(Self {
            payload_kind,
            copyright_not_asserted,
            emphasis,
            category,
            generation_original,
            source_number,
            channel_number,
            sample_rate,
            clock_accuracy,
            word_length,
            original_sample_rate,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelStatusBlock {
    Professional(Aes3ProfessionalStatus),
    Consumer(SpdifConsumerStatus),
}

impl ChannelStatusBlock {
    pub fn mode(&self) -> ChannelStatusMode {
        match self {
            Self::Professional(_) => ChannelStatusMode::Professional,
            Self::Consumer(_) => ChannelStatusMode::Consumer,
        }
    }

    pub fn encode(&self) -> Result<[u8; CHANNEL_STATUS_BYTES], AudioClockSpecError> {
        match self {
            Self::Professional(pro) => pro.encode(),
            Self::Consumer(cons) => cons.encode(),
        }
    }

    pub fn decode(slice: &[u8]) -> Result<Self, AudioClockSpecError> {
        if slice.len() != CHANNEL_STATUS_BYTES {
            return Err(AudioClockSpecError::InvalidBlockLength {
                actual: slice.len(),
            });
        }
        let mut block = [0u8; CHANNEL_STATUS_BYTES];
        block.copy_from_slice(slice);
        if (block[0] & 0x01) != 0 {
            Ok(Self::Professional(Aes3ProfessionalStatus::decode(&block)?))
        } else {
            Ok(Self::Consumer(SpdifConsumerStatus::decode(&block)?))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubframePreamble {
    BlockStartB,
    LeftChannelM,
    RightChannelW,
}

impl SubframePreamble {
    fn to_nibble(self) -> u8 {
        match self {
            Self::BlockStartB => 0x01,
            Self::LeftChannelM => 0x02,
            Self::RightChannelW => 0x03,
        }
    }

    fn from_nibble(code: u8) -> Result<Self, AudioClockSpecError> {
        match code {
            0x01 => Ok(Self::BlockStartB),
            0x02 => Ok(Self::LeftChannelM),
            0x03 => Ok(Self::RightChannelW),
            other => Err(AudioClockSpecError::InvalidPreambleCode { code: other }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subframe {
    pub preamble: SubframePreamble,
    pub pcm_sample_24bit: i32,
    pub validity: bool,
    pub user_bit: bool,
    pub channel_status_bit: bool,
    pub parity: bool,
}

impl Subframe {
    pub fn pack(
        preamble: SubframePreamble,
        pcm_sample_24bit: i32,
        validity: bool,
        user_bit: bool,
        channel_status_bit: bool,
    ) -> Result<u32, AudioClockSpecError> {
        if !(PCM24_MIN..=PCM24_MAX).contains(&pcm_sample_24bit) {
            return Err(AudioClockSpecError::SubframeSampleOutOfRange {
                sample: pcm_sample_24bit,
            });
        }
        let sample_bits = (pcm_sample_24bit as u32) & 0x00FF_FFFF;
        let mut word = (preamble.to_nibble() as u32) | (sample_bits << 4);
        if validity {
            word |= 1 << 28;
        }
        if user_bit {
            word |= 1 << 29;
        }
        if channel_status_bit {
            word |= 1 << 30;
        }
        let payload_ones = (word >> 4).count_ones();
        if (payload_ones % 2) != 0 {
            word |= 1 << 31;
        }
        Ok(word)
    }

    pub fn unpack(raw: u32) -> Result<Self, AudioClockSpecError> {
        let preamble = SubframePreamble::from_nibble((raw & 0x0F) as u8)?;
        if !verify_subframe_even_parity(raw) {
            return Err(AudioClockSpecError::SubframeParityError { subframe: raw });
        }
        let unsigned_24 = (raw >> 4) & 0x00FF_FFFF;
        let signed_24 = if (unsigned_24 & 0x0080_0000) != 0 {
            (unsigned_24 | 0xFF00_0000) as i32
        } else {
            unsigned_24 as i32
        };
        Ok(Self {
            preamble,
            pcm_sample_24bit: signed_24,
            validity: (raw & (1 << 28)) != 0,
            user_bit: (raw & (1 << 29)) != 0,
            channel_status_bit: (raw & (1 << 30)) != 0,
            parity: (raw & (1 << 31)) != 0,
        })
    }
}

pub fn verify_subframe_even_parity(raw: u32) -> bool {
    ((raw >> 4).count_ones() % 2) == 0
}

pub fn extract_channel_status_from_subframes(
    subframes: &[u32; SUBFRAMES_PER_BLOCK],
) -> Result<[u8; CHANNEL_STATUS_BYTES], AudioClockSpecError> {
    let mut block = [0u8; CHANNEL_STATUS_BYTES];
    for (idx, &raw) in subframes.iter().enumerate() {
        let parsed = Subframe::unpack(raw)?;
        if idx == 0 && parsed.preamble != SubframePreamble::BlockStartB {
            return Err(AudioClockSpecError::InvalidBlockStartPreamble {
                found: parsed.preamble,
            });
        }
        if parsed.channel_status_bit {
            block[idx / 8] |= 1u8 << (idx % 8);
        }
    }
    Ok(block)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockSourceKind {
    InternalOscillator,
    WordClockBnc75Ohm,
    Aes3Input,
    SpdifInput,
    AdatOptical,
    PtpV2,
}

impl ClockSourceKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InternalOscillator => "内部晶振",
            Self::WordClockBnc75Ohm => "字时钟 75 欧姆同轴接口",
            Self::Aes3Input => "专业数字音频输入",
            Self::SpdifInput => "消费级数字音频输入",
            Self::AdatOptical => "光纤多通道数字音频输入",
            Self::PtpV2 => "精密时间协议网络时钟",
        }
    }

    pub fn supports_rate_multiplier(self, multiplier: ClockMultiplier) -> bool {
        match self {
            Self::InternalOscillator | Self::WordClockBnc75Ohm | Self::PtpV2 => true,
            Self::AdatOptical => true,
            Self::Aes3Input | Self::SpdifInput => multiplier == ClockMultiplier::X1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockMultiplier {
    X1,
    X2,
    X4,
}

impl ClockMultiplier {
    pub fn factor(self) -> u32 {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClockRole {
    Master,
    Slave { upstream_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockNode {
    pub id: String,
    pub source_kind: ClockSourceKind,
    pub sample_rate_hz: u32,
    pub role: ClockRole,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockTopologyAudit {
    pub master_id: String,
    pub max_depth: usize,
    pub node_multipliers: BTreeMap<String, ClockMultiplier>,
    pub topological_order: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ClockTopology {
    nodes: BTreeMap<String, ClockNode>,
}

impl ClockTopology {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
        }
    }

    pub fn add_node(&mut self, node: ClockNode) -> Result<(), AudioClockSpecError> {
        if node.sample_rate_hz == 0 {
            return Err(AudioClockSpecError::InvalidSampleRateHz {
                hz: node.sample_rate_hz,
            });
        }
        if self.nodes.contains_key(&node.id) {
            return Err(AudioClockSpecError::DuplicateClockNode { node_id: node.id });
        }
        self.nodes.insert(node.id.clone(), node);
        Ok(())
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn validate(&self) -> Result<ClockTopologyAudit, AudioClockSpecError> {
        let mut masters = Vec::new();
        for (id, node) in &self.nodes {
            match &node.role {
                ClockRole::Master => masters.push(id.clone()),
                ClockRole::Slave { upstream_id } => {
                    if !self.nodes.contains_key(upstream_id) {
                        return Err(AudioClockSpecError::UnknownClockNode {
                            node_id: upstream_id.clone(),
                        });
                    }
                }
            }
        }

        detect_clock_cycles(&self.nodes)?;

        if masters.is_empty() {
            return Err(AudioClockSpecError::MissingClockMaster);
        }
        if masters.len() > 1 {
            return Err(AudioClockSpecError::MultipleClockMasters { masters });
        }
        let master_id = masters[0].clone();

        let mut node_multipliers = BTreeMap::new();
        node_multipliers.insert(master_id.clone(), ClockMultiplier::X1);

        let mut depths = BTreeMap::new();
        depths.insert(master_id.clone(), 0usize);

        let mut remaining: BTreeSet<String> = self
            .nodes
            .keys()
            .filter(|id| *id != &master_id)
            .cloned()
            .collect();
        let mut topological_order = vec![master_id.clone()];

        while !remaining.is_empty() {
            let mut progressed = Vec::new();
            for id in &remaining {
                if let Some(node) = self.nodes.get(id)
                    && let ClockRole::Slave { upstream_id } = &node.role
                    && let Some(&parent_depth) = depths.get(upstream_id)
                {
                    let upstream = match self.nodes.get(upstream_id) {
                        Some(item) => item,
                        None => {
                            return Err(AudioClockSpecError::UnknownClockNode {
                                node_id: upstream_id.clone(),
                            });
                        }
                    };
                    let multiplier = validate_clock_multiplier(
                        upstream.sample_rate_hz,
                        node.sample_rate_hz,
                        node.source_kind,
                    )?;
                    node_multipliers.insert(id.clone(), multiplier);
                    depths.insert(id.clone(), parent_depth + 1);
                    progressed.push(id.clone());
                }
            }
            if progressed.is_empty() {
                detect_clock_cycles(&self.nodes)?;
                return Err(AudioClockSpecError::MissingClockMaster);
            }
            for id in progressed {
                remaining.remove(&id);
                topological_order.push(id);
            }
        }

        let max_depth = match depths.values().copied().max() {
            Some(v) => v,
            None => 0,
        };

        Ok(ClockTopologyAudit {
            master_id,
            max_depth,
            node_multipliers,
            topological_order,
        })
    }
}

pub fn validate_clock_multiplier(
    master_hz: u32,
    slave_hz: u32,
    source_kind: ClockSourceKind,
) -> Result<ClockMultiplier, AudioClockSpecError> {
    if master_hz == 0 {
        return Err(AudioClockSpecError::InvalidSampleRateHz { hz: master_hz });
    }
    if slave_hz == 0 {
        return Err(AudioClockSpecError::InvalidSampleRateHz { hz: slave_hz });
    }
    let multiplier = if slave_hz == master_hz {
        ClockMultiplier::X1
    } else if slave_hz == master_hz.saturating_mul(2) {
        ClockMultiplier::X2
    } else if slave_hz == master_hz.saturating_mul(4) {
        ClockMultiplier::X4
    } else {
        return Err(AudioClockSpecError::IncompatibleClockMultiplier {
            master_hz,
            slave_hz,
            source_kind,
        });
    };

    if !source_kind.supports_rate_multiplier(multiplier) {
        return Err(AudioClockSpecError::IncompatibleClockMultiplier {
            master_hz,
            slave_hz,
            source_kind,
        });
    }

    Ok(multiplier)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PllState {
    Unlocked,
    Acquiring,
    Locked,
    Holdover,
}

impl PllState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "失锁",
            Self::Acquiring => "捕获中",
            Self::Locked => "已锁定",
            Self::Holdover => "保持模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PllConfig {
    pub nominal_rate_hz: u32,
    pub lock_ppm_threshold: f64,
    pub unlock_ppm_threshold: f64,
    pub max_jitter_ns: f64,
    pub acquire_frames_required: u32,
    pub holdover_max_frames: u32,
    pub slip_phase_threshold_samples: f64,
}

impl PllConfig {
    pub fn validate(&self) -> Result<(), AudioClockSpecError> {
        if self.nominal_rate_hz == 0 {
            return Err(AudioClockSpecError::InvalidSampleRateHz {
                hz: self.nominal_rate_hz,
            });
        }
        if !self.lock_ppm_threshold.is_finite() || self.lock_ppm_threshold <= 0.0 {
            return Err(AudioClockSpecError::InvalidPllThreshold {
                detail_zh: "锁定频偏门限必须为正有限数值",
            });
        }
        if !self.unlock_ppm_threshold.is_finite()
            || self.unlock_ppm_threshold < self.lock_ppm_threshold
        {
            return Err(AudioClockSpecError::InvalidPllThreshold {
                detail_zh: "失锁频偏门限不得小于锁定频偏门限",
            });
        }
        if !self.max_jitter_ns.is_finite() || self.max_jitter_ns <= 0.0 {
            return Err(AudioClockSpecError::InvalidPllThreshold {
                detail_zh: "最大抖动门限必须为正有限数值",
            });
        }
        if self.acquire_frames_required == 0 {
            return Err(AudioClockSpecError::InvalidPllThreshold {
                detail_zh: "锁定捕获所需连续帧数必须大于 0",
            });
        }
        if !self.slip_phase_threshold_samples.is_finite()
            || self.slip_phase_threshold_samples <= 0.0
        {
            return Err(AudioClockSpecError::InvalidPllThreshold {
                detail_zh: "滑帧相位门限必须为正有限数值",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PllMeasurement {
    pub measured_rate_hz: f64,
    pub jitter_ns: f64,
    pub phase_error_samples: f64,
    pub signal_present: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PllTransition {
    pub previous_state: PllState,
    pub current_state: PllState,
    pub ppm_offset: f64,
    pub slip_detected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockHealthGrade {
    Healthy,
    Degraded,
    Critical,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockHealthAudit {
    pub state: PllState,
    pub grade: ClockHealthGrade,
    pub last_ppm_offset: f64,
    pub peak_abs_ppm_offset: f64,
    pub mean_abs_ppm_offset: f64,
    pub peak_jitter_ns: f64,
    pub mean_jitter_ns: f64,
    pub slip_count: u64,
    pub lock_transitions: u64,
    pub unlock_transitions: u64,
    pub observations: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct ClockPllMonitor {
    config: PllConfig,
    state: PllState,
    good_streak: u32,
    holdover_frames: u32,
    slip_count: u64,
    observations: u64,
    last_ppm_offset: f64,
    peak_abs_ppm_offset: f64,
    sum_abs_ppm: f64,
    peak_jitter_ns: f64,
    sum_jitter_ns: f64,
    lock_transitions: u64,
    unlock_transitions: u64,
}

impl ClockPllMonitor {
    pub fn new(config: PllConfig) -> Result<Self, AudioClockSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            state: PllState::Unlocked,
            good_streak: 0,
            holdover_frames: 0,
            slip_count: 0,
            observations: 0,
            last_ppm_offset: 0.0,
            peak_abs_ppm_offset: 0.0,
            sum_abs_ppm: 0.0,
            peak_jitter_ns: 0.0,
            sum_jitter_ns: 0.0,
            lock_transitions: 0,
            unlock_transitions: 0,
        })
    }

    pub fn state(&self) -> PllState {
        self.state
    }

    pub fn slip_count(&self) -> u64 {
        self.slip_count
    }

    pub fn observe(
        &mut self,
        measurement: PllMeasurement,
    ) -> Result<PllTransition, AudioClockSpecError> {
        if !measurement.measured_rate_hz.is_finite() || measurement.measured_rate_hz < 0.0 {
            return Err(AudioClockSpecError::NonFiniteMeasurement {
                field_zh: "实测采样率",
            });
        }
        if !measurement.jitter_ns.is_finite() || measurement.jitter_ns < 0.0 {
            return Err(AudioClockSpecError::NonFiniteMeasurement {
                field_zh: "时钟抖动",
            });
        }
        if !measurement.phase_error_samples.is_finite() {
            return Err(AudioClockSpecError::NonFiniteMeasurement {
                field_zh: "相位误差",
            });
        }

        let ppm_offset = if measurement.signal_present {
            compute_ppm_offset(self.config.nominal_rate_hz, measurement.measured_rate_hz)?
        } else {
            0.0
        };
        let abs_ppm = ppm_offset.abs();

        self.observations = self.observations.saturating_add(1);
        self.last_ppm_offset = ppm_offset;
        if abs_ppm > self.peak_abs_ppm_offset {
            self.peak_abs_ppm_offset = abs_ppm;
        }
        self.sum_abs_ppm += abs_ppm;
        if measurement.jitter_ns > self.peak_jitter_ns {
            self.peak_jitter_ns = measurement.jitter_ns;
        }
        self.sum_jitter_ns += measurement.jitter_ns;

        let slip_detected =
            measurement.phase_error_samples.abs() >= self.config.slip_phase_threshold_samples;
        if slip_detected {
            self.slip_count = self.slip_count.saturating_add(1);
        }

        let within_lock = measurement.signal_present
            && abs_ppm <= self.config.lock_ppm_threshold
            && measurement.jitter_ns <= self.config.max_jitter_ns;
        let within_hold = measurement.signal_present
            && abs_ppm <= self.config.unlock_ppm_threshold
            && measurement.jitter_ns <= self.config.max_jitter_ns;

        let previous_state = self.state;
        match self.state {
            PllState::Unlocked => {
                if within_lock {
                    self.good_streak = 1;
                    if self.good_streak >= self.config.acquire_frames_required {
                        self.state = PllState::Locked;
                        self.lock_transitions = self.lock_transitions.saturating_add(1);
                    } else {
                        self.state = PllState::Acquiring;
                    }
                } else {
                    self.good_streak = 0;
                }
            }
            PllState::Acquiring => {
                if within_lock {
                    self.good_streak = self.good_streak.saturating_add(1);
                    if self.good_streak >= self.config.acquire_frames_required {
                        self.state = PllState::Locked;
                        self.lock_transitions = self.lock_transitions.saturating_add(1);
                    }
                } else {
                    self.good_streak = 0;
                    self.state = PllState::Unlocked;
                }
            }
            PllState::Locked => {
                if !within_hold {
                    self.good_streak = 0;
                    if self.config.holdover_max_frames > 0 {
                        self.state = PllState::Holdover;
                        self.holdover_frames = 1;
                    } else {
                        self.state = PllState::Unlocked;
                        self.unlock_transitions = self.unlock_transitions.saturating_add(1);
                    }
                }
            }
            PllState::Holdover => {
                if within_lock {
                    self.holdover_frames = 0;
                    self.state = PllState::Locked;
                    self.lock_transitions = self.lock_transitions.saturating_add(1);
                } else {
                    self.holdover_frames = self.holdover_frames.saturating_add(1);
                    if self.holdover_frames > self.config.holdover_max_frames {
                        self.holdover_frames = 0;
                        self.state = PllState::Unlocked;
                        self.unlock_transitions = self.unlock_transitions.saturating_add(1);
                    }
                }
            }
        }

        Ok(PllTransition {
            previous_state,
            current_state: self.state,
            ppm_offset,
            slip_detected,
        })
    }

    pub fn audit_health(&self) -> ClockHealthAudit {
        let denom = if self.observations == 0 {
            1.0
        } else {
            self.observations as f64
        };
        let mean_abs_ppm_offset = self.sum_abs_ppm / denom;
        let mean_jitter_ns = self.sum_jitter_ns / denom;

        let grade = match self.state {
            PllState::Locked => {
                if self.slip_count == 0 && self.peak_jitter_ns <= self.config.max_jitter_ns {
                    ClockHealthGrade::Healthy
                } else {
                    ClockHealthGrade::Degraded
                }
            }
            PllState::Holdover | PllState::Acquiring => ClockHealthGrade::Degraded,
            PllState::Unlocked => ClockHealthGrade::Critical,
        };

        let grade_zh = match grade {
            ClockHealthGrade::Healthy => "健康",
            ClockHealthGrade::Degraded => "降级",
            ClockHealthGrade::Critical => "严重异常",
        };

        let summary_zh = format!(
            "时钟状态：{}（评估等级：{}），累计观测 {} 帧，滑帧 {} 次，峰值频偏 {:.2} 百万分比，峰值抖动 {:.2} 纳秒",
            self.state.label_zh(),
            grade_zh,
            self.observations,
            self.slip_count,
            self.peak_abs_ppm_offset,
            self.peak_jitter_ns
        );

        ClockHealthAudit {
            state: self.state,
            grade,
            last_ppm_offset: self.last_ppm_offset,
            peak_abs_ppm_offset: self.peak_abs_ppm_offset,
            mean_abs_ppm_offset,
            peak_jitter_ns: self.peak_jitter_ns,
            mean_jitter_ns,
            slip_count: self.slip_count,
            lock_transitions: self.lock_transitions,
            unlock_transitions: self.unlock_transitions,
            observations: self.observations,
            summary_zh,
        }
    }
}

pub fn compute_ppm_offset(
    nominal_rate_hz: u32,
    measured_rate_hz: f64,
) -> Result<f64, AudioClockSpecError> {
    if nominal_rate_hz == 0 {
        return Err(AudioClockSpecError::InvalidSampleRateHz {
            hz: nominal_rate_hz,
        });
    }
    if !measured_rate_hz.is_finite() || measured_rate_hz < 0.0 {
        return Err(AudioClockSpecError::NonFiniteMeasurement {
            field_zh: "实测采样率",
        });
    }
    let nominal = nominal_rate_hz as f64;
    Ok(((measured_rate_hz - nominal) / nominal) * 1_000_000.0)
}

fn validate_ascii_tag(bytes: &[u8; 4], field_zh: &'static str) -> Result<(), AudioClockSpecError> {
    for (index, &byte) in bytes.iter().enumerate() {
        if !(0x20..=0x7E).contains(&byte) && byte != 0x00 {
            return Err(AudioClockSpecError::InvalidAsciiTag {
                field_zh,
                index,
                byte,
            });
        }
    }
    Ok(())
}

fn encode_aes3_sample_rate(rate: NominalSampleRate) -> (u8, u8) {
    match rate {
        NominalSampleRate::NotIndicated => (0b00, 0b0000),
        NominalSampleRate::Hz48000 => (0b01, 0b0000),
        NominalSampleRate::Hz44100 => (0b10, 0b0000),
        NominalSampleRate::Hz32000 => (0b11, 0b0000),
        NominalSampleRate::Hz96000 => (0b00, 0b0010),
        NominalSampleRate::Hz192000 => (0b00, 0b0011),
        NominalSampleRate::Hz88200 => (0b00, 0b1010),
        NominalSampleRate::Hz176400 => (0b00, 0b1011),
    }
}

fn decode_aes3_sample_rate(sr_b0: u8, sr_b4: u8) -> Result<NominalSampleRate, AudioClockSpecError> {
    if sr_b4 != 0b0000 {
        return match sr_b4 {
            0b0001 => Ok(NominalSampleRate::Hz48000),
            0b0010 => Ok(NominalSampleRate::Hz96000),
            0b0011 => Ok(NominalSampleRate::Hz192000),
            0b0100 => Ok(NominalSampleRate::Hz32000),
            0b1000 => Ok(NominalSampleRate::Hz44100),
            0b1010 => Ok(NominalSampleRate::Hz88200),
            0b1011 => Ok(NominalSampleRate::Hz176400),
            _ => Err(AudioClockSpecError::UnsupportedSampleRateCode {
                byte0_bits: sr_b0,
                byte4_bits: sr_b4,
            }),
        };
    }
    match sr_b0 {
        0b00 => Ok(NominalSampleRate::NotIndicated),
        0b01 => Ok(NominalSampleRate::Hz48000),
        0b10 => Ok(NominalSampleRate::Hz44100),
        0b11 => Ok(NominalSampleRate::Hz32000),
        _ => Err(AudioClockSpecError::UnsupportedSampleRateCode {
            byte0_bits: sr_b0,
            byte4_bits: sr_b4,
        }),
    }
}

fn encode_aes3_word_length(
    aux_usage: AuxBitsUsage,
    word_length: SampleWordLength,
) -> Result<(u8, u8), AudioClockSpecError> {
    let aux_code = match aux_usage {
        AuxBitsUsage::Max20BitAudio => 0b000,
        AuxBitsUsage::Max24BitAudio => 0b001,
        AuxBitsUsage::AuxCoordinated => 0b010,
    };

    let len_code = match (aux_usage, word_length) {
        (_, SampleWordLength::NotIndicated) => 0b000,
        (AuxBitsUsage::Max20BitAudio | AuxBitsUsage::AuxCoordinated, SampleWordLength::Bits20) => {
            0b101
        }
        (AuxBitsUsage::Max20BitAudio | AuxBitsUsage::AuxCoordinated, SampleWordLength::Bits19) => {
            0b110
        }
        (AuxBitsUsage::Max20BitAudio | AuxBitsUsage::AuxCoordinated, SampleWordLength::Bits18) => {
            0b010
        }
        (AuxBitsUsage::Max20BitAudio | AuxBitsUsage::AuxCoordinated, SampleWordLength::Bits17) => {
            0b100
        }
        (AuxBitsUsage::Max20BitAudio | AuxBitsUsage::AuxCoordinated, SampleWordLength::Bits16) => {
            0b001
        }
        (AuxBitsUsage::Max24BitAudio, SampleWordLength::Bits24) => 0b101,
        (AuxBitsUsage::Max24BitAudio, SampleWordLength::Bits23) => 0b110,
        (AuxBitsUsage::Max24BitAudio, SampleWordLength::Bits22) => 0b010,
        (AuxBitsUsage::Max24BitAudio, SampleWordLength::Bits21) => 0b100,
        (AuxBitsUsage::Max24BitAudio, SampleWordLength::Bits20) => 0b001,
        _ => {
            return Err(AudioClockSpecError::InvalidWordLengthEncoding {
                aux_bits: aux_code,
                length_code: match word_length.as_bits() {
                    Some(bits) => bits,
                    None => 0,
                },
            });
        }
    };

    Ok((aux_code, len_code))
}

fn decode_aes3_word_length(
    aux_bits: u8,
    length_code: u8,
) -> Result<(AuxBitsUsage, SampleWordLength), AudioClockSpecError> {
    let aux_usage = match aux_bits {
        0b000 => AuxBitsUsage::Max20BitAudio,
        0b001 => AuxBitsUsage::Max24BitAudio,
        0b010 => AuxBitsUsage::AuxCoordinated,
        _ => {
            return Err(AudioClockSpecError::InvalidWordLengthEncoding {
                aux_bits,
                length_code,
            });
        }
    };

    let word_length = match (aux_usage, length_code) {
        (_, 0b000) => SampleWordLength::NotIndicated,
        (AuxBitsUsage::Max20BitAudio | AuxBitsUsage::AuxCoordinated, 0b101) => {
            SampleWordLength::Bits20
        }
        (AuxBitsUsage::Max20BitAudio | AuxBitsUsage::AuxCoordinated, 0b110) => {
            SampleWordLength::Bits19
        }
        (AuxBitsUsage::Max20BitAudio | AuxBitsUsage::AuxCoordinated, 0b010) => {
            SampleWordLength::Bits18
        }
        (AuxBitsUsage::Max20BitAudio | AuxBitsUsage::AuxCoordinated, 0b100) => {
            SampleWordLength::Bits17
        }
        (AuxBitsUsage::Max20BitAudio | AuxBitsUsage::AuxCoordinated, 0b001) => {
            SampleWordLength::Bits16
        }
        (AuxBitsUsage::Max24BitAudio, 0b101) => SampleWordLength::Bits24,
        (AuxBitsUsage::Max24BitAudio, 0b110) => SampleWordLength::Bits23,
        (AuxBitsUsage::Max24BitAudio, 0b010) => SampleWordLength::Bits22,
        (AuxBitsUsage::Max24BitAudio, 0b100) => SampleWordLength::Bits21,
        (AuxBitsUsage::Max24BitAudio, 0b001) => SampleWordLength::Bits20,
        _ => {
            return Err(AudioClockSpecError::InvalidWordLengthEncoding {
                aux_bits,
                length_code,
            });
        }
    };

    Ok((aux_usage, word_length))
}

fn encode_spdif_sample_rate(rate: NominalSampleRate) -> u8 {
    match rate {
        NominalSampleRate::Hz44100 => 0b0000,
        NominalSampleRate::NotIndicated => 0b0001,
        NominalSampleRate::Hz48000 => 0b0010,
        NominalSampleRate::Hz32000 => 0b0011,
        NominalSampleRate::Hz88200 => 0b1000,
        NominalSampleRate::Hz96000 => 0b1010,
        NominalSampleRate::Hz176400 => 0b1100,
        NominalSampleRate::Hz192000 => 0b1110,
    }
}

fn decode_spdif_sample_rate(code: u8) -> Result<NominalSampleRate, AudioClockSpecError> {
    match code {
        0b0000 => Ok(NominalSampleRate::Hz44100),
        0b0001 => Ok(NominalSampleRate::NotIndicated),
        0b0010 => Ok(NominalSampleRate::Hz48000),
        0b0011 => Ok(NominalSampleRate::Hz32000),
        0b1000 => Ok(NominalSampleRate::Hz88200),
        0b1010 => Ok(NominalSampleRate::Hz96000),
        0b1100 => Ok(NominalSampleRate::Hz176400),
        0b1110 => Ok(NominalSampleRate::Hz192000),
        other => Err(AudioClockSpecError::InvalidConsumerSampleRateCode { code: other }),
    }
}

fn encode_spdif_word_length(word_length: SampleWordLength) -> u8 {
    match word_length {
        SampleWordLength::NotIndicated => 0b0000,
        SampleWordLength::Bits16 => 0b0010,
        SampleWordLength::Bits17 => 0b1100,
        SampleWordLength::Bits18 => 0b0100,
        SampleWordLength::Bits19 => 0b1000,
        SampleWordLength::Bits20 => 0b1010,
        SampleWordLength::Bits21 => 0b1101,
        SampleWordLength::Bits22 => 0b0101,
        SampleWordLength::Bits23 => 0b1001,
        SampleWordLength::Bits24 => 0b1011,
    }
}

fn decode_spdif_word_length(code: u8) -> Result<SampleWordLength, AudioClockSpecError> {
    match code {
        0b0000 | 0b0001 => Ok(SampleWordLength::NotIndicated),
        0b0010 => Ok(SampleWordLength::Bits16),
        0b1100 => Ok(SampleWordLength::Bits17),
        0b0100 => Ok(SampleWordLength::Bits18),
        0b1000 => Ok(SampleWordLength::Bits19),
        0b1010 | 0b0011 => Ok(SampleWordLength::Bits20),
        0b1101 => Ok(SampleWordLength::Bits21),
        0b0101 => Ok(SampleWordLength::Bits22),
        0b1001 => Ok(SampleWordLength::Bits23),
        0b1011 => Ok(SampleWordLength::Bits24),
        other => Err(AudioClockSpecError::InvalidWordLengthEncoding {
            aux_bits: other & 0x01,
            length_code: (other >> 1) & 0x07,
        }),
    }
}

fn detect_clock_cycles(nodes: &BTreeMap<String, ClockNode>) -> Result<(), AudioClockSpecError> {
    let mut visited = BTreeSet::new();
    for start_id in nodes.keys() {
        if visited.contains(start_id) {
            continue;
        }
        let mut path = Vec::new();
        let mut in_path = BTreeMap::new();
        let mut current = start_id.clone();

        loop {
            if let Some(&cycle_start) = in_path.get(&current) {
                let mut cycle = path[cycle_start..].to_vec();
                cycle.push(current);
                return Err(AudioClockSpecError::ClockLoopDetected { cycle });
            }
            if visited.contains(&current) {
                break;
            }
            in_path.insert(current.clone(), path.len());
            path.push(current.clone());

            match nodes.get(&current) {
                Some(ClockNode {
                    role: ClockRole::Slave { upstream_id },
                    ..
                }) => {
                    current = upstream_id.clone();
                }
                _ => break,
            }
        }

        for id in path {
            visited.insert(id);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
