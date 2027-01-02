use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const BLOCK_BYTES: usize = 24;
const BLOCK_BITS: usize = 192;
const CRC_DATA_BYTES: usize = 23;
const CRC_BYTE_INDEX: usize = 23;
const AES3_CRC8_POLY: u8 = 0x1D;
const AES3_CRC8_INIT: u8 = 0xFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrameFormat {
    ConsumerSpdif,
    ProfessionalAes3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioContentKind {
    LinearPcm,
    NonAudioData,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreEmphasis {
    NotIndicated,
    None,
    Emphasis50_15Us,
    CcittJ17,
    Reserved(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleRateSource {
    Unspecified,
    PrimaryHeader,
    ExtendedByte4,
    ConsumerByte3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DecodedSampleRate {
    pub hz: Option<u32>,
    pub raw_code: u8,
    pub source: SampleRateSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EffectiveWordLength {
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
    Reserved(u8),
}

impl EffectiveWordLength {
    pub fn as_bits(self) -> Option<u8> {
        match self {
            Self::Bits16 => Some(16),
            Self::Bits17 => Some(17),
            Self::Bits18 => Some(18),
            Self::Bits19 => Some(19),
            Self::Bits20 => Some(20),
            Self::Bits21 => Some(21),
            Self::Bits22 => Some(22),
            Self::Bits23 => Some(23),
            Self::Bits24 => Some(24),
            Self::NotIndicated | Self::Reserved(_) => None,
        }
    }

    pub fn from_bits(bits: u8) -> Result<Self, ChannelStatusError> {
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
            other => Err(ChannelStatusError::UnsupportedWordLength(other)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MaxWordLength {
    Max20Bits,
    Max24Bits,
}

impl MaxWordLength {
    pub fn as_bits(self) -> u8 {
        match self {
            Self::Max20Bits => 20,
            Self::Max24Bits => 24,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuxBitsUse {
    NotDefined,
    MainAudioSamples,
    CoordinateWithOtherChannel,
    Reserved(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScmsCopyStage {
    Unrestricted,
    CopyOnceAllowed,
    NoMoreCopies,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScmsInfo {
    pub copyright_free: bool,
    pub original_flag: bool,
    pub category_code: u8,
    pub copy_stage: ScmsCopyStage,
}

impl ScmsInfo {
    pub fn allows_recording_copy(self) -> bool {
        !matches!(self.copy_stage, ScmsCopyStage::NoMoreCopies)
    }

    pub fn advance_after_copy(self) -> Self {
        match self.copy_stage {
            ScmsCopyStage::Unrestricted => self,
            ScmsCopyStage::CopyOnceAllowed => Self {
                copyright_free: false,
                original_flag: true,
                category_code: self.category_code,
                copy_stage: ScmsCopyStage::NoMoreCopies,
            },
            ScmsCopyStage::NoMoreCopies => self,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelMode {
    NotIndicated,
    TwoChannel,
    SingleChannel,
    PrimarySecondary,
    Stereophonic,
    Reserved(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubframePreamble {
    BlockStartB,
    SubframeAM,
    SubframeBW,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SubframeControlBits {
    pub preamble: SubframePreamble,
    pub audio_data_24bit: u32,
    pub validity: bool,
    pub user_data: bool,
    pub channel_status: bool,
    pub parity: bool,
}

impl SubframeControlBits {
    pub fn compute_even_parity(self) -> bool {
        let masked = self.audio_data_24bit & 0x00FF_FFFF;
        let mut ones = masked.count_ones();
        if self.validity {
            ones += 1;
        }
        if self.user_data {
            ones += 1;
        }
        if self.channel_status {
            ones += 1;
        }
        !ones.is_multiple_of(2)
    }

    pub fn verify_even_parity(self) -> bool {
        self.parity == self.compute_even_parity()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticCode {
    CrcMismatch,
    SampleRateMismatch,
    SampleRateConflict,
    WordLengthExceedsContainer,
    WordLengthMismatch,
    ReservedPreEmphasis,
    PreEmphasisModeMismatch,
    ScmsCopyProhibited,
    FrameFormatMismatch,
    NonAudioWithWordLength,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticIssue {
    pub code: DiagnosticCode,
    pub severity: DiagnosticSeverity,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelStatusDiagnostics {
    pub compatible: bool,
    pub issues: Vec<DiagnosticIssue>,
    pub severity_counts: BTreeMap<DiagnosticSeverity, usize>,
    pub code_set: BTreeSet<DiagnosticCode>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChannelStatusError {
    InvalidByteLength(usize),
    InvalidBitLength(usize),
    BitIndexOutOfRange(usize),
    UnsupportedSampleRate(u32),
    UnsupportedWordLength(u8),
    UnsupportedPreEmphasis(FrameFormat, PreEmphasis),
    InvalidCategoryCode(u8),
}

impl fmt::Display for ChannelStatusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidByteLength(len) => {
                write!(f, "通道状态块字节长度无效：期望 24 字节，实际 {len} 字节")
            }
            Self::InvalidBitLength(len) => {
                write!(f, "通道状态块比特长度无效：期望 192 位，实际 {len} 位")
            }
            Self::BitIndexOutOfRange(idx) => {
                write!(f, "通道状态比特索引越界：有效范围为 0..192，实际为 {idx}")
            }
            Self::UnsupportedSampleRate(hz) => {
                write!(f, "不支持的采样率编码：{hz} Hz")
            }
            Self::UnsupportedWordLength(bits) => {
                write!(f, "不支持的有效字长编码：{bits} 位")
            }
            Self::UnsupportedPreEmphasis(format, emphasis) => {
                write!(f, "当前帧格式 {:?} 不支持预加重选项 {:?}", format, emphasis)
            }
            Self::InvalidCategoryCode(code) => {
                write!(f, "消费级类别码超出 7 位范围：0x{code:02X}")
            }
        }
    }
}

impl std::error::Error for ChannelStatusError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelStatusBlock {
    bytes: [u8; BLOCK_BYTES],
}

impl ChannelStatusBlock {
    pub fn from_bytes(bytes: [u8; BLOCK_BYTES]) -> Self {
        Self { bytes }
    }

    pub fn from_slice(slice: &[u8]) -> Result<Self, ChannelStatusError> {
        if slice.len() != BLOCK_BYTES {
            return Err(ChannelStatusError::InvalidByteLength(slice.len()));
        }
        let mut bytes = [0u8; BLOCK_BYTES];
        bytes.copy_from_slice(slice);
        Ok(Self { bytes })
    }

    pub fn from_bits_lsb_first(bits: &[bool]) -> Result<Self, ChannelStatusError> {
        if bits.len() != BLOCK_BITS {
            return Err(ChannelStatusError::InvalidBitLength(bits.len()));
        }
        let mut bytes = [0u8; BLOCK_BYTES];
        for (idx, bit) in bits.iter().copied().enumerate() {
            if bit {
                let byte_idx = idx / 8;
                let bit_idx = idx % 8;
                bytes[byte_idx] |= 1u8 << bit_idx;
            }
        }
        Ok(Self { bytes })
    }

    pub fn to_bits_lsb_first(self) -> [bool; BLOCK_BITS] {
        let mut bits = [false; BLOCK_BITS];
        for (byte_idx, byte) in self.bytes.iter().copied().enumerate() {
            for bit_idx in 0..8 {
                bits[byte_idx * 8 + bit_idx] = (byte & (1u8 << bit_idx)) != 0;
            }
        }
        bits
    }

    pub fn get_bit(self, index: usize) -> Result<bool, ChannelStatusError> {
        if index >= BLOCK_BITS {
            return Err(ChannelStatusError::BitIndexOutOfRange(index));
        }
        let byte_idx = index / 8;
        let bit_idx = index % 8;
        Ok((self.bytes[byte_idx] & (1u8 << bit_idx)) != 0)
    }

    pub fn set_bit(&mut self, index: usize, value: bool) -> Result<(), ChannelStatusError> {
        if index >= BLOCK_BITS {
            return Err(ChannelStatusError::BitIndexOutOfRange(index));
        }
        let byte_idx = index / 8;
        let bit_idx = index % 8;
        if value {
            self.bytes[byte_idx] |= 1u8 << bit_idx;
        } else {
            self.bytes[byte_idx] &= !(1u8 << bit_idx);
        }
        Ok(())
    }

    pub fn as_bytes(&self) -> &[u8; BLOCK_BYTES] {
        &self.bytes
    }

    pub fn into_bytes(self) -> [u8; BLOCK_BYTES] {
        self.bytes
    }

    pub fn format(self) -> FrameFormat {
        if (self.bytes[0] & 0x01) != 0 {
            FrameFormat::ProfessionalAes3
        } else {
            FrameFormat::ConsumerSpdif
        }
    }

    pub fn stored_crc(self) -> u8 {
        self.bytes[CRC_BYTE_INDEX]
    }

    pub fn compute_crc(self) -> u8 {
        compute_aes3_crc8(&self.bytes[..CRC_DATA_BYTES])
    }

    pub fn verify_crc(self) -> bool {
        self.stored_crc() == self.compute_crc()
    }

    pub fn update_crc(&mut self) {
        self.bytes[CRC_BYTE_INDEX] = self.compute_crc();
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfessionalConfig {
    pub content_kind: AudioContentKind,
    pub locked: bool,
    pub pre_emphasis: PreEmphasis,
    pub sample_rate_hz: Option<u32>,
    pub channel_mode: ChannelMode,
    pub aux_bits_use: AuxBitsUse,
    pub max_word_length: MaxWordLength,
    pub effective_word_length: EffectiveWordLength,
    pub source_origin: [u8; 4],
    pub destination_origin: [u8; 4],
}

impl Default for ProfessionalConfig {
    fn default() -> Self {
        Self {
            content_kind: AudioContentKind::LinearPcm,
            locked: true,
            pre_emphasis: PreEmphasis::None,
            sample_rate_hz: Some(48_000),
            channel_mode: ChannelMode::Stereophonic,
            aux_bits_use: AuxBitsUse::MainAudioSamples,
            max_word_length: MaxWordLength::Max24Bits,
            effective_word_length: EffectiveWordLength::Bits24,
            source_origin: [0u8; 4],
            destination_origin: [0u8; 4],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsumerConfig {
    pub content_kind: AudioContentKind,
    pub pre_emphasis: PreEmphasis,
    pub copyright_free: bool,
    pub original_flag: bool,
    pub category_code: u8,
    pub sample_rate_hz: Option<u32>,
    pub max_word_length: MaxWordLength,
    pub effective_word_length: EffectiveWordLength,
    pub include_crc: bool,
}

impl Default for ConsumerConfig {
    fn default() -> Self {
        Self {
            content_kind: AudioContentKind::LinearPcm,
            pre_emphasis: PreEmphasis::None,
            copyright_free: true,
            original_flag: false,
            category_code: 0x00,
            sample_rate_hz: Some(44_100),
            max_word_length: MaxWordLength::Max24Bits,
            effective_word_length: EffectiveWordLength::Bits16,
            include_crc: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedChannelStatus {
    pub format: FrameFormat,
    pub content_kind: AudioContentKind,
    pub pre_emphasis: PreEmphasis,
    pub primary_sample_rate: DecodedSampleRate,
    pub extended_sample_rate: Option<DecodedSampleRate>,
    pub channel_mode: ChannelMode,
    pub aux_bits_use: AuxBitsUse,
    pub max_word_length: MaxWordLength,
    pub effective_word_length: EffectiveWordLength,
    pub scms: Option<ScmsInfo>,
    pub locked: Option<bool>,
    pub stored_crc: u8,
    pub computed_crc: u8,
    pub crc_valid: bool,
    pub source_origin: Option<[u8; 4]>,
    pub destination_origin: Option<[u8; 4]>,
}

pub fn crc8_polynomial() -> u8 {
    AES3_CRC8_POLY
}

pub fn compute_aes3_crc8(bytes: &[u8]) -> u8 {
    let mut crc = AES3_CRC8_INIT;
    for byte in bytes.iter().copied() {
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

pub fn encode_professional_block(
    config: &ProfessionalConfig,
) -> Result<ChannelStatusBlock, ChannelStatusError> {
    let mut bytes = [0u8; BLOCK_BYTES];
    bytes[0] |= 0x01;
    if matches!(config.content_kind, AudioContentKind::NonAudioData) {
        bytes[0] |= 0x02;
    }
    if !config.locked {
        bytes[0] |= 0x20;
    }
    let emphasis_bits = match config.pre_emphasis {
        PreEmphasis::NotIndicated => 0b000,
        PreEmphasis::None => 0b100,
        PreEmphasis::Emphasis50_15Us => 0b110,
        PreEmphasis::CcittJ17 => 0b111,
        PreEmphasis::Reserved(_) => {
            return Err(ChannelStatusError::UnsupportedPreEmphasis(
                FrameFormat::ProfessionalAes3,
                config.pre_emphasis,
            ));
        }
    };
    bytes[0] |= (emphasis_bits & 0x07) << 2;

    match config.sample_rate_hz {
        None => {}
        Some(48_000) => {
            bytes[0] |= 0b01 << 6;
            bytes[4] |= 0b1001 << 3;
        }
        Some(44_100) => {
            bytes[0] |= 0b10 << 6;
            bytes[4] |= 0b1000 << 3;
        }
        Some(32_000) => {
            bytes[0] |= 0b11 << 6;
            bytes[4] |= 0b0111 << 3;
        }
        Some(22_050) => bytes[4] |= 0b0100 << 3,
        Some(24_000) => bytes[4] |= 0b0001 << 3,
        Some(88_200) => bytes[4] |= 0b0101 << 3,
        Some(96_000) => bytes[4] |= 0b0010 << 3,
        Some(176_400) => bytes[4] |= 0b0110 << 3,
        Some(192_000) => bytes[4] |= 0b0011 << 3,
        Some(other) => return Err(ChannelStatusError::UnsupportedSampleRate(other)),
    }

    let channel_bits = match config.channel_mode {
        ChannelMode::NotIndicated => 0b0000,
        ChannelMode::TwoChannel => 0b0001,
        ChannelMode::SingleChannel => 0b0010,
        ChannelMode::PrimarySecondary => 0b0011,
        ChannelMode::Stereophonic => 0b0100,
        ChannelMode::Reserved(raw) => raw & 0x0F,
    };
    bytes[1] |= channel_bits & 0x0F;

    let aux_bits = match config.aux_bits_use {
        AuxBitsUse::NotDefined => 0b000,
        AuxBitsUse::MainAudioSamples => 0b001,
        AuxBitsUse::CoordinateWithOtherChannel => 0b010,
        AuxBitsUse::Reserved(raw) => raw & 0x07,
    };
    bytes[2] |= aux_bits & 0x07;

    let (use_max_24, word_code) =
        encode_word_length_pair(config.max_word_length, config.effective_word_length)?;
    if use_max_24 {
        bytes[2] |= aux_bits_for_max_24();
    }
    bytes[2] |= (word_code & 0x07) << 3;

    bytes[6..10].copy_from_slice(&config.source_origin);
    bytes[10..14].copy_from_slice(&config.destination_origin);
    bytes[CRC_BYTE_INDEX] = compute_aes3_crc8(&bytes[..CRC_DATA_BYTES]);

    Ok(ChannelStatusBlock::from_bytes(bytes))
}

fn aux_bits_for_max_24() -> u8 {
    0b001
}

fn encode_word_length_pair(
    max_len: MaxWordLength,
    effective: EffectiveWordLength,
) -> Result<(bool, u8), ChannelStatusError> {
    match (max_len, effective) {
        (MaxWordLength::Max20Bits, EffectiveWordLength::NotIndicated) => Ok((false, 0b000)),
        (MaxWordLength::Max20Bits, EffectiveWordLength::Bits16) => Ok((false, 0b001)),
        (MaxWordLength::Max20Bits, EffectiveWordLength::Bits17) => Ok((false, 0b110)),
        (MaxWordLength::Max20Bits, EffectiveWordLength::Bits18) => Ok((false, 0b010)),
        (MaxWordLength::Max20Bits, EffectiveWordLength::Bits19) => Ok((false, 0b100)),
        (MaxWordLength::Max20Bits, EffectiveWordLength::Bits20) => Ok((false, 0b101)),
        (MaxWordLength::Max24Bits, EffectiveWordLength::NotIndicated) => Ok((true, 0b000)),
        (MaxWordLength::Max24Bits, EffectiveWordLength::Bits20) => Ok((true, 0b001)),
        (MaxWordLength::Max24Bits, EffectiveWordLength::Bits21) => Ok((true, 0b110)),
        (MaxWordLength::Max24Bits, EffectiveWordLength::Bits22) => Ok((true, 0b010)),
        (MaxWordLength::Max24Bits, EffectiveWordLength::Bits23) => Ok((true, 0b100)),
        (MaxWordLength::Max24Bits, EffectiveWordLength::Bits24) => Ok((true, 0b101)),
        (MaxWordLength::Max24Bits, EffectiveWordLength::Bits16) => Ok((false, 0b001)),
        (MaxWordLength::Max24Bits, EffectiveWordLength::Bits17) => Ok((false, 0b110)),
        (MaxWordLength::Max24Bits, EffectiveWordLength::Bits18) => Ok((false, 0b010)),
        (MaxWordLength::Max24Bits, EffectiveWordLength::Bits19) => Ok((false, 0b100)),
        (_, other) => {
            let bits = match other.as_bits() {
                Some(value) => value,
                None => 0,
            };
            Err(ChannelStatusError::UnsupportedWordLength(bits))
        }
    }
}

fn decode_word_length_pair(max_len: MaxWordLength, code: u8) -> EffectiveWordLength {
    match (max_len, code & 0x07) {
        (_, 0b000) => EffectiveWordLength::NotIndicated,
        (MaxWordLength::Max20Bits, 0b001) => EffectiveWordLength::Bits16,
        (MaxWordLength::Max20Bits, 0b110) => EffectiveWordLength::Bits17,
        (MaxWordLength::Max20Bits, 0b010) => EffectiveWordLength::Bits18,
        (MaxWordLength::Max20Bits, 0b100) => EffectiveWordLength::Bits19,
        (MaxWordLength::Max20Bits, 0b101) => EffectiveWordLength::Bits20,
        (MaxWordLength::Max24Bits, 0b001) => EffectiveWordLength::Bits20,
        (MaxWordLength::Max24Bits, 0b110) => EffectiveWordLength::Bits21,
        (MaxWordLength::Max24Bits, 0b010) => EffectiveWordLength::Bits22,
        (MaxWordLength::Max24Bits, 0b100) => EffectiveWordLength::Bits23,
        (MaxWordLength::Max24Bits, 0b101) => EffectiveWordLength::Bits24,
        (_, raw) => EffectiveWordLength::Reserved(raw),
    }
}

pub fn encode_consumer_block(
    config: &ConsumerConfig,
) -> Result<ChannelStatusBlock, ChannelStatusError> {
    if config.category_code > 0x7F {
        return Err(ChannelStatusError::InvalidCategoryCode(
            config.category_code,
        ));
    }

    let mut bytes = [0u8; BLOCK_BYTES];
    if matches!(config.content_kind, AudioContentKind::NonAudioData) {
        bytes[0] |= 0x02;
    }
    if config.copyright_free {
        bytes[0] |= 0x04;
    }
    match config.pre_emphasis {
        PreEmphasis::NotIndicated | PreEmphasis::None => {}
        PreEmphasis::Emphasis50_15Us => bytes[0] |= 0x08,
        PreEmphasis::CcittJ17 | PreEmphasis::Reserved(_) => {
            return Err(ChannelStatusError::UnsupportedPreEmphasis(
                FrameFormat::ConsumerSpdif,
                config.pre_emphasis,
            ));
        }
    }

    bytes[1] = (config.category_code & 0x7F) | if config.original_flag { 0x80 } else { 0x00 };

    let sr_code = match config.sample_rate_hz {
        None => 0b0001,
        Some(44_100) => 0b0000,
        Some(48_000) => 0b0010,
        Some(32_000) => 0b0011,
        Some(22_050) => 0b0100,
        Some(24_000) => 0b0110,
        Some(88_200) => 0b1000,
        Some(96_000) => 0b1010,
        Some(176_400) => 0b1100,
        Some(192_000) => 0b1110,
        Some(other) => return Err(ChannelStatusError::UnsupportedSampleRate(other)),
    };
    bytes[3] |= sr_code & 0x0F;

    let (use_max_24, word_code) =
        encode_word_length_pair(config.max_word_length, config.effective_word_length)?;
    if use_max_24 {
        bytes[4] |= 0x01;
    }
    bytes[4] |= (word_code & 0x07) << 1;

    if config.include_crc {
        bytes[CRC_BYTE_INDEX] = compute_aes3_crc8(&bytes[..CRC_DATA_BYTES]);
    }

    Ok(ChannelStatusBlock::from_bytes(bytes))
}

pub fn parse_channel_status(block: ChannelStatusBlock) -> ParsedChannelStatus {
    let bytes = block.as_bytes();
    let format = block.format();
    let content_kind = if (bytes[0] & 0x02) != 0 {
        AudioContentKind::NonAudioData
    } else {
        AudioContentKind::LinearPcm
    };
    let stored_crc = block.stored_crc();
    let computed_crc = block.compute_crc();
    let crc_valid = stored_crc == computed_crc;

    match format {
        FrameFormat::ProfessionalAes3 => {
            let locked = Some((bytes[0] & 0x20) == 0);
            let emphasis_raw = (bytes[0] >> 2) & 0x07;
            let pre_emphasis = match emphasis_raw {
                0b000 => PreEmphasis::NotIndicated,
                0b100 => PreEmphasis::None,
                0b110 => PreEmphasis::Emphasis50_15Us,
                0b111 => PreEmphasis::CcittJ17,
                other => PreEmphasis::Reserved(other),
            };

            let primary_raw = (bytes[0] >> 6) & 0x03;
            let primary_hz = match primary_raw {
                0b01 => Some(48_000),
                0b10 => Some(44_100),
                0b11 => Some(32_000),
                _ => None,
            };
            let primary_sample_rate = DecodedSampleRate {
                hz: primary_hz,
                raw_code: primary_raw,
                source: if primary_raw == 0 {
                    SampleRateSource::Unspecified
                } else {
                    SampleRateSource::PrimaryHeader
                },
            };

            let ext_raw = (bytes[4] >> 3) & 0x0F;
            let extended_sample_rate = if ext_raw == 0 {
                None
            } else {
                let ext_hz = match ext_raw {
                    0b0001 => Some(24_000),
                    0b0010 => Some(96_000),
                    0b0011 => Some(192_000),
                    0b0100 => Some(22_050),
                    0b0101 => Some(88_200),
                    0b0110 => Some(176_400),
                    0b0111 => Some(32_000),
                    0b1000 => Some(44_100),
                    0b1001 => Some(48_000),
                    _ => None,
                };
                Some(DecodedSampleRate {
                    hz: ext_hz,
                    raw_code: ext_raw,
                    source: SampleRateSource::ExtendedByte4,
                })
            };

            let channel_mode = match bytes[1] & 0x0F {
                0b0000 => ChannelMode::NotIndicated,
                0b0001 => ChannelMode::TwoChannel,
                0b0010 => ChannelMode::SingleChannel,
                0b0011 => ChannelMode::PrimarySecondary,
                0b0100 => ChannelMode::Stereophonic,
                other => ChannelMode::Reserved(other),
            };

            let aux_raw = bytes[2] & 0x07;
            let aux_bits_use = match aux_raw {
                0b000 => AuxBitsUse::NotDefined,
                0b001 => AuxBitsUse::MainAudioSamples,
                0b010 => AuxBitsUse::CoordinateWithOtherChannel,
                other => AuxBitsUse::Reserved(other),
            };

            let max_word_length = if aux_raw == 0b001 {
                MaxWordLength::Max24Bits
            } else {
                MaxWordLength::Max20Bits
            };
            let word_code = (bytes[2] >> 3) & 0x07;
            let effective_word_length = decode_word_length_pair(max_word_length, word_code);

            let mut source_origin = [0u8; 4];
            source_origin.copy_from_slice(&bytes[6..10]);
            let mut destination_origin = [0u8; 4];
            destination_origin.copy_from_slice(&bytes[10..14]);

            ParsedChannelStatus {
                format,
                content_kind,
                pre_emphasis,
                primary_sample_rate,
                extended_sample_rate,
                channel_mode,
                aux_bits_use,
                max_word_length,
                effective_word_length,
                scms: None,
                locked,
                stored_crc,
                computed_crc,
                crc_valid,
                source_origin: Some(source_origin),
                destination_origin: Some(destination_origin),
            }
        }
        FrameFormat::ConsumerSpdif => {
            let emphasis_raw = (bytes[0] >> 3) & 0x07;
            let pre_emphasis = match emphasis_raw {
                0b000 => PreEmphasis::None,
                0b001 => PreEmphasis::Emphasis50_15Us,
                other => PreEmphasis::Reserved(other),
            };

            let copyright_free = (bytes[0] & 0x04) != 0;
            let original_flag = (bytes[1] & 0x80) != 0;
            let category_code = bytes[1] & 0x7F;
            let copy_stage = if copyright_free {
                ScmsCopyStage::Unrestricted
            } else if original_flag {
                ScmsCopyStage::NoMoreCopies
            } else {
                ScmsCopyStage::CopyOnceAllowed
            };
            let scms = Some(ScmsInfo {
                copyright_free,
                original_flag,
                category_code,
                copy_stage,
            });

            let sr_raw = bytes[3] & 0x0F;
            let sr_hz = match sr_raw {
                0b0000 => Some(44_100),
                0b0001 => None,
                0b0010 => Some(48_000),
                0b0011 => Some(32_000),
                0b0100 => Some(22_050),
                0b0110 => Some(24_000),
                0b1000 => Some(88_200),
                0b1010 => Some(96_000),
                0b1100 => Some(176_400),
                0b1110 => Some(192_000),
                _ => None,
            };
            let primary_sample_rate = DecodedSampleRate {
                hz: sr_hz,
                raw_code: sr_raw,
                source: if sr_raw == 0b0001 {
                    SampleRateSource::Unspecified
                } else {
                    SampleRateSource::ConsumerByte3
                },
            };

            let max_word_length = if (bytes[4] & 0x01) != 0 {
                MaxWordLength::Max24Bits
            } else {
                MaxWordLength::Max20Bits
            };
            let word_code = (bytes[4] >> 1) & 0x07;
            let effective_word_length = decode_word_length_pair(max_word_length, word_code);

            ParsedChannelStatus {
                format,
                content_kind,
                pre_emphasis,
                primary_sample_rate,
                extended_sample_rate: None,
                channel_mode: ChannelMode::NotIndicated,
                aux_bits_use: AuxBitsUse::NotDefined,
                max_word_length,
                effective_word_length,
                scms,
                locked: None,
                stored_crc,
                computed_crc,
                crc_valid,
                source_origin: None,
                destination_origin: None,
            }
        }
    }
}

pub fn resolve_declared_sample_rate(parsed: &ParsedChannelStatus) -> Option<u32> {
    if let Some(ext) = parsed.extended_sample_rate
        && let Some(hz) = ext.hz
    {
        return Some(hz);
    }
    parsed.primary_sample_rate.hz
}

pub fn diagnose_consistency(
    block: ChannelStatusBlock,
    target_format: Option<FrameFormat>,
    target_sample_rate_hz: Option<u32>,
    target_word_length_bits: Option<u8>,
) -> ChannelStatusDiagnostics {
    let parsed = parse_channel_status(block);
    let mut issues = Vec::new();

    if let Some(fmt_req) = target_format
        && parsed.format != fmt_req
    {
        issues.push(DiagnosticIssue {
            code: DiagnosticCode::FrameFormatMismatch,
            severity: DiagnosticSeverity::Error,
            message: format!(
                "帧格式不匹配：期望 {:?}，实际解码为 {:?}",
                fmt_req, parsed.format
            ),
        });
    }

    match parsed.format {
        FrameFormat::ProfessionalAes3 => {
            if !parsed.crc_valid {
                issues.push(DiagnosticIssue {
                    code: DiagnosticCode::CrcMismatch,
                    severity: DiagnosticSeverity::Error,
                    message: format!(
                        "专业 AES3 CRC-8 校验失败：块内值为 0x{:02X}，计算值为 0x{:02X}",
                        parsed.stored_crc, parsed.computed_crc
                    ),
                });
            }
        }
        FrameFormat::ConsumerSpdif => {
            if parsed.stored_crc != 0 && !parsed.crc_valid {
                issues.push(DiagnosticIssue {
                    code: DiagnosticCode::CrcMismatch,
                    severity: DiagnosticSeverity::Warning,
                    message: format!(
                        "消费级 S/PDIF 尾字节非零且与 CRC-8 不匹配：块内值为 0x{:02X}，计算值为 0x{:02X}",
                        parsed.stored_crc, parsed.computed_crc
                    ),
                });
            }
        }
    }

    if let (Some(p_hz), Some(ext)) = (parsed.primary_sample_rate.hz, parsed.extended_sample_rate)
        && let Some(e_hz) = ext.hz
        && p_hz != e_hz
    {
        issues.push(DiagnosticIssue {
            code: DiagnosticCode::SampleRateConflict,
            severity: DiagnosticSeverity::Error,
            message: format!(
                "专业帧采样率字段冲突：字节 0 声明 {p_hz} Hz，字节 4 扩展字段声明 {e_hz} Hz"
            ),
        });
    }

    if let Some(sr_req) = target_sample_rate_hz
        && let Some(decl_hz) = resolve_declared_sample_rate(&parsed)
        && decl_hz != sr_req
    {
        issues.push(DiagnosticIssue {
            code: DiagnosticCode::SampleRateMismatch,
            severity: DiagnosticSeverity::Error,
            message: format!("采样率不一致：预期 {sr_req} Hz，通道状态声明为 {decl_hz} Hz"),
        });
    }

    if let Some(eff_bits) = parsed.effective_word_length.as_bits() {
        let max_bits = parsed.max_word_length.as_bits();
        if eff_bits > max_bits {
            issues.push(DiagnosticIssue {
                code: DiagnosticCode::WordLengthExceedsContainer,
                severity: DiagnosticSeverity::Error,
                message: format!("有效字长 {eff_bits} 位超过最大容器字长 {max_bits} 位"),
            });
        }
        if let Some(bits_req) = target_word_length_bits
            && eff_bits != bits_req
        {
            issues.push(DiagnosticIssue {
                code: DiagnosticCode::WordLengthMismatch,
                severity: DiagnosticSeverity::Warning,
                message: format!(
                    "有效字长不一致：预期 {bits_req} 位，通道状态声明为 {eff_bits} 位"
                ),
            });
        }
    }

    if let PreEmphasis::Reserved(raw) = parsed.pre_emphasis {
        issues.push(DiagnosticIssue {
            code: DiagnosticCode::ReservedPreEmphasis,
            severity: DiagnosticSeverity::Warning,
            message: format!("预加重字段包含保留编码值：0b{raw:03b}"),
        });
    }

    if matches!(parsed.format, FrameFormat::ConsumerSpdif)
        && matches!(parsed.pre_emphasis, PreEmphasis::CcittJ17)
    {
        issues.push(DiagnosticIssue {
            code: DiagnosticCode::PreEmphasisModeMismatch,
            severity: DiagnosticSeverity::Error,
            message: "消费级 S/PDIF 不支持 CCITT J.17 预加重模式".to_string(),
        });
    }

    if let Some(scms) = parsed.scms
        && matches!(scms.copy_stage, ScmsCopyStage::NoMoreCopies)
    {
        issues.push(DiagnosticIssue {
            code: DiagnosticCode::ScmsCopyProhibited,
            severity: DiagnosticSeverity::Info,
            message: format!(
                "SCMS 标记当前流禁止再次数字复制（类别码 0x{:02X}）",
                scms.category_code
            ),
        });
    }

    if matches!(parsed.content_kind, AudioContentKind::NonAudioData)
        && parsed.effective_word_length.as_bits().is_some()
    {
        issues.push(DiagnosticIssue {
            code: DiagnosticCode::NonAudioWithWordLength,
            severity: DiagnosticSeverity::Warning,
            message: "当前帧标记为非音频数据，但仍设置了线性 PCM 有效字长".to_string(),
        });
    }

    let mut severity_counts = BTreeMap::new();
    let mut code_set = BTreeSet::new();
    let mut has_error = false;
    for issue in &issues {
        *severity_counts.entry(issue.severity).or_insert(0) += 1;
        code_set.insert(issue.code);
        if matches!(issue.severity, DiagnosticSeverity::Error) {
            has_error = true;
        }
    }

    ChannelStatusDiagnostics {
        compatible: !has_error,
        issues,
        severity_counts,
        code_set,
    }
}

pub fn diff_blocks(
    previous: ChannelStatusBlock,
    current: ChannelStatusBlock,
) -> BTreeMap<usize, (u8, u8)> {
    let mut diffs = BTreeMap::new();
    let a = previous.as_bytes();
    let b = current.as_bytes();
    for idx in 0..BLOCK_BYTES {
        if a[idx] != b[idx] {
            diffs.insert(idx, (a[idx], b[idx]));
        }
    }
    diffs
}

#[cfg(test)]
mod tests;
