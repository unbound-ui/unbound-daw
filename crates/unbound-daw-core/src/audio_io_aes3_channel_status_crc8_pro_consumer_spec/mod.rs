use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const BLOCK_BYTES: usize = 24;
const BLOCK_BITS: usize = 192;
const CRC_INIT: u8 = 0xFF;
const CRC_POLY_REFLECTED: u8 = 0xB8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelStatusMode {
    Consumer,
    Professional,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioContentFlag {
    LinearPcm,
    NonAudioData,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreEmphasis {
    NotIndicated,
    None,
    MicroSec50_15,
    CcittJ17,
    Reserved(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LockStatus {
    Locked,
    Unlocked,
    NotApplicable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleRateCode {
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
    Reserved(u8),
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
pub enum ClockAccuracy {
    LevelI,
    LevelII,
    LevelIII,
    NotMatched,
    NotApplicable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrcPolicy {
    RequiredForProfessional,
    StrictAllModes,
    SkipCheck,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrcStatus {
    Valid { expected: u8, actual: u8 },
    Invalid { expected: u8, actual: u8 },
    NotApplicableConsumer,
    Skipped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aes3Error {
    InvalidBlockLength { actual: usize },
    InvalidBitLength { actual: usize },
    CrcMismatch { expected: u8, actual: u8 },
}

impl fmt::Display for Aes3Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBlockLength { actual } => {
                write!(
                    f,
                    "通道状态块长度无效：需要 {} 字节，实际 {} 字节",
                    BLOCK_BYTES, actual
                )
            }
            Self::InvalidBitLength { actual } => {
                write!(
                    f,
                    "通道状态比特流长度无效：需要 {} 位，实际 {} 位",
                    BLOCK_BITS, actual
                )
            }
            Self::CrcMismatch { expected, actual } => {
                write!(
                    f,
                    "CRC-8 校验失败：期望 0x{:02X}，实际 0x{:02X}",
                    expected, actual
                )
            }
        }
    }
}

impl Error for Aes3Error {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedChannelStatusBlock {
    pub raw: [u8; BLOCK_BYTES],
    pub mode: ChannelStatusMode,
    pub content: AudioContentFlag,
    pub pre_emphasis: PreEmphasis,
    pub copyright_asserted: Option<bool>,
    pub four_channel_consumer: Option<bool>,
    pub lock_status: LockStatus,
    pub sample_rate: SampleRateCode,
    pub channel_mode: ChannelMode,
    pub category_code: Option<u8>,
    pub source_number: Option<u8>,
    pub channel_number: Option<u8>,
    pub clock_accuracy: ClockAccuracy,
    pub max_word_length_bits: Option<u8>,
    pub source_word_length_bits: Option<u8>,
    pub crc_status: CrcStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchAuditReport {
    pub total_blocks: usize,
    pub professional_blocks: usize,
    pub consumer_blocks: usize,
    pub crc_valid_blocks: usize,
    pub crc_invalid_blocks: usize,
    pub crc_skipped_blocks: usize,
    pub pre_emphasis_counts: BTreeMap<PreEmphasis, usize>,
    pub mode_counts: BTreeMap<ChannelStatusMode, usize>,
}

pub fn expected_block_bytes() -> usize {
    BLOCK_BYTES
}

pub fn expected_block_bits() -> usize {
    BLOCK_BITS
}

pub fn compute_aes3_crc8(payload: &[u8]) -> u8 {
    let mut crc = CRC_INIT;
    for &byte in payload {
        let mut current = byte;
        for _ in 0..8 {
            let input_bit = current & 1;
            let feedback = (crc & 1) ^ input_bit;
            crc >>= 1;
            if feedback != 0 {
                crc ^= CRC_POLY_REFLECTED;
            }
            current >>= 1;
        }
    }
    crc
}

pub fn stamp_professional_crc(block: &mut [u8; BLOCK_BYTES]) -> u8 {
    let crc = compute_aes3_crc8(&block[..BLOCK_BYTES - 1]);
    block[BLOCK_BYTES - 1] = crc;
    crc
}

pub fn verify_aes3_crc8(block: &[u8; BLOCK_BYTES]) -> CrcStatus {
    let expected = compute_aes3_crc8(&block[..BLOCK_BYTES - 1]);
    let actual = block[BLOCK_BYTES - 1];
    if expected == actual {
        CrcStatus::Valid { expected, actual }
    } else {
        CrcStatus::Invalid { expected, actual }
    }
}

pub fn pack_lsb_first_bits(bits: &[bool]) -> Result<[u8; BLOCK_BYTES], Aes3Error> {
    if bits.len() != BLOCK_BITS {
        return Err(Aes3Error::InvalidBitLength { actual: bits.len() });
    }
    let mut bytes = [0u8; BLOCK_BYTES];
    for (idx, &bit) in bits.iter().enumerate() {
        if bit {
            bytes[idx / 8] |= 1u8 << (idx % 8);
        }
    }
    Ok(bytes)
}

pub fn unpack_lsb_first_bits(block: &[u8; BLOCK_BYTES]) -> [bool; BLOCK_BITS] {
    let mut bits = [false; BLOCK_BITS];
    for (byte_idx, &byte) in block.iter().enumerate() {
        for bit_idx in 0..8 {
            bits[byte_idx * 8 + bit_idx] = ((byte >> bit_idx) & 1) != 0;
        }
    }
    bits
}

pub fn decode_mode(byte0: u8) -> ChannelStatusMode {
    if (byte0 & 0x01) != 0 {
        ChannelStatusMode::Professional
    } else {
        ChannelStatusMode::Consumer
    }
}

pub fn decode_content_flag(byte0: u8) -> AudioContentFlag {
    if (byte0 & 0x02) != 0 {
        AudioContentFlag::NonAudioData
    } else {
        AudioContentFlag::LinearPcm
    }
}

pub fn decode_pre_emphasis(mode: ChannelStatusMode, byte0: u8) -> PreEmphasis {
    match mode {
        ChannelStatusMode::Professional => {
            let code = (byte0 >> 2) & 0x07;
            match code {
                0b000 => PreEmphasis::NotIndicated,
                0b100 => PreEmphasis::None,
                0b110 => PreEmphasis::MicroSec50_15,
                0b111 => PreEmphasis::CcittJ17,
                other => PreEmphasis::Reserved(other),
            }
        }
        ChannelStatusMode::Consumer => {
            if (byte0 & 0x08) != 0 {
                PreEmphasis::MicroSec50_15
            } else {
                PreEmphasis::None
            }
        }
    }
}

pub fn decode_professional_sample_rate(byte0: u8) -> SampleRateCode {
    match (byte0 >> 6) & 0x03 {
        0b00 => SampleRateCode::NotIndicated,
        0b01 => SampleRateCode::Hz48000,
        0b10 => SampleRateCode::Hz44100,
        0b11 => SampleRateCode::Hz32000,
        other => SampleRateCode::Reserved(other),
    }
}

pub fn decode_consumer_sample_rate(byte3: u8) -> SampleRateCode {
    match byte3 & 0x0F {
        0b0000 => SampleRateCode::Hz44100,
        0b0001 => SampleRateCode::NotIndicated,
        0b0010 => SampleRateCode::Hz48000,
        0b0011 => SampleRateCode::Hz32000,
        0b0100 => SampleRateCode::Hz22050,
        0b0110 => SampleRateCode::Hz24000,
        0b1000 => SampleRateCode::Hz88200,
        0b1010 => SampleRateCode::Hz96000,
        0b1100 => SampleRateCode::Hz176400,
        0b1110 => SampleRateCode::Hz192000,
        other => SampleRateCode::Reserved(other),
    }
}

pub fn decode_professional_channel_mode(byte1: u8) -> ChannelMode {
    match byte1 & 0x0F {
        0x0 => ChannelMode::NotIndicated,
        0x1 => ChannelMode::TwoChannel,
        0x2 => ChannelMode::SingleChannel,
        0x3 => ChannelMode::PrimarySecondary,
        0x4 => ChannelMode::Stereophonic,
        other => ChannelMode::Reserved(other),
    }
}

pub fn decode_consumer_clock_accuracy(byte3: u8) -> ClockAccuracy {
    match (byte3 >> 4) & 0x03 {
        0b00 => ClockAccuracy::LevelII,
        0b01 => ClockAccuracy::LevelI,
        0b10 => ClockAccuracy::LevelIII,
        _ => ClockAccuracy::NotMatched,
    }
}

pub fn decode_word_length(mode: ChannelStatusMode, byte_val: u8) -> (Option<u8>, Option<u8>) {
    match mode {
        ChannelStatusMode::Professional => {
            let max_bits = match byte_val & 0x07 {
                0b000 => 20,
                0b001 => 24,
                _ => return (None, None),
            };
            let source_bits = match (byte_val >> 3) & 0x07 {
                0b000 => None,
                0b001 => Some(max_bits - 3),
                0b010 => Some(max_bits - 1),
                0b011 => Some(max_bits - 4),
                0b100 => Some(max_bits - 2),
                0b101 => Some(max_bits),
                _ => None,
            };
            (Some(max_bits), source_bits)
        }
        ChannelStatusMode::Consumer => {
            let max_bits = if (byte_val & 0x01) != 0 { 24 } else { 20 };
            let source_bits = match (byte_val >> 1) & 0x07 {
                0b000 => None,
                0b001 => Some(max_bits - 4),
                0b010 => Some(max_bits - 2),
                0b011 => Some(max_bits - 1),
                0b100 => Some(max_bits - 3),
                0b101 => Some(max_bits),
                _ => None,
            };
            (Some(max_bits), source_bits)
        }
    }
}

pub fn parse_channel_status_block(
    bytes: &[u8],
    policy: CrcPolicy,
) -> Result<ParsedChannelStatusBlock, Aes3Error> {
    if bytes.len() != BLOCK_BYTES {
        return Err(Aes3Error::InvalidBlockLength {
            actual: bytes.len(),
        });
    }
    let mut raw = [0u8; BLOCK_BYTES];
    raw.copy_from_slice(bytes);

    let mode = decode_mode(raw[0]);
    let content = decode_content_flag(raw[0]);
    let pre_emphasis = decode_pre_emphasis(mode, raw[0]);

    let crc_status = match (mode, policy) {
        (_, CrcPolicy::SkipCheck) => CrcStatus::Skipped,
        (ChannelStatusMode::Consumer, CrcPolicy::RequiredForProfessional) => {
            CrcStatus::NotApplicableConsumer
        }
        (ChannelStatusMode::Professional, CrcPolicy::RequiredForProfessional)
        | (_, CrcPolicy::StrictAllModes) => {
            let status = verify_aes3_crc8(&raw);
            if let CrcStatus::Invalid { expected, actual } = status {
                return Err(Aes3Error::CrcMismatch { expected, actual });
            }
            status
        }
    };

    match mode {
        ChannelStatusMode::Professional => {
            let lock_status = if (raw[0] & 0x20) != 0 {
                LockStatus::Unlocked
            } else {
                LockStatus::Locked
            };
            let sample_rate = decode_professional_sample_rate(raw[0]);
            let channel_mode = decode_professional_channel_mode(raw[1]);
            let (max_word_length_bits, source_word_length_bits) = decode_word_length(mode, raw[2]);

            Ok(ParsedChannelStatusBlock {
                raw,
                mode,
                content,
                pre_emphasis,
                copyright_asserted: None,
                four_channel_consumer: None,
                lock_status,
                sample_rate,
                channel_mode,
                category_code: None,
                source_number: None,
                channel_number: None,
                clock_accuracy: ClockAccuracy::NotApplicable,
                max_word_length_bits,
                source_word_length_bits,
                crc_status,
            })
        }
        ChannelStatusMode::Consumer => {
            let copyright_asserted = Some((raw[0] & 0x04) == 0);
            let four_channel_consumer = Some((raw[0] & 0x20) != 0);
            let category_code = Some(raw[1]);
            let source_number = Some(raw[2] & 0x0F);
            let channel_number = Some((raw[2] >> 4) & 0x0F);
            let sample_rate = decode_consumer_sample_rate(raw[3]);
            let clock_accuracy = decode_consumer_clock_accuracy(raw[3]);
            let (max_word_length_bits, source_word_length_bits) = decode_word_length(mode, raw[4]);

            Ok(ParsedChannelStatusBlock {
                raw,
                mode,
                content,
                pre_emphasis,
                copyright_asserted,
                four_channel_consumer,
                lock_status: LockStatus::NotApplicable,
                sample_rate,
                channel_mode: ChannelMode::NotIndicated,
                category_code,
                source_number,
                channel_number,
                clock_accuracy,
                max_word_length_bits,
                source_word_length_bits,
                crc_status,
            })
        }
    }
}

pub fn parse_channel_status_bits(
    bits: &[bool],
    policy: CrcPolicy,
) -> Result<ParsedChannelStatusBlock, Aes3Error> {
    let raw = pack_lsb_first_bits(bits)?;
    parse_channel_status_block(&raw, policy)
}

pub fn audit_channel_status_blocks(blocks: &[&[u8]], policy: CrcPolicy) -> BatchAuditReport {
    let mut report = BatchAuditReport {
        total_blocks: blocks.len(),
        professional_blocks: 0,
        consumer_blocks: 0,
        crc_valid_blocks: 0,
        crc_invalid_blocks: 0,
        crc_skipped_blocks: 0,
        pre_emphasis_counts: BTreeMap::new(),
        mode_counts: BTreeMap::new(),
    };

    for bytes in blocks {
        if let Ok(parsed) = parse_channel_status_block(bytes, policy) {
            match parsed.mode {
                ChannelStatusMode::Professional => report.professional_blocks += 1,
                ChannelStatusMode::Consumer => report.consumer_blocks += 1,
            }
            match parsed.crc_status {
                CrcStatus::Valid { .. } => report.crc_valid_blocks += 1,
                CrcStatus::Invalid { .. } => report.crc_invalid_blocks += 1,
                CrcStatus::NotApplicableConsumer | CrcStatus::Skipped => {
                    report.crc_skipped_blocks += 1;
                }
            }
            *report
                .pre_emphasis_counts
                .entry(parsed.pre_emphasis)
                .or_insert(0) += 1;
            *report.mode_counts.entry(parsed.mode).or_insert(0) += 1;
        } else if bytes.len() == BLOCK_BYTES {
            let mode = decode_mode(bytes[0]);
            match mode {
                ChannelStatusMode::Professional => report.professional_blocks += 1,
                ChannelStatusMode::Consumer => report.consumer_blocks += 1,
            }
            *report.mode_counts.entry(mode).or_insert(0) += 1;
            report.crc_invalid_blocks += 1;
        }
    }

    report
}

#[cfg(test)]
mod tests;
