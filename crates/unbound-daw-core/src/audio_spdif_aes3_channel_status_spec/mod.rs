use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const CHANNEL_STATUS_BYTE_LEN: usize = 24;
const CHANNEL_STATUS_BIT_LEN: usize = 192;
const AES3_CRC8_POLY: u8 = 0x1D;
const AES3_CRC8_INIT: u8 = 0xFF;

const PREAMBLE_B_AFTER_ZERO: u8 = 0b1110_1000;
const PREAMBLE_B_AFTER_ONE: u8 = 0b0001_0111;
const PREAMBLE_M_AFTER_ZERO: u8 = 0b1110_0010;
const PREAMBLE_M_AFTER_ONE: u8 = 0b0001_1101;
const PREAMBLE_W_AFTER_ZERO: u8 = 0b1110_0100;
const PREAMBLE_W_AFTER_ONE: u8 = 0b0001_1011;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelStatusError {
    InvalidBlockLength {
        found: usize,
        required: usize,
    },
    UnsupportedChannelStatusMode {
        mode_bits: u8,
    },
    CrcMismatch {
        computed: u8,
        found: u8,
    },
    InvalidSampleWordLength {
        max_24_bit: bool,
        raw_code: u8,
    },
    InvalidSubframePreamble {
        raw_ui: u8,
        prev_level: bool,
    },
    BiphaseMarkViolation {
        slot_index: u8,
    },
    SubframeParityError {
        expected_parity: bool,
        actual_parity: bool,
    },
    UnexpectedPreambleSequence {
        expected: SubframePreamble,
        actual: SubframePreamble,
        frame_index: u16,
    },
    NonAsciiChannelLabel {
        field_name: &'static str,
    },
}

impl fmt::Display for ChannelStatusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBlockLength { found, required } => {
                write!(
                    f,
                    "通道状态块字节长度无效：收到 {} 字节，要求恰好 {} 字节",
                    found, required
                )
            }
            Self::UnsupportedChannelStatusMode { mode_bits } => {
                write!(f, "不支持的消费级通道状态模式编码：{}", mode_bits)
            }
            Self::CrcMismatch { computed, found } => {
                write!(
                    f,
                    "专业级 AES3 通道状态块 CRC-8 校验失败：计算值为 0x{:02X}，实际字节 23 为 0x{:02X}",
                    computed, found
                )
            }
            Self::InvalidSampleWordLength {
                max_24_bit,
                raw_code,
            } => {
                let cap = if *max_24_bit { 24 } else { 20 };
                write!(
                    f,
                    "采样字长编码无效：最大字长 {} 位模式下遇到未定义编码 0b{:03b}",
                    cap, raw_code
                )
            }
            Self::InvalidSubframePreamble { raw_ui, prev_level } => {
                let prev = if *prev_level { 1 } else { 0 };
                write!(
                    f,
                    "子帧前导码非法：前一位电平为 {}，收到 8 单元序列 0b{:08b}",
                    prev, raw_ui
                )
            }
            Self::BiphaseMarkViolation { slot_index } => {
                write!(f, "双相标码边界跳变违例：发生在时间槽 {}", slot_index)
            }
            Self::SubframeParityError {
                expected_parity,
                actual_parity,
            } => {
                let exp = if *expected_parity { 1 } else { 0 };
                let act = if *actual_parity { 1 } else { 0 };
                write!(f, "子帧偶校验失败：期望校验位 {}，实际校验位 {}", exp, act)
            }
            Self::UnexpectedPreambleSequence {
                expected,
                actual,
                frame_index,
            } => {
                write!(
                    f,
                    "子帧前导码同步边界错位：第 {} 帧期望前导码 {:?}，实际收到 {:?}",
                    frame_index, expected, actual
                )
            }
            Self::NonAsciiChannelLabel { field_name } => {
                write!(f, "专业级通道标签包含非可见 ASCII 字符：{}", field_name)
            }
        }
    }
}

impl std::error::Error for ChannelStatusError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelStatusFormat {
    ConsumerSpdif,
    ProfessionalAes3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioContentType {
    LinearPcm,
    NonPcmData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SamplingFrequency {
    NotIndicated,
    Hz22050,
    Hz24000,
    Hz32000,
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
    Hz768000,
    UserDefined,
    Reserved(u8),
}

impl SamplingFrequency {
    pub fn to_hz(self) -> Option<u32> {
        match self {
            Self::Hz22050 => Some(22_050),
            Self::Hz24000 => Some(24_000),
            Self::Hz32000 => Some(32_000),
            Self::Hz44100 => Some(44_100),
            Self::Hz48000 => Some(48_000),
            Self::Hz88200 => Some(88_200),
            Self::Hz96000 => Some(96_000),
            Self::Hz176400 => Some(176_400),
            Self::Hz192000 => Some(192_000),
            Self::Hz768000 => Some(768_000),
            Self::NotIndicated | Self::UserDefined | Self::Reserved(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WordLengthSpec {
    NotIndicated { max_bits: u8 },
    Exact { max_bits: u8, active_bits: u8 },
}

impl WordLengthSpec {
    pub fn max_bits(self) -> u8 {
        match self {
            Self::NotIndicated { max_bits } | Self::Exact { max_bits, .. } => max_bits,
        }
    }

    pub fn active_bits(self) -> Option<u8> {
        match self {
            Self::NotIndicated { .. } => None,
            Self::Exact { active_bits, .. } => Some(active_bits),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConsumerPreEmphasis {
    NoneTwoChannel,
    PreEmphasis50Us15UsTwoChannel,
    NoneFourChannel,
    PreEmphasis50Us15UsFourChannel,
    Reserved(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProfessionalPreEmphasis {
    NotIndicated,
    None,
    PreEmphasis50Us15Us,
    CcittJ17,
    Reserved(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConsumerClockAccuracy {
    Level2Normal,
    Level1High,
    Level3VariablePitch,
    InterfaceFrameRateNotMatched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScmsCopyPolicy {
    CopyPermittedUnlimited,
    CopyOncePermitted,
    CopyProhibited,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScmsStatus {
    pub copyright_asserted: bool,
    pub l_bit_original: bool,
    pub category_code: u8,
    pub policy: ScmsCopyPolicy,
}

impl ScmsStatus {
    pub fn from_bits(copyright_free_bit: bool, l_bit: bool, category_code: u8) -> Self {
        let copyright_asserted = !copyright_free_bit;
        let policy = if !copyright_asserted {
            ScmsCopyPolicy::CopyPermittedUnlimited
        } else if l_bit {
            ScmsCopyPolicy::CopyOncePermitted
        } else {
            ScmsCopyPolicy::CopyProhibited
        };
        Self {
            copyright_asserted,
            l_bit_original: l_bit,
            category_code: category_code & 0x7F,
            policy,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProfessionalChannelMode {
    NotIndicated,
    TwoChannel,
    SingleChannelMono,
    PrimarySecondary,
    Stereophonic,
    Reserved(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProfessionalUserBitsMode {
    Default,
    Block192Bit,
    PacketSystem,
    UserDefined,
    Reserved(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DigitalAudioReference {
    NotReference,
    Grade1,
    Grade2,
    Reserved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsumerChannelStatus {
    pub content_type: AudioContentType,
    pub pre_emphasis: ConsumerPreEmphasis,
    pub scms: ScmsStatus,
    pub source_number: u8,
    pub channel_number: u8,
    pub sampling_frequency: SamplingFrequency,
    pub clock_accuracy: ConsumerClockAccuracy,
    pub word_length: WordLengthSpec,
    pub original_sampling_frequency_code: u8,
    pub raw_tail: [u8; 19],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfessionalChannelStatus {
    pub content_type: AudioContentType,
    pub pre_emphasis: ProfessionalPreEmphasis,
    pub source_locked: bool,
    pub sampling_frequency: SamplingFrequency,
    pub frequency_pull_down: bool,
    pub channel_mode: ProfessionalChannelMode,
    pub user_bits_mode: ProfessionalUserBitsMode,
    pub aux_bits_usage: u8,
    pub word_length: WordLengthSpec,
    pub alignment_level_code: u8,
    pub multi_channel_byte: u8,
    pub reference_signal: DigitalAudioReference,
    pub channel_origin: [u8; 4],
    pub channel_destination: [u8; 4],
    pub local_sample_address: u32,
    pub time_of_day_address: u32,
    pub reliability_flags: u8,
    pub crc8: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelStatusBlock {
    Consumer(ConsumerChannelStatus),
    Professional(ProfessionalChannelStatus),
}

impl ChannelStatusBlock {
    pub fn format(&self) -> ChannelStatusFormat {
        match self {
            Self::Consumer(_) => ChannelStatusFormat::ConsumerSpdif,
            Self::Professional(_) => ChannelStatusFormat::ProfessionalAes3,
        }
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ChannelStatusError> {
        if bytes.len() != CHANNEL_STATUS_BYTE_LEN {
            return Err(ChannelStatusError::InvalidBlockLength {
                found: bytes.len(),
                required: CHANNEL_STATUS_BYTE_LEN,
            });
        }
        let mut block = [0u8; CHANNEL_STATUS_BYTE_LEN];
        block.copy_from_slice(bytes);
        if (block[0] & 0x01) == 0 {
            decode_consumer_block(&block).map(Self::Consumer)
        } else {
            decode_professional_block(&block).map(Self::Professional)
        }
    }

    pub fn encode(&self) -> Result<[u8; 24], ChannelStatusError> {
        match self {
            Self::Consumer(status) => encode_consumer_block(status),
            Self::Professional(status) => encode_professional_block(status),
        }
    }
}

pub fn compute_aes3_crc8(payload: &[u8; 23]) -> u8 {
    let mut crc = AES3_CRC8_INIT;
    for &byte in payload {
        for bit_idx in 0..8 {
            let input_bit = (byte >> bit_idx) & 1;
            let msb = (crc >> 7) & 1;
            crc <<= 1;
            if (msb ^ input_bit) != 0 {
                crc ^= AES3_CRC8_POLY;
            }
        }
    }
    crc.reverse_bits()
}

pub fn verify_aes3_crc8(block: &[u8; 24]) -> Result<(), ChannelStatusError> {
    let mut payload = [0u8; 23];
    payload.copy_from_slice(&block[..23]);
    let computed = compute_aes3_crc8(&payload);
    if computed != block[23] {
        return Err(ChannelStatusError::CrcMismatch {
            computed,
            found: block[23],
        });
    }
    let mut residue = AES3_CRC8_INIT;
    for &byte in block {
        for bit_idx in 0..8 {
            let input_bit = (byte >> bit_idx) & 1;
            let msb = (residue >> 7) & 1;
            residue <<= 1;
            if (msb ^ input_bit) != 0 {
                residue ^= AES3_CRC8_POLY;
            }
        }
    }
    if residue != 0 {
        return Err(ChannelStatusError::CrcMismatch {
            computed,
            found: block[23],
        });
    }
    Ok(())
}

fn decode_word_length(max_24_bit: bool, code: u8) -> Result<WordLengthSpec, ChannelStatusError> {
    let max_bits = if max_24_bit { 24 } else { 20 };
    let active_bits = match (max_24_bit, code & 0x07) {
        (_, 0b000) => return Ok(WordLengthSpec::NotIndicated { max_bits }),
        (false, 0b001) => 16,
        (false, 0b010) => 18,
        (false, 0b100) => 19,
        (false, 0b101) => 20,
        (false, 0b110) => 17,
        (true, 0b001) => 20,
        (true, 0b010) => 22,
        (true, 0b100) => 23,
        (true, 0b101) => 24,
        (true, 0b110) => 21,
        (_, raw) => {
            return Err(ChannelStatusError::InvalidSampleWordLength {
                max_24_bit,
                raw_code: raw,
            });
        }
    };
    Ok(WordLengthSpec::Exact {
        max_bits,
        active_bits,
    })
}

fn encode_word_length(spec: WordLengthSpec) -> Result<(bool, u8), ChannelStatusError> {
    match spec {
        WordLengthSpec::NotIndicated { max_bits } => match max_bits {
            20 => Ok((false, 0b000)),
            24 => Ok((true, 0b000)),
            other => Err(ChannelStatusError::InvalidSampleWordLength {
                max_24_bit: other > 20,
                raw_code: 0b111,
            }),
        },
        WordLengthSpec::Exact {
            max_bits,
            active_bits,
        } => match (max_bits, active_bits) {
            (20, 16) => Ok((false, 0b001)),
            (20, 17) => Ok((false, 0b110)),
            (20, 18) => Ok((false, 0b010)),
            (20, 19) => Ok((false, 0b100)),
            (20, 20) => Ok((false, 0b101)),
            (24, 20) => Ok((true, 0b001)),
            (24, 21) => Ok((true, 0b110)),
            (24, 22) => Ok((true, 0b010)),
            (24, 23) => Ok((true, 0b100)),
            (24, 24) => Ok((true, 0b101)),
            _ => Err(ChannelStatusError::InvalidSampleWordLength {
                max_24_bit: max_bits > 20,
                raw_code: 0b111,
            }),
        },
    }
}

fn decode_consumer_sampling_frequency(nibble: u8) -> SamplingFrequency {
    match nibble & 0x0F {
        0x0 => SamplingFrequency::Hz44100,
        0x1 => SamplingFrequency::NotIndicated,
        0x2 => SamplingFrequency::Hz48000,
        0x3 => SamplingFrequency::Hz32000,
        0x4 => SamplingFrequency::Hz22050,
        0x6 => SamplingFrequency::Hz24000,
        0x8 => SamplingFrequency::Hz88200,
        0x9 => SamplingFrequency::Hz768000,
        0xA => SamplingFrequency::Hz96000,
        0xC => SamplingFrequency::Hz176400,
        0xE => SamplingFrequency::Hz192000,
        other => SamplingFrequency::Reserved(other),
    }
}

fn encode_consumer_sampling_frequency(freq: SamplingFrequency) -> u8 {
    match freq {
        SamplingFrequency::Hz44100 => 0x0,
        SamplingFrequency::NotIndicated => 0x1,
        SamplingFrequency::Hz48000 => 0x2,
        SamplingFrequency::Hz32000 => 0x3,
        SamplingFrequency::Hz22050 => 0x4,
        SamplingFrequency::Hz24000 => 0x6,
        SamplingFrequency::Hz88200 => 0x8,
        SamplingFrequency::Hz768000 => 0x9,
        SamplingFrequency::Hz96000 => 0xA,
        SamplingFrequency::Hz176400 => 0xC,
        SamplingFrequency::Hz192000 => 0xE,
        SamplingFrequency::UserDefined => 0x1,
        SamplingFrequency::Reserved(code) => code & 0x0F,
    }
}

fn decode_consumer_block(block: &[u8; 24]) -> Result<ConsumerChannelStatus, ChannelStatusError> {
    let mode_bits = (block[0] >> 6) & 0x03;
    if mode_bits != 0 {
        return Err(ChannelStatusError::UnsupportedChannelStatusMode { mode_bits });
    }
    let content_type = if (block[0] & 0x02) == 0 {
        AudioContentType::LinearPcm
    } else {
        AudioContentType::NonPcmData
    };
    let copyright_free = (block[0] & 0x04) != 0;
    let pre_emphasis = match (block[0] >> 3) & 0x07 {
        0b000 => ConsumerPreEmphasis::NoneTwoChannel,
        0b001 => ConsumerPreEmphasis::PreEmphasis50Us15UsTwoChannel,
        0b010 => ConsumerPreEmphasis::NoneFourChannel,
        0b011 => ConsumerPreEmphasis::PreEmphasis50Us15UsFourChannel,
        other => ConsumerPreEmphasis::Reserved(other),
    };
    let category_code = block[1] & 0x7F;
    let l_bit = (block[1] & 0x80) != 0;
    let scms = ScmsStatus::from_bits(copyright_free, l_bit, category_code);

    let source_number = block[2] & 0x0F;
    let channel_number = (block[2] >> 4) & 0x0F;

    let sampling_frequency = decode_consumer_sampling_frequency(block[3] & 0x0F);
    let clock_accuracy = match (block[3] >> 4) & 0x03 {
        0b00 => ConsumerClockAccuracy::Level2Normal,
        0b01 => ConsumerClockAccuracy::Level1High,
        0b10 => ConsumerClockAccuracy::Level3VariablePitch,
        _ => ConsumerClockAccuracy::InterfaceFrameRateNotMatched,
    };

    let max_24_bit = (block[4] & 0x01) != 0;
    let word_length_code = (block[4] >> 1) & 0x07;
    let word_length = decode_word_length(max_24_bit, word_length_code)?;
    let original_sampling_frequency_code = (block[4] >> 4) & 0x0F;

    let mut raw_tail = [0u8; 19];
    raw_tail.copy_from_slice(&block[5..24]);

    Ok(ConsumerChannelStatus {
        content_type,
        pre_emphasis,
        scms,
        source_number,
        channel_number,
        sampling_frequency,
        clock_accuracy,
        word_length,
        original_sampling_frequency_code,
        raw_tail,
    })
}

fn encode_consumer_block(status: &ConsumerChannelStatus) -> Result<[u8; 24], ChannelStatusError> {
    let mut block = [0u8; 24];
    let mut byte0 = 0u8;
    if status.content_type == AudioContentType::NonPcmData {
        byte0 |= 0x02;
    }
    if !status.scms.copyright_asserted {
        byte0 |= 0x04;
    }
    let emph_bits = match status.pre_emphasis {
        ConsumerPreEmphasis::NoneTwoChannel => 0b000,
        ConsumerPreEmphasis::PreEmphasis50Us15UsTwoChannel => 0b001,
        ConsumerPreEmphasis::NoneFourChannel => 0b010,
        ConsumerPreEmphasis::PreEmphasis50Us15UsFourChannel => 0b011,
        ConsumerPreEmphasis::Reserved(raw) => raw & 0x07,
    };
    byte0 |= emph_bits << 3;
    block[0] = byte0;

    let mut byte1 = status.scms.category_code & 0x7F;
    if status.scms.l_bit_original {
        byte1 |= 0x80;
    }
    block[1] = byte1;

    block[2] = (status.source_number & 0x0F) | ((status.channel_number & 0x0F) << 4);

    let freq_code = encode_consumer_sampling_frequency(status.sampling_frequency);
    let acc_bits = match status.clock_accuracy {
        ConsumerClockAccuracy::Level2Normal => 0b00,
        ConsumerClockAccuracy::Level1High => 0b01,
        ConsumerClockAccuracy::Level3VariablePitch => 0b10,
        ConsumerClockAccuracy::InterfaceFrameRateNotMatched => 0b11,
    };
    block[3] = (freq_code & 0x0F) | (acc_bits << 4);

    let (max_24_bit, word_code) = encode_word_length(status.word_length)?;
    let max_bit = if max_24_bit { 1 } else { 0 };
    block[4] = max_bit
        | ((word_code & 0x07) << 1)
        | ((status.original_sampling_frequency_code & 0x0F) << 4);

    block[5..24].copy_from_slice(&status.raw_tail);
    Ok(block)
}

fn validate_ascii_label(
    bytes: &[u8; 4],
    field_name: &'static str,
) -> Result<(), ChannelStatusError> {
    for &b in bytes {
        if b != 0 && !(0x20..=0x7E).contains(&b) {
            return Err(ChannelStatusError::NonAsciiChannelLabel { field_name });
        }
    }
    Ok(())
}

fn decode_professional_sampling_frequency(base_bits: u8, ext_bits: u8) -> SamplingFrequency {
    match base_bits & 0x03 {
        0b01 => SamplingFrequency::Hz48000,
        0b10 => SamplingFrequency::Hz44100,
        0b11 => SamplingFrequency::Hz32000,
        _ => match ext_bits & 0x0F {
            0b0000 => SamplingFrequency::NotIndicated,
            0b0001 => SamplingFrequency::Hz24000,
            0b0010 => SamplingFrequency::Hz96000,
            0b0011 => SamplingFrequency::Hz192000,
            0b1001 => SamplingFrequency::Hz22050,
            0b1010 => SamplingFrequency::Hz88200,
            0b1011 => SamplingFrequency::Hz176400,
            0b1111 => SamplingFrequency::UserDefined,
            other => SamplingFrequency::Reserved(other),
        },
    }
}

fn encode_professional_sampling_frequency(freq: SamplingFrequency) -> (u8, u8) {
    match freq {
        SamplingFrequency::Hz48000 => (0b01, 0b0000),
        SamplingFrequency::Hz44100 => (0b10, 0b0000),
        SamplingFrequency::Hz32000 => (0b11, 0b0000),
        SamplingFrequency::NotIndicated => (0b00, 0b0000),
        SamplingFrequency::Hz24000 => (0b00, 0b0001),
        SamplingFrequency::Hz96000 => (0b00, 0b0010),
        SamplingFrequency::Hz192000 => (0b00, 0b0011),
        SamplingFrequency::Hz22050 => (0b00, 0b1001),
        SamplingFrequency::Hz88200 => (0b00, 0b1010),
        SamplingFrequency::Hz176400 => (0b00, 0b1011),
        SamplingFrequency::UserDefined => (0b00, 0b1111),
        SamplingFrequency::Hz768000 => (0b00, 0b1111),
        SamplingFrequency::Reserved(code) => (0b00, code & 0x0F),
    }
}

fn decode_professional_block(
    block: &[u8; 24],
) -> Result<ProfessionalChannelStatus, ChannelStatusError> {
    verify_aes3_crc8(block)?;

    let content_type = if (block[0] & 0x02) == 0 {
        AudioContentType::LinearPcm
    } else {
        AudioContentType::NonPcmData
    };
    let pre_emphasis = match (block[0] >> 2) & 0x07 {
        0b000 => ProfessionalPreEmphasis::NotIndicated,
        0b100 => ProfessionalPreEmphasis::None,
        0b110 => ProfessionalPreEmphasis::PreEmphasis50Us15Us,
        0b111 => ProfessionalPreEmphasis::CcittJ17,
        other => ProfessionalPreEmphasis::Reserved(other),
    };
    let source_locked = (block[0] & 0x20) == 0;
    let base_freq_bits = (block[0] >> 6) & 0x03;

    let channel_mode = match block[1] & 0x0F {
        0b0000 => ProfessionalChannelMode::NotIndicated,
        0b0001 => ProfessionalChannelMode::TwoChannel,
        0b0010 => ProfessionalChannelMode::SingleChannelMono,
        0b0011 => ProfessionalChannelMode::PrimarySecondary,
        0b0100 => ProfessionalChannelMode::Stereophonic,
        other => ProfessionalChannelMode::Reserved(other),
    };
    let user_bits_mode = match (block[1] >> 4) & 0x0F {
        0b0000 => ProfessionalUserBitsMode::Default,
        0b0001 => ProfessionalUserBitsMode::Block192Bit,
        0b0010 => ProfessionalUserBitsMode::PacketSystem,
        0b0011 => ProfessionalUserBitsMode::UserDefined,
        other => ProfessionalUserBitsMode::Reserved(other),
    };

    let aux_bits_usage = block[2] & 0x07;
    let max_24_bit = aux_bits_usage == 0b001;
    let word_length_code = (block[2] >> 3) & 0x07;
    let word_length = decode_word_length(max_24_bit, word_length_code)?;
    let alignment_level_code = (block[2] >> 6) & 0x03;

    let multi_channel_byte = block[3];

    let reference_signal = match block[4] & 0x03 {
        0b00 => DigitalAudioReference::NotReference,
        0b01 => DigitalAudioReference::Grade1,
        0b10 => DigitalAudioReference::Grade2,
        _ => DigitalAudioReference::Reserved,
    };
    let ext_freq_bits = (block[4] >> 3) & 0x0F;
    let frequency_pull_down = (block[4] & 0x80) != 0;
    let sampling_frequency = decode_professional_sampling_frequency(base_freq_bits, ext_freq_bits);

    let channel_origin = [block[6], block[7], block[8], block[9]];
    let channel_destination = [block[10], block[11], block[12], block[13]];
    validate_ascii_label(&channel_origin, "channel_origin")?;
    validate_ascii_label(&channel_destination, "channel_destination")?;

    let local_sample_address = u32::from_le_bytes([block[14], block[15], block[16], block[17]]);
    let time_of_day_address = u32::from_le_bytes([block[18], block[19], block[20], block[21]]);
    let reliability_flags = block[22];
    let crc8 = block[23];

    Ok(ProfessionalChannelStatus {
        content_type,
        pre_emphasis,
        source_locked,
        sampling_frequency,
        frequency_pull_down,
        channel_mode,
        user_bits_mode,
        aux_bits_usage,
        word_length,
        alignment_level_code,
        multi_channel_byte,
        reference_signal,
        channel_origin,
        channel_destination,
        local_sample_address,
        time_of_day_address,
        reliability_flags,
        crc8,
    })
}

fn encode_professional_block(
    status: &ProfessionalChannelStatus,
) -> Result<[u8; 24], ChannelStatusError> {
    validate_ascii_label(&status.channel_origin, "channel_origin")?;
    validate_ascii_label(&status.channel_destination, "channel_destination")?;

    let mut block = [0u8; 24];
    let (base_freq_bits, ext_freq_bits) =
        encode_professional_sampling_frequency(status.sampling_frequency);

    let mut byte0 = 0x01u8;
    if status.content_type == AudioContentType::NonPcmData {
        byte0 |= 0x02;
    }
    let emph_bits = match status.pre_emphasis {
        ProfessionalPreEmphasis::NotIndicated => 0b000,
        ProfessionalPreEmphasis::None => 0b100,
        ProfessionalPreEmphasis::PreEmphasis50Us15Us => 0b110,
        ProfessionalPreEmphasis::CcittJ17 => 0b111,
        ProfessionalPreEmphasis::Reserved(raw) => raw & 0x07,
    };
    byte0 |= emph_bits << 2;
    if !status.source_locked {
        byte0 |= 0x20;
    }
    byte0 |= (base_freq_bits & 0x03) << 6;
    block[0] = byte0;

    let ch_mode_bits = match status.channel_mode {
        ProfessionalChannelMode::NotIndicated => 0b0000,
        ProfessionalChannelMode::TwoChannel => 0b0001,
        ProfessionalChannelMode::SingleChannelMono => 0b0010,
        ProfessionalChannelMode::PrimarySecondary => 0b0011,
        ProfessionalChannelMode::Stereophonic => 0b0100,
        ProfessionalChannelMode::Reserved(raw) => raw & 0x0F,
    };
    let user_bits = match status.user_bits_mode {
        ProfessionalUserBitsMode::Default => 0b0000,
        ProfessionalUserBitsMode::Block192Bit => 0b0001,
        ProfessionalUserBitsMode::PacketSystem => 0b0010,
        ProfessionalUserBitsMode::UserDefined => 0b0011,
        ProfessionalUserBitsMode::Reserved(raw) => raw & 0x0F,
    };
    block[1] = ch_mode_bits | (user_bits << 4);

    let (max_24_bit, word_code) = encode_word_length(status.word_length)?;
    let aux_bits = if max_24_bit {
        0b001
    } else if (status.aux_bits_usage & 0x07) == 0b001 {
        0b000
    } else {
        status.aux_bits_usage & 0x07
    };
    block[2] = aux_bits | ((word_code & 0x07) << 3) | ((status.alignment_level_code & 0x03) << 6);

    block[3] = status.multi_channel_byte;

    let ref_bits = match status.reference_signal {
        DigitalAudioReference::NotReference => 0b00,
        DigitalAudioReference::Grade1 => 0b01,
        DigitalAudioReference::Grade2 => 0b10,
        DigitalAudioReference::Reserved => 0b11,
    };
    let pull_down_bit = if status.frequency_pull_down { 0x80 } else { 0 };
    block[4] = ref_bits | ((ext_freq_bits & 0x0F) << 3) | pull_down_bit;
    block[5] = 0;

    block[6..10].copy_from_slice(&status.channel_origin);
    block[10..14].copy_from_slice(&status.channel_destination);
    block[14..18].copy_from_slice(&status.local_sample_address.to_le_bytes());
    block[18..22].copy_from_slice(&status.time_of_day_address.to_le_bytes());
    block[22] = status.reliability_flags;

    let mut payload = [0u8; 23];
    payload.copy_from_slice(&block[..23]);
    block[23] = compute_aes3_crc8(&payload);
    Ok(block)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SubframePreamble {
    B,
    M,
    W,
}

impl SubframePreamble {
    pub fn encode_ui(self, prev_level: bool) -> u8 {
        match (self, prev_level) {
            (Self::B, false) => PREAMBLE_B_AFTER_ZERO,
            (Self::B, true) => PREAMBLE_B_AFTER_ONE,
            (Self::M, false) => PREAMBLE_M_AFTER_ZERO,
            (Self::M, true) => PREAMBLE_M_AFTER_ONE,
            (Self::W, false) => PREAMBLE_W_AFTER_ZERO,
            (Self::W, true) => PREAMBLE_W_AFTER_ONE,
        }
    }

    pub fn decode_ui(raw_ui: u8, prev_level: bool) -> Result<Self, ChannelStatusError> {
        match (prev_level, raw_ui) {
            (false, PREAMBLE_B_AFTER_ZERO) | (true, PREAMBLE_B_AFTER_ONE) => Ok(Self::B),
            (false, PREAMBLE_M_AFTER_ZERO) | (true, PREAMBLE_M_AFTER_ONE) => Ok(Self::M),
            (false, PREAMBLE_W_AFTER_ZERO) | (true, PREAMBLE_W_AFTER_ONE) => Ok(Self::W),
            _ => Err(ChannelStatusError::InvalidSubframePreamble { raw_ui, prev_level }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Iec60958Subframe {
    pub preamble: SubframePreamble,
    pub audio_sample_24bit: u32,
    pub validity: bool,
    pub user_data: bool,
    pub channel_status: bool,
    pub parity: bool,
}

impl Iec60958Subframe {
    pub fn new_with_even_parity(
        preamble: SubframePreamble,
        audio_sample_24bit: u32,
        validity: bool,
        user_data: bool,
        channel_status: bool,
    ) -> Self {
        let masked_sample = audio_sample_24bit & 0x00FF_FFFF;
        let payload_bits = masked_sample
            | (u32::from(validity) << 24)
            | (u32::from(user_data) << 25)
            | (u32::from(channel_status) << 26);
        let parity = (payload_bits.count_ones() % 2) != 0;
        Self {
            preamble,
            audio_sample_24bit: masked_sample,
            validity,
            user_data,
            channel_status,
            parity,
        }
    }

    pub fn compute_expected_parity(&self) -> bool {
        let masked_sample = self.audio_sample_24bit & 0x00FF_FFFF;
        let payload_bits = masked_sample
            | (u32::from(self.validity) << 24)
            | (u32::from(self.user_data) << 25)
            | (u32::from(self.channel_status) << 26);
        (payload_bits.count_ones() % 2) != 0
    }

    pub fn verify_parity(&self) -> Result<(), ChannelStatusError> {
        let expected = self.compute_expected_parity();
        if self.parity != expected {
            return Err(ChannelStatusError::SubframeParityError {
                expected_parity: expected,
                actual_parity: self.parity,
            });
        }
        Ok(())
    }

    pub fn encode_biphase(&self, prev_level: bool) -> (u64, bool) {
        let preamble_ui = self.preamble.encode_ui(prev_level);
        let mut wire = u64::from(preamble_ui) << 56;
        let mut last_level = (preamble_ui & 0x01) != 0;

        let masked_sample = self.audio_sample_24bit & 0x00FF_FFFF;
        let payload_bits = masked_sample
            | (u32::from(self.validity) << 24)
            | (u32::from(self.user_data) << 25)
            | (u32::from(self.channel_status) << 26)
            | (u32::from(self.parity) << 27);

        for slot in 0..28u8 {
            let bit = ((payload_bits >> slot) & 1) != 0;
            let first_half = !last_level;
            let second_half = if bit { !first_half } else { first_half };
            let shift = 54 - usize::from(slot) * 2;
            if first_half {
                wire |= 1u64 << (shift + 1);
            }
            if second_half {
                wire |= 1u64 << shift;
            }
            last_level = second_half;
        }

        (wire, last_level)
    }

    pub fn decode_biphase(wire: u64, prev_level: bool) -> Result<(Self, bool), ChannelStatusError> {
        let preamble_ui = ((wire >> 56) & 0xFF) as u8;
        let preamble = SubframePreamble::decode_ui(preamble_ui, prev_level)?;
        let mut last_level = (preamble_ui & 0x01) != 0;
        let mut payload_bits = 0u32;

        for slot in 0..28u8 {
            let shift = 54 - usize::from(slot) * 2;
            let first_half = ((wire >> (shift + 1)) & 1) != 0;
            let second_half = ((wire >> shift) & 1) != 0;
            if first_half == last_level {
                return Err(ChannelStatusError::BiphaseMarkViolation {
                    slot_index: slot + 4,
                });
            }
            if first_half != second_half {
                payload_bits |= 1u32 << slot;
            }
            last_level = second_half;
        }

        let subframe = Self {
            preamble,
            audio_sample_24bit: payload_bits & 0x00FF_FFFF,
            validity: ((payload_bits >> 24) & 1) != 0,
            user_data: ((payload_bits >> 25) & 1) != 0,
            channel_status: ((payload_bits >> 26) & 1) != 0,
            parity: ((payload_bits >> 27) & 1) != 0,
        };
        subframe.verify_parity()?;
        Ok((subframe, last_level))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValidationErrorKind {
    InvalidPreamble,
    BiphaseViolation,
    ParityError,
    PreambleSyncDrift,
    ChannelStatusDecodeError,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletedChannelStatusPair {
    pub channel_a_raw: [u8; 24],
    pub channel_b_raw: [u8; 24],
    pub channel_a_parsed: Result<ChannelStatusBlock, ChannelStatusError>,
    pub channel_b_parsed: Result<ChannelStatusBlock, ChannelStatusError>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamValidationReport {
    pub total_subframes: u64,
    pub valid_subframes: u64,
    pub completed_blocks: u64,
    pub parity_error_count: u64,
    pub biphase_violation_count: u64,
    pub preamble_sync_error_count: u64,
    pub channel_status_error_count: u64,
    pub is_synced: bool,
    pub current_frame_index: u16,
    pub error_breakdown: BTreeMap<ValidationErrorKind, u64>,
    pub seen_preambles: BTreeSet<SubframePreamble>,
}

#[derive(Debug, Clone)]
pub struct BiphaseStreamValidator {
    last_wire_level: bool,
    synced: bool,
    expect_channel_b: bool,
    frame_index: u16,
    channel_a_buf: [u8; CHANNEL_STATUS_BYTE_LEN],
    channel_b_buf: [u8; CHANNEL_STATUS_BYTE_LEN],
    total_subframes: u64,
    valid_subframes: u64,
    completed_blocks: u64,
    parity_error_count: u64,
    biphase_violation_count: u64,
    preamble_sync_error_count: u64,
    channel_status_error_count: u64,
    error_breakdown: BTreeMap<ValidationErrorKind, u64>,
    seen_preambles: BTreeSet<SubframePreamble>,
}

impl Default for BiphaseStreamValidator {
    fn default() -> Self {
        Self::new(false)
    }
}

impl BiphaseStreamValidator {
    pub fn new(initial_wire_level: bool) -> Self {
        Self {
            last_wire_level: initial_wire_level,
            synced: false,
            expect_channel_b: false,
            frame_index: 0,
            channel_a_buf: [0u8; CHANNEL_STATUS_BYTE_LEN],
            channel_b_buf: [0u8; CHANNEL_STATUS_BYTE_LEN],
            total_subframes: 0,
            valid_subframes: 0,
            completed_blocks: 0,
            parity_error_count: 0,
            biphase_violation_count: 0,
            preamble_sync_error_count: 0,
            channel_status_error_count: 0,
            error_breakdown: BTreeMap::new(),
            seen_preambles: BTreeSet::new(),
        }
    }

    fn record_error(&mut self, kind: ValidationErrorKind) {
        let entry = self.error_breakdown.entry(kind).or_insert(0);
        *entry += 1;
    }

    fn set_status_bit(buf: &mut [u8; CHANNEL_STATUS_BYTE_LEN], frame_idx: u16, bit: bool) {
        let idx = usize::from(frame_idx);
        if idx < CHANNEL_STATUS_BIT_LEN {
            let byte_idx = idx / 8;
            let bit_idx = idx % 8;
            if bit {
                buf[byte_idx] |= 1u8 << bit_idx;
            } else {
                buf[byte_idx] &= !(1u8 << bit_idx);
            }
        }
    }

    pub fn push_wire_subframe(
        &mut self,
        wire: u64,
    ) -> Result<Option<CompletedChannelStatusPair>, ChannelStatusError> {
        self.total_subframes += 1;
        let next_wire_level = (wire & 1) != 0;
        let decoded = Iec60958Subframe::decode_biphase(wire, self.last_wire_level);
        self.last_wire_level = next_wire_level;

        let (subframe, _) = match decoded {
            Ok(pair) => pair,
            Err(err) => {
                match &err {
                    ChannelStatusError::InvalidSubframePreamble { .. } => {
                        self.preamble_sync_error_count += 1;
                        self.synced = false;
                        self.record_error(ValidationErrorKind::InvalidPreamble);
                    }
                    ChannelStatusError::BiphaseMarkViolation { .. } => {
                        self.biphase_violation_count += 1;
                        self.record_error(ValidationErrorKind::BiphaseViolation);
                    }
                    ChannelStatusError::SubframeParityError { .. } => {
                        self.parity_error_count += 1;
                        self.record_error(ValidationErrorKind::ParityError);
                    }
                    _ => {}
                }
                return Err(err);
            }
        };

        self.seen_preambles.insert(subframe.preamble);

        if !self.synced {
            if subframe.preamble == SubframePreamble::B {
                self.synced = true;
                self.frame_index = 0;
                self.expect_channel_b = true;
                self.channel_a_buf = [0u8; CHANNEL_STATUS_BYTE_LEN];
                self.channel_b_buf = [0u8; CHANNEL_STATUS_BYTE_LEN];
                Self::set_status_bit(&mut self.channel_a_buf, 0, subframe.channel_status);
                self.valid_subframes += 1;
                return Ok(None);
            }
            self.preamble_sync_error_count += 1;
            self.record_error(ValidationErrorKind::PreambleSyncDrift);
            return Err(ChannelStatusError::UnexpectedPreambleSequence {
                expected: SubframePreamble::B,
                actual: subframe.preamble,
                frame_index: 0,
            });
        }

        let expected = if self.expect_channel_b {
            SubframePreamble::W
        } else if self.frame_index == 0 {
            SubframePreamble::B
        } else {
            SubframePreamble::M
        };

        if subframe.preamble != expected {
            self.preamble_sync_error_count += 1;
            self.record_error(ValidationErrorKind::PreambleSyncDrift);
            let err_frame = self.frame_index;
            if subframe.preamble == SubframePreamble::B {
                self.frame_index = 0;
                self.expect_channel_b = true;
                self.channel_a_buf = [0u8; CHANNEL_STATUS_BYTE_LEN];
                self.channel_b_buf = [0u8; CHANNEL_STATUS_BYTE_LEN];
                Self::set_status_bit(&mut self.channel_a_buf, 0, subframe.channel_status);
            } else {
                self.synced = false;
            }
            return Err(ChannelStatusError::UnexpectedPreambleSequence {
                expected,
                actual: subframe.preamble,
                frame_index: err_frame,
            });
        }

        self.valid_subframes += 1;

        if !self.expect_channel_b {
            if self.frame_index == 0 {
                self.channel_a_buf = [0u8; CHANNEL_STATUS_BYTE_LEN];
                self.channel_b_buf = [0u8; CHANNEL_STATUS_BYTE_LEN];
            }
            Self::set_status_bit(
                &mut self.channel_a_buf,
                self.frame_index,
                subframe.channel_status,
            );
            self.expect_channel_b = true;
            return Ok(None);
        }

        Self::set_status_bit(
            &mut self.channel_b_buf,
            self.frame_index,
            subframe.channel_status,
        );
        self.expect_channel_b = false;

        if usize::from(self.frame_index) + 1 == CHANNEL_STATUS_BIT_LEN {
            let channel_a_raw = self.channel_a_buf;
            let channel_b_raw = self.channel_b_buf;
            let channel_a_parsed = ChannelStatusBlock::decode(&channel_a_raw);
            let channel_b_parsed = ChannelStatusBlock::decode(&channel_b_raw);
            if channel_a_parsed.is_err() {
                self.channel_status_error_count += 1;
                self.record_error(ValidationErrorKind::ChannelStatusDecodeError);
            }
            if channel_b_parsed.is_err() {
                self.channel_status_error_count += 1;
                self.record_error(ValidationErrorKind::ChannelStatusDecodeError);
            }
            self.completed_blocks += 1;
            self.frame_index = 0;
            return Ok(Some(CompletedChannelStatusPair {
                channel_a_raw,
                channel_b_raw,
                channel_a_parsed,
                channel_b_parsed,
            }));
        }

        self.frame_index += 1;
        Ok(None)
    }

    pub fn report(&self) -> StreamValidationReport {
        StreamValidationReport {
            total_subframes: self.total_subframes,
            valid_subframes: self.valid_subframes,
            completed_blocks: self.completed_blocks,
            parity_error_count: self.parity_error_count,
            biphase_violation_count: self.biphase_violation_count,
            preamble_sync_error_count: self.preamble_sync_error_count,
            channel_status_error_count: self.channel_status_error_count,
            is_synced: self.synced,
            current_frame_index: self.frame_index,
            error_breakdown: self.error_breakdown.clone(),
            seen_preambles: self.seen_preambles.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
