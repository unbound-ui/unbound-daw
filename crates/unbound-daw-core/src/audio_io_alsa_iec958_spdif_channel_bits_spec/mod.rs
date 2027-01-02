use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const CHANNEL_STATUS_LEN: usize = 24;
const AES3_CRC_LEN: usize = 23;
const AES3_CRC_INIT: u8 = 0xFF;
const AES3_CRC_POLY_REFLECTED: u8 = 0xB8;

const MODE_BIT: u8 = 0x01;
const NON_AUDIO_BIT: u8 = 0x02;
const CONSUMER_COPYRIGHT_BIT: u8 = 0x04;
const CONSUMER_EMPHASIS_MASK: u8 = 0x38;
const CONSUMER_CS_MODE_MASK: u8 = 0xC0;
const CONSUMER_CATEGORY_MASK: u8 = 0x7F;
const CONSUMER_ORIGIN_BIT: u8 = 0x80;
const CONSUMER_FS_MASK: u8 = 0x0F;
const CONSUMER_CLOCK_MASK: u8 = 0x30;
const CONSUMER_CLOCK_SHIFT: u8 = 4;
const CONSUMER_BYTE3_RESERVED_MASK: u8 = 0xC0;
const CONSUMER_MAX_WORD_24_BIT: u8 = 0x01;
const CONSUMER_WORD_LEN_MASK: u8 = 0x0E;
const CONSUMER_WORD_LEN_SHIFT: u8 = 1;
const CONSUMER_ORIG_FS_MASK: u8 = 0xF0;
const CONSUMER_ORIG_FS_SHIFT: u8 = 4;

const PRO_EMPHASIS_MASK: u8 = 0x1C;
const PRO_EMPHASIS_SHIFT: u8 = 2;
const PRO_UNLOCK_BIT: u8 = 0x20;
const PRO_FS_MASK: u8 = 0xC0;
const PRO_FS_SHIFT: u8 = 6;
const PRO_CHANNEL_MODE_MASK: u8 = 0x0F;
const PRO_USER_BITS_MASK: u8 = 0xF0;
const PRO_USER_BITS_SHIFT: u8 = 4;
const PRO_AUX_BITS_MASK: u8 = 0x07;
const PRO_WORD_LEN_MASK: u8 = 0x38;
const PRO_WORD_LEN_SHIFT: u8 = 3;
const PRO_ALIGNMENT_MASK: u8 = 0xC0;
const PRO_ALIGNMENT_SHIFT: u8 = 6;
const PRO_EXT_FS_MASK: u8 = 0x78;
const PRO_EXT_FS_SHIFT: u8 = 3;
const PRO_PULL_DOWN_BIT: u8 = 0x80;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Iec958Error {
    InvalidLength {
        actual: usize,
    },
    InvalidConsumerMode {
        raw_mode: u8,
    },
    ReservedConsumerEmphasis {
        raw_emphasis: u8,
    },
    ReservedConsumerSampleRate {
        raw_fs: u8,
    },
    ReservedConsumerClockAccuracy,
    ReservedConsumerByte3Bits {
        raw_bits: u8,
    },
    ReservedConsumerWordLength {
        raw_word: u8,
    },
    ReservedProfessionalEmphasis {
        raw_emphasis: u8,
    },
    ReservedProfessionalChannelMode {
        raw_mode: u8,
    },
    ReservedProfessionalWordLength {
        raw_word: u8,
    },
    ReservedProfessionalExtSampleRate {
        raw_fs: u8,
    },
    InvalidProfessionalCrc {
        expected: u8,
        actual: u8,
    },
    UnsupportedSampleRateForMode {
        mode: ChannelStatusMode,
        rate: SampleRate,
    },
    UnsupportedWordLengthForMode {
        mode: ChannelStatusMode,
        word_length: WordLength,
    },
    ModeMismatch {
        expected: ChannelStatusMode,
        actual: ChannelStatusMode,
    },
    EmptyControlName,
    DuplicateControlName {
        name: String,
    },
    ControlNotFound {
        name: String,
    },
    RegistryModeConflict {
        control_a: String,
        control_b: String,
    },
    RegistrySampleRateConflict {
        control_a: String,
        control_b: String,
    },
}

impl fmt::Display for Iec958Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength { actual } => {
                write!(f, "通道状态块长度无效：需要 24 字节，实际为 {actual} 字节")
            }
            Self::InvalidConsumerMode { raw_mode } => {
                write!(
                    f,
                    "消费级通道状态模式位无效：仅支持模式 0，实际为 {raw_mode}"
                )
            }
            Self::ReservedConsumerEmphasis { raw_emphasis } => {
                write!(f, "消费级预加重位为保留值：0x{raw_emphasis:02X}")
            }
            Self::ReservedConsumerSampleRate { raw_fs } => {
                write!(f, "消费级采样率编码为保留值：0x{raw_fs:X}")
            }
            Self::ReservedConsumerClockAccuracy => {
                write!(f, "消费级时钟精度字段为保留值")
            }
            Self::ReservedConsumerByte3Bits { raw_bits } => {
                write!(f, "消费级第 3 字节保留位非零：0x{raw_bits:02X}")
            }
            Self::ReservedConsumerWordLength { raw_word } => {
                write!(f, "消费级采样字长编码为保留值：0x{raw_word:X}")
            }
            Self::ReservedProfessionalEmphasis { raw_emphasis } => {
                write!(f, "专业级预加重编码为保留值：0x{raw_emphasis:X}")
            }
            Self::ReservedProfessionalChannelMode { raw_mode } => {
                write!(f, "专业级通道模式编码为保留值：0x{raw_mode:X}")
            }
            Self::ReservedProfessionalWordLength { raw_word } => {
                write!(f, "专业级源字长编码为保留值：0x{raw_word:X}")
            }
            Self::ReservedProfessionalExtSampleRate { raw_fs } => {
                write!(f, "专业级扩展采样率编码为保留值：0x{raw_fs:X}")
            }
            Self::InvalidProfessionalCrc { expected, actual } => {
                write!(
                    f,
                    "专业级 CRC-8 校验失败：期望 0x{expected:02X}，实际 0x{actual:02X}"
                )
            }
            Self::UnsupportedSampleRateForMode { mode, rate } => {
                write!(f, "当前模式 {mode:?} 不支持采样率 {rate:?}")
            }
            Self::UnsupportedWordLengthForMode { mode, word_length } => {
                write!(f, "当前模式 {mode:?} 不支持采样字长 {word_length:?}")
            }
            Self::ModeMismatch { expected, actual } => {
                write!(f, "通道状态模式不匹配：期望 {expected:?}，实际 {actual:?}")
            }
            Self::EmptyControlName => write!(f, "控件名称不能为空"),
            Self::DuplicateControlName { name } => {
                write!(f, "控件名称已存在：{name}")
            }
            Self::ControlNotFound { name } => write!(f, "未找到指定控件：{name}"),
            Self::RegistryModeConflict {
                control_a,
                control_b,
            } => {
                write!(f, "控件 {control_a} 与 {control_b} 的通道状态模式冲突")
            }
            Self::RegistrySampleRateConflict {
                control_a,
                control_b,
            } => {
                write!(f, "控件 {control_a} 与 {control_b} 的采样率配置冲突")
            }
        }
    }
}

impl std::error::Error for Iec958Error {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelStatusMode {
    Consumer,
    Professional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioContentType {
    LinearPcm,
    NonPcm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsumerEmphasis {
    None,
    FiftyFifteenUs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfessionalEmphasis {
    NotIndicated,
    None,
    FiftyFifteenUs,
    CcittJ17,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleRate {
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockAccuracy {
    Level2,
    Level1,
    VariablePitch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WordLength {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsumerCategory {
    Standard,
    CompactDisc,
    PcmCodec,
    Broadcast,
    LaserOptical,
    Synthesizer,
    Microphone,
    Dat,
    Dcc,
    MiniDisc,
    Custom(u8),
}

impl ConsumerCategory {
    pub fn to_code(self) -> u8 {
        match self {
            Self::Standard => 0x00,
            Self::CompactDisc => 0x01,
            Self::PcmCodec => 0x02,
            Self::Broadcast => 0x04,
            Self::LaserOptical => 0x06,
            Self::Synthesizer => 0x0C,
            Self::Microphone => 0x12,
            Self::Dat => 0x22,
            Self::Dcc => 0x42,
            Self::MiniDisc => 0x49,
            Self::Custom(code) => code & CONSUMER_CATEGORY_MASK,
        }
    }

    pub fn from_code(code: u8) -> Self {
        match code & CONSUMER_CATEGORY_MASK {
            0x00 => Self::Standard,
            0x01 => Self::CompactDisc,
            0x02 => Self::PcmCodec,
            0x04 => Self::Broadcast,
            0x06 => Self::LaserOptical,
            0x0C => Self::Synthesizer,
            0x12 => Self::Microphone,
            0x22 => Self::Dat,
            0x42 => Self::Dcc,
            0x49 => Self::MiniDisc,
            other => Self::Custom(other),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfessionalChannelMode {
    NotIndicated,
    TwoChannel,
    SingleChannel,
    PrimarySecondary,
    Stereophonic,
    UserDefined,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsumerStatus {
    pub content_type: AudioContentType,
    pub copy_permitted: bool,
    pub emphasis: ConsumerEmphasis,
    pub category: ConsumerCategory,
    pub is_original: bool,
    pub source_number: u8,
    pub channel_number: u8,
    pub sample_rate: SampleRate,
    pub clock_accuracy: ClockAccuracy,
    pub max_word_length_24: bool,
    pub word_length: WordLength,
    pub original_sample_rate: SampleRate,
}

impl ConsumerStatus {
    pub fn default_pcm_48k_24bit() -> Self {
        Self {
            content_type: AudioContentType::LinearPcm,
            copy_permitted: true,
            emphasis: ConsumerEmphasis::None,
            category: ConsumerCategory::PcmCodec,
            is_original: true,
            source_number: 0,
            channel_number: 0,
            sample_rate: SampleRate::Hz48000,
            clock_accuracy: ClockAccuracy::Level2,
            max_word_length_24: true,
            word_length: WordLength::Bits24,
            original_sample_rate: SampleRate::Hz48000,
        }
    }

    pub fn encode_bytes(&self) -> Result<[u8; CHANNEL_STATUS_LEN], Iec958Error> {
        let mut bytes = [0u8; CHANNEL_STATUS_LEN];

        let mut b0 = 0u8;
        if self.content_type == AudioContentType::NonPcm {
            b0 |= NON_AUDIO_BIT;
        }
        if self.copy_permitted {
            b0 |= CONSUMER_COPYRIGHT_BIT;
        }
        if self.emphasis == ConsumerEmphasis::FiftyFifteenUs {
            b0 |= 0x08;
        }
        bytes[0] = b0;

        let mut b1 = self.category.to_code();
        if self.is_original {
            b1 |= CONSUMER_ORIGIN_BIT;
        }
        bytes[1] = b1;

        bytes[2] = (self.source_number & 0x0F) | ((self.channel_number & 0x0F) << 4);

        let fs_code = encode_consumer_sample_rate(self.sample_rate)?;
        let clock_code = match self.clock_accuracy {
            ClockAccuracy::Level2 => 0x00,
            ClockAccuracy::Level1 => 0x01,
            ClockAccuracy::VariablePitch => 0x02,
        };
        bytes[3] = (fs_code & CONSUMER_FS_MASK) | (clock_code << CONSUMER_CLOCK_SHIFT);

        let word_bits = encode_consumer_word_length(self.max_word_length_24, self.word_length)?;
        let orig_fs = encode_consumer_original_sample_rate(self.original_sample_rate)?;
        let mut b4 = (word_bits << CONSUMER_WORD_LEN_SHIFT) | (orig_fs << CONSUMER_ORIG_FS_SHIFT);
        if self.max_word_length_24 {
            b4 |= CONSUMER_MAX_WORD_24_BIT;
        }
        bytes[4] = b4;

        Ok(bytes)
    }

    pub fn decode_bytes(bytes: &[u8; CHANNEL_STATUS_LEN]) -> Result<Self, Iec958Error> {
        if (bytes[0] & MODE_BIT) != 0 {
            return Err(Iec958Error::ModeMismatch {
                expected: ChannelStatusMode::Consumer,
                actual: ChannelStatusMode::Professional,
            });
        }
        let raw_mode = (bytes[0] & CONSUMER_CS_MODE_MASK) >> 6;
        if raw_mode != 0 {
            return Err(Iec958Error::InvalidConsumerMode { raw_mode });
        }

        let content_type = if (bytes[0] & NON_AUDIO_BIT) != 0 {
            AudioContentType::NonPcm
        } else {
            AudioContentType::LinearPcm
        };
        let copy_permitted = (bytes[0] & CONSUMER_COPYRIGHT_BIT) != 0;
        let raw_emphasis = bytes[0] & CONSUMER_EMPHASIS_MASK;
        let emphasis = match raw_emphasis {
            0x00 => ConsumerEmphasis::None,
            0x08 => ConsumerEmphasis::FiftyFifteenUs,
            other => {
                return Err(Iec958Error::ReservedConsumerEmphasis {
                    raw_emphasis: other,
                });
            }
        };

        let category = ConsumerCategory::from_code(bytes[1]);
        let is_original = (bytes[1] & CONSUMER_ORIGIN_BIT) != 0;
        let source_number = bytes[2] & 0x0F;
        let channel_number = (bytes[2] >> 4) & 0x0F;

        let reserved_b3 = bytes[3] & CONSUMER_BYTE3_RESERVED_MASK;
        if reserved_b3 != 0 {
            return Err(Iec958Error::ReservedConsumerByte3Bits {
                raw_bits: reserved_b3,
            });
        }
        let sample_rate = decode_consumer_sample_rate(bytes[3] & CONSUMER_FS_MASK)?;
        let clock_accuracy = match (bytes[3] & CONSUMER_CLOCK_MASK) >> CONSUMER_CLOCK_SHIFT {
            0x00 => ClockAccuracy::Level2,
            0x01 => ClockAccuracy::Level1,
            0x02 => ClockAccuracy::VariablePitch,
            _ => return Err(Iec958Error::ReservedConsumerClockAccuracy),
        };

        let max_word_length_24 = (bytes[4] & CONSUMER_MAX_WORD_24_BIT) != 0;
        let raw_word = (bytes[4] & CONSUMER_WORD_LEN_MASK) >> CONSUMER_WORD_LEN_SHIFT;
        let word_length = decode_consumer_word_length(max_word_length_24, raw_word)?;
        let raw_orig_fs = (bytes[4] & CONSUMER_ORIG_FS_MASK) >> CONSUMER_ORIG_FS_SHIFT;
        let original_sample_rate = decode_consumer_original_sample_rate(raw_orig_fs)?;

        Ok(Self {
            content_type,
            copy_permitted,
            emphasis,
            category,
            is_original,
            source_number,
            channel_number,
            sample_rate,
            clock_accuracy,
            max_word_length_24,
            word_length,
            original_sample_rate,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfessionalStatus {
    pub content_type: AudioContentType,
    pub emphasis: ProfessionalEmphasis,
    pub sample_locked: bool,
    pub sample_rate: SampleRate,
    pub pull_down: bool,
    pub channel_mode: ProfessionalChannelMode,
    pub user_bits_management: u8,
    pub aux_bits_usage: u8,
    pub word_length: WordLength,
    pub alignment_level: u8,
    pub local_sample_address: u32,
    pub time_of_day_address: u32,
    pub reliability_flags: u8,
}

impl ProfessionalStatus {
    pub fn default_pcm_48k_24bit() -> Self {
        Self {
            content_type: AudioContentType::LinearPcm,
            emphasis: ProfessionalEmphasis::None,
            sample_locked: true,
            sample_rate: SampleRate::Hz48000,
            pull_down: false,
            channel_mode: ProfessionalChannelMode::Stereophonic,
            user_bits_management: 0,
            aux_bits_usage: 1,
            word_length: WordLength::Bits24,
            alignment_level: 0,
            local_sample_address: 0,
            time_of_day_address: 0,
            reliability_flags: 0,
        }
    }

    pub fn encode_bytes(&self) -> Result<[u8; CHANNEL_STATUS_LEN], Iec958Error> {
        let mut bytes = [0u8; CHANNEL_STATUS_LEN];

        let mut b0 = MODE_BIT;
        if self.content_type == AudioContentType::NonPcm {
            b0 |= NON_AUDIO_BIT;
        }
        let emph_code = match self.emphasis {
            ProfessionalEmphasis::NotIndicated => 0x00,
            ProfessionalEmphasis::None => 0x04,
            ProfessionalEmphasis::FiftyFifteenUs => 0x06,
            ProfessionalEmphasis::CcittJ17 => 0x07,
        };
        b0 |= (emph_code << PRO_EMPHASIS_SHIFT) & PRO_EMPHASIS_MASK;
        if !self.sample_locked {
            b0 |= PRO_UNLOCK_BIT;
        }

        let (base_fs, ext_fs) = encode_professional_sample_rate(self.sample_rate)?;
        b0 |= (base_fs << PRO_FS_SHIFT) & PRO_FS_MASK;
        bytes[0] = b0;

        let ch_code = match self.channel_mode {
            ProfessionalChannelMode::NotIndicated => 0x00,
            ProfessionalChannelMode::TwoChannel => 0x01,
            ProfessionalChannelMode::SingleChannel => 0x02,
            ProfessionalChannelMode::PrimarySecondary => 0x03,
            ProfessionalChannelMode::Stereophonic => 0x04,
            ProfessionalChannelMode::UserDefined => 0x07,
        };
        bytes[1] = (ch_code & PRO_CHANNEL_MODE_MASK)
            | ((self.user_bits_management << PRO_USER_BITS_SHIFT) & PRO_USER_BITS_MASK);

        let word_code = encode_professional_word_length(self.word_length)?;
        bytes[2] = (self.aux_bits_usage & PRO_AUX_BITS_MASK)
            | ((word_code << PRO_WORD_LEN_SHIFT) & PRO_WORD_LEN_MASK)
            | ((self.alignment_level << PRO_ALIGNMENT_SHIFT) & PRO_ALIGNMENT_MASK);

        let mut b4 = (ext_fs << PRO_EXT_FS_SHIFT) & PRO_EXT_FS_MASK;
        if self.pull_down {
            b4 |= PRO_PULL_DOWN_BIT;
        }
        bytes[4] = b4;

        let local_le = self.local_sample_address.to_le_bytes();
        bytes[14] = local_le[0];
        bytes[15] = local_le[1];
        bytes[16] = local_le[2];
        bytes[17] = local_le[3];

        let tod_le = self.time_of_day_address.to_le_bytes();
        bytes[18] = tod_le[0];
        bytes[19] = tod_le[1];
        bytes[20] = tod_le[2];
        bytes[21] = tod_le[3];

        bytes[22] = self.reliability_flags;

        let mut crc_input = [0u8; AES3_CRC_LEN];
        crc_input.copy_from_slice(&bytes[0..AES3_CRC_LEN]);
        bytes[23] = compute_aes3_crc8(&crc_input);

        Ok(bytes)
    }

    pub fn decode_bytes(bytes: &[u8; CHANNEL_STATUS_LEN]) -> Result<Self, Iec958Error> {
        if (bytes[0] & MODE_BIT) == 0 {
            return Err(Iec958Error::ModeMismatch {
                expected: ChannelStatusMode::Professional,
                actual: ChannelStatusMode::Consumer,
            });
        }

        let mut crc_input = [0u8; AES3_CRC_LEN];
        crc_input.copy_from_slice(&bytes[0..AES3_CRC_LEN]);
        let expected_crc = compute_aes3_crc8(&crc_input);
        let actual_crc = bytes[23];
        if expected_crc != actual_crc {
            return Err(Iec958Error::InvalidProfessionalCrc {
                expected: expected_crc,
                actual: actual_crc,
            });
        }

        let content_type = if (bytes[0] & NON_AUDIO_BIT) != 0 {
            AudioContentType::NonPcm
        } else {
            AudioContentType::LinearPcm
        };

        let raw_emphasis = (bytes[0] & PRO_EMPHASIS_MASK) >> PRO_EMPHASIS_SHIFT;
        let emphasis = match raw_emphasis {
            0x00 => ProfessionalEmphasis::NotIndicated,
            0x04 => ProfessionalEmphasis::None,
            0x06 => ProfessionalEmphasis::FiftyFifteenUs,
            0x07 => ProfessionalEmphasis::CcittJ17,
            other => {
                return Err(Iec958Error::ReservedProfessionalEmphasis {
                    raw_emphasis: other,
                });
            }
        };

        let sample_locked = (bytes[0] & PRO_UNLOCK_BIT) == 0;
        let base_fs = (bytes[0] & PRO_FS_MASK) >> PRO_FS_SHIFT;
        let ext_fs = (bytes[4] & PRO_EXT_FS_MASK) >> PRO_EXT_FS_SHIFT;
        let sample_rate = decode_professional_sample_rate(base_fs, ext_fs)?;
        let pull_down = (bytes[4] & PRO_PULL_DOWN_BIT) != 0;

        let raw_channel_mode = bytes[1] & PRO_CHANNEL_MODE_MASK;
        let channel_mode = match raw_channel_mode {
            0x00 => ProfessionalChannelMode::NotIndicated,
            0x01 => ProfessionalChannelMode::TwoChannel,
            0x02 => ProfessionalChannelMode::SingleChannel,
            0x03 => ProfessionalChannelMode::PrimarySecondary,
            0x04 => ProfessionalChannelMode::Stereophonic,
            0x07 => ProfessionalChannelMode::UserDefined,
            other => {
                return Err(Iec958Error::ReservedProfessionalChannelMode { raw_mode: other });
            }
        };
        let user_bits_management = (bytes[1] & PRO_USER_BITS_MASK) >> PRO_USER_BITS_SHIFT;

        let aux_bits_usage = bytes[2] & PRO_AUX_BITS_MASK;
        let raw_word = (bytes[2] & PRO_WORD_LEN_MASK) >> PRO_WORD_LEN_SHIFT;
        let word_length = decode_professional_word_length(raw_word)?;
        let alignment_level = (bytes[2] & PRO_ALIGNMENT_MASK) >> PRO_ALIGNMENT_SHIFT;

        let local_sample_address = u32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]);
        let time_of_day_address = u32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
        let reliability_flags = bytes[22];

        Ok(Self {
            content_type,
            emphasis,
            sample_locked,
            sample_rate,
            pull_down,
            channel_mode,
            user_bits_management,
            aux_bits_usage,
            word_length,
            alignment_level,
            local_sample_address,
            time_of_day_address,
            reliability_flags,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelStatusBlock {
    raw: [u8; CHANNEL_STATUS_LEN],
}

impl ChannelStatusBlock {
    pub fn from_bytes(raw: [u8; CHANNEL_STATUS_LEN]) -> Result<Self, Iec958Error> {
        let block = Self { raw };
        block.validate()?;
        Ok(block)
    }

    pub fn from_slice(slice: &[u8]) -> Result<Self, Iec958Error> {
        if slice.len() != CHANNEL_STATUS_LEN {
            return Err(Iec958Error::InvalidLength {
                actual: slice.len(),
            });
        }
        let mut raw = [0u8; CHANNEL_STATUS_LEN];
        raw.copy_from_slice(slice);
        Self::from_bytes(raw)
    }

    pub fn encode_consumer(status: &ConsumerStatus) -> Result<Self, Iec958Error> {
        Ok(Self {
            raw: status.encode_bytes()?,
        })
    }

    pub fn encode_professional(status: &ProfessionalStatus) -> Result<Self, Iec958Error> {
        Ok(Self {
            raw: status.encode_bytes()?,
        })
    }

    pub fn as_bytes(&self) -> &[u8; CHANNEL_STATUS_LEN] {
        &self.raw
    }

    pub fn mode(&self) -> ChannelStatusMode {
        if (self.raw[0] & MODE_BIT) != 0 {
            ChannelStatusMode::Professional
        } else {
            ChannelStatusMode::Consumer
        }
    }

    pub fn is_non_audio(&self) -> bool {
        (self.raw[0] & NON_AUDIO_BIT) != 0
    }

    pub fn decode_consumer(&self) -> Result<ConsumerStatus, Iec958Error> {
        ConsumerStatus::decode_bytes(&self.raw)
    }

    pub fn decode_professional(&self) -> Result<ProfessionalStatus, Iec958Error> {
        ProfessionalStatus::decode_bytes(&self.raw)
    }

    pub fn sample_rate(&self) -> Result<SampleRate, Iec958Error> {
        match self.mode() {
            ChannelStatusMode::Consumer => Ok(self.decode_consumer()?.sample_rate),
            ChannelStatusMode::Professional => Ok(self.decode_professional()?.sample_rate),
        }
    }

    pub fn validate(&self) -> Result<(), Iec958Error> {
        match self.mode() {
            ChannelStatusMode::Consumer => {
                let _ = self.decode_consumer()?;
            }
            ChannelStatusMode::Professional => {
                let _ = self.decode_professional()?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct ChannelStatusRegistry {
    controls: BTreeMap<String, ChannelStatusBlock>,
    passthrough_controls: BTreeSet<String>,
}

impl ChannelStatusRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, name: &str, block: ChannelStatusBlock) -> Result<(), Iec958Error> {
        if name.trim().is_empty() {
            return Err(Iec958Error::EmptyControlName);
        }
        if self.controls.contains_key(name) {
            return Err(Iec958Error::DuplicateControlName {
                name: name.to_string(),
            });
        }
        block.validate()?;
        if block.is_non_audio() {
            self.passthrough_controls.insert(name.to_string());
        }
        self.controls.insert(name.to_string(), block);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&ChannelStatusBlock, Iec958Error> {
        self.controls
            .get(name)
            .ok_or_else(|| Iec958Error::ControlNotFound {
                name: name.to_string(),
            })
    }

    pub fn passthrough_names(&self) -> &BTreeSet<String> {
        &self.passthrough_controls
    }

    pub fn len(&self) -> usize {
        self.controls.len()
    }

    pub fn is_empty(&self) -> bool {
        self.controls.is_empty()
    }

    pub fn validate_group_consistency(&self) -> Result<(), Iec958Error> {
        let mut iter = self.controls.iter();
        let Some((anchor_name, anchor_block)) = iter.next() else {
            return Ok(());
        };
        let anchor_mode = anchor_block.mode();
        let anchor_rate = anchor_block.sample_rate()?;
        for (name, block) in iter {
            if block.mode() != anchor_mode {
                return Err(Iec958Error::RegistryModeConflict {
                    control_a: anchor_name.clone(),
                    control_b: name.clone(),
                });
            }
            let rate = block.sample_rate()?;
            if rate != anchor_rate {
                return Err(Iec958Error::RegistrySampleRateConflict {
                    control_a: anchor_name.clone(),
                    control_b: name.clone(),
                });
            }
        }
        Ok(())
    }
}

pub fn compute_aes3_crc8(bytes: &[u8; AES3_CRC_LEN]) -> u8 {
    let mut crc = AES3_CRC_INIT;
    for &byte in bytes {
        crc ^= byte;
        for _ in 0..8 {
            if (crc & 0x01) != 0 {
                crc = (crc >> 1) ^ AES3_CRC_POLY_REFLECTED;
            } else {
                crc >>= 1;
            }
        }
    }
    crc
}

pub fn verify_aes3_crc8(bytes: &[u8; CHANNEL_STATUS_LEN]) -> bool {
    let mut crc_input = [0u8; AES3_CRC_LEN];
    crc_input.copy_from_slice(&bytes[0..AES3_CRC_LEN]);
    compute_aes3_crc8(&crc_input) == bytes[23]
}

pub fn default_consumer_pcm_bytes(
    rate: SampleRate,
    word_len: WordLength,
) -> Result<[u8; CHANNEL_STATUS_LEN], Iec958Error> {
    let mut status = ConsumerStatus::default_pcm_48k_24bit();
    status.sample_rate = rate;
    status.original_sample_rate = rate;
    status.max_word_length_24 = matches!(
        word_len,
        WordLength::Bits21 | WordLength::Bits22 | WordLength::Bits23 | WordLength::Bits24
    );
    status.word_length = word_len;
    status.encode_bytes()
}

pub fn default_professional_pcm_bytes(
    rate: SampleRate,
    word_len: WordLength,
) -> Result<[u8; CHANNEL_STATUS_LEN], Iec958Error> {
    let mut status = ProfessionalStatus::default_pcm_48k_24bit();
    status.sample_rate = rate;
    status.word_length = word_len;
    status.encode_bytes()
}

fn encode_consumer_sample_rate(rate: SampleRate) -> Result<u8, Iec958Error> {
    match rate {
        SampleRate::Hz44100 => Ok(0x00),
        SampleRate::NotIndicated => Ok(0x01),
        SampleRate::Hz48000 => Ok(0x02),
        SampleRate::Hz32000 => Ok(0x03),
        SampleRate::Hz88200 => Ok(0x08),
        SampleRate::Hz768000 => Ok(0x09),
        SampleRate::Hz96000 => Ok(0x0A),
        SampleRate::Hz176400 => Ok(0x0C),
        SampleRate::Hz192000 => Ok(0x0E),
        other => Err(Iec958Error::UnsupportedSampleRateForMode {
            mode: ChannelStatusMode::Consumer,
            rate: other,
        }),
    }
}

fn decode_consumer_sample_rate(raw_fs: u8) -> Result<SampleRate, Iec958Error> {
    match raw_fs {
        0x00 => Ok(SampleRate::Hz44100),
        0x01 => Ok(SampleRate::NotIndicated),
        0x02 => Ok(SampleRate::Hz48000),
        0x03 => Ok(SampleRate::Hz32000),
        0x08 => Ok(SampleRate::Hz88200),
        0x09 => Ok(SampleRate::Hz768000),
        0x0A => Ok(SampleRate::Hz96000),
        0x0C => Ok(SampleRate::Hz176400),
        0x0E => Ok(SampleRate::Hz192000),
        other => Err(Iec958Error::ReservedConsumerSampleRate { raw_fs: other }),
    }
}

fn encode_consumer_original_sample_rate(rate: SampleRate) -> Result<u8, Iec958Error> {
    match rate {
        SampleRate::NotIndicated => Ok(0x00),
        SampleRate::Hz44100 => Ok(0x0F),
        SampleRate::Hz48000 => Ok(0x0D),
        SampleRate::Hz32000 => Ok(0x0C),
        SampleRate::Hz88200 => Ok(0x07),
        SampleRate::Hz96000 => Ok(0x05),
        SampleRate::Hz176400 => Ok(0x03),
        SampleRate::Hz192000 => Ok(0x01),
        other => Err(Iec958Error::UnsupportedSampleRateForMode {
            mode: ChannelStatusMode::Consumer,
            rate: other,
        }),
    }
}

fn decode_consumer_original_sample_rate(raw_fs: u8) -> Result<SampleRate, Iec958Error> {
    match raw_fs {
        0x00 => Ok(SampleRate::NotIndicated),
        0x0F => Ok(SampleRate::Hz44100),
        0x0D => Ok(SampleRate::Hz48000),
        0x0C => Ok(SampleRate::Hz32000),
        0x07 => Ok(SampleRate::Hz88200),
        0x05 => Ok(SampleRate::Hz96000),
        0x03 => Ok(SampleRate::Hz176400),
        0x01 => Ok(SampleRate::Hz192000),
        other => Err(Iec958Error::ReservedConsumerSampleRate { raw_fs: other }),
    }
}

fn encode_consumer_word_length(max_24: bool, word_length: WordLength) -> Result<u8, Iec958Error> {
    match (max_24, word_length) {
        (_, WordLength::NotIndicated) => Ok(0x00),
        (false, WordLength::Bits16) | (true, WordLength::Bits20) => Ok(0x01),
        (false, WordLength::Bits18) | (true, WordLength::Bits22) => Ok(0x02),
        (false, WordLength::Bits19) | (true, WordLength::Bits23) => Ok(0x04),
        (false, WordLength::Bits20) | (true, WordLength::Bits24) => Ok(0x05),
        (false, WordLength::Bits17) | (true, WordLength::Bits21) => Ok(0x06),
        (_, other) => Err(Iec958Error::UnsupportedWordLengthForMode {
            mode: ChannelStatusMode::Consumer,
            word_length: other,
        }),
    }
}

fn decode_consumer_word_length(max_24: bool, raw_word: u8) -> Result<WordLength, Iec958Error> {
    match (max_24, raw_word) {
        (_, 0x00) => Ok(WordLength::NotIndicated),
        (false, 0x01) => Ok(WordLength::Bits16),
        (false, 0x02) => Ok(WordLength::Bits18),
        (false, 0x04) => Ok(WordLength::Bits19),
        (false, 0x05) => Ok(WordLength::Bits20),
        (false, 0x06) => Ok(WordLength::Bits17),
        (true, 0x01) => Ok(WordLength::Bits20),
        (true, 0x02) => Ok(WordLength::Bits22),
        (true, 0x04) => Ok(WordLength::Bits23),
        (true, 0x05) => Ok(WordLength::Bits24),
        (true, 0x06) => Ok(WordLength::Bits21),
        (_, other) => Err(Iec958Error::ReservedConsumerWordLength { raw_word: other }),
    }
}

fn encode_professional_sample_rate(rate: SampleRate) -> Result<(u8, u8), Iec958Error> {
    match rate {
        SampleRate::NotIndicated => Ok((0x00, 0x00)),
        SampleRate::Hz48000 => Ok((0x01, 0x00)),
        SampleRate::Hz44100 => Ok((0x02, 0x00)),
        SampleRate::Hz32000 => Ok((0x03, 0x00)),
        SampleRate::Hz24000 => Ok((0x00, 0x01)),
        SampleRate::Hz96000 => Ok((0x00, 0x02)),
        SampleRate::Hz192000 => Ok((0x00, 0x03)),
        SampleRate::Hz22050 => Ok((0x00, 0x09)),
        SampleRate::Hz88200 => Ok((0x00, 0x0A)),
        SampleRate::Hz176400 => Ok((0x00, 0x0B)),
        other => Err(Iec958Error::UnsupportedSampleRateForMode {
            mode: ChannelStatusMode::Professional,
            rate: other,
        }),
    }
}

fn decode_professional_sample_rate(base_fs: u8, ext_fs: u8) -> Result<SampleRate, Iec958Error> {
    match base_fs {
        0x01 => Ok(SampleRate::Hz48000),
        0x02 => Ok(SampleRate::Hz44100),
        0x03 => Ok(SampleRate::Hz32000),
        _ => match ext_fs {
            0x00 => Ok(SampleRate::NotIndicated),
            0x01 => Ok(SampleRate::Hz24000),
            0x02 => Ok(SampleRate::Hz96000),
            0x03 => Ok(SampleRate::Hz192000),
            0x09 => Ok(SampleRate::Hz22050),
            0x0A => Ok(SampleRate::Hz88200),
            0x0B => Ok(SampleRate::Hz176400),
            other => Err(Iec958Error::ReservedProfessionalExtSampleRate { raw_fs: other }),
        },
    }
}

fn encode_professional_word_length(word_length: WordLength) -> Result<u8, Iec958Error> {
    match word_length {
        WordLength::NotIndicated => Ok(0x00),
        WordLength::Bits16 | WordLength::Bits20 => Ok(0x01),
        WordLength::Bits18 | WordLength::Bits22 => Ok(0x02),
        WordLength::Bits19 | WordLength::Bits23 => Ok(0x04),
        WordLength::Bits24 => Ok(0x05),
        WordLength::Bits17 | WordLength::Bits21 => Ok(0x06),
    }
}

fn decode_professional_word_length(raw_word: u8) -> Result<WordLength, Iec958Error> {
    match raw_word {
        0x00 => Ok(WordLength::NotIndicated),
        0x01 => Ok(WordLength::Bits20),
        0x02 => Ok(WordLength::Bits22),
        0x04 => Ok(WordLength::Bits23),
        0x05 => Ok(WordLength::Bits24),
        0x06 => Ok(WordLength::Bits21),
        other => Err(Iec958Error::ReservedProfessionalWordLength { raw_word: other }),
    }
}

#[cfg(test)]
mod tests;
