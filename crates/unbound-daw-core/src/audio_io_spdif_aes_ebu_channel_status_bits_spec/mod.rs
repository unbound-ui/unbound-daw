use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const CHANNEL_STATUS_BLOCK_LEN: usize = 24;
const AES3_CRC8_POLY: u8 = 0x1D;
const AES3_CRC8_INIT: u8 = 0xFF;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelStatusError {
    InvalidBlockLength { actual: usize },
    InvalidCrc { expected: u8, actual: u8 },
    UnsupportedConsumerMode { mode: u8 },
    InvalidNominalSampleRate { rate_hz: String },
    InvalidMeasuredSampleRate { rate_hz: String },
    InvalidLockTolerance { ppm: String },
    InvalidConfig { reason: String },
}

impl fmt::Display for ChannelStatusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBlockLength { actual } => {
                write!(f, "通道状态块长度无效：期望 24 字节，实际 {actual} 字节")
            }
            Self::InvalidCrc { expected, actual } => {
                write!(
                    f,
                    "AES/EBU CRC-8 校验失败：期望 0x{expected:02X}，实际 0x{actual:02X}"
                )
            }
            Self::UnsupportedConsumerMode { mode } => {
                write!(f, "不支持的 S/PDIF 消费级通道状态模式：{mode}")
            }
            Self::InvalidNominalSampleRate { rate_hz } => {
                write!(f, "标称采样率无效：{rate_hz} Hz")
            }
            Self::InvalidMeasuredSampleRate { rate_hz } => {
                write!(f, "实测采样率无效：{rate_hz} Hz")
            }
            Self::InvalidLockTolerance { ppm } => {
                write!(f, "时钟锁定容差无效：{ppm} ppm")
            }
            Self::InvalidConfig { reason } => {
                write!(f, "时钟锁定配置无效：{reason}")
            }
        }
    }
}

impl Error for ChannelStatusError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelStatusFormat {
    SpdifConsumer,
    AesEbuProfessional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioPayloadKind {
    LinearPcm,
    NonPcmData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreEmphasisKind {
    NotIndicated,
    None,
    Emphasis50Us15Us,
    CcittJ17,
    Reserved(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockAccuracyLevel {
    Level2Standard1000Ppm,
    Level1High50Ppm,
    Level3VariablePitch,
    Reserved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelModeKind {
    NotIndicated,
    TwoChannel,
    SingleChannel,
    PrimarySecondary,
    Stereophonic,
    Reserved(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CopyRightsStatus {
    CopyrightAsserted,
    CopyrightNotAsserted,
    NotApplicable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReferenceSignalGrade {
    NotReference,
    Grade1,
    Grade2,
    Reserved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelStatusWarning {
    CrcMismatch,
    SourceClockUnlocked,
    NonPcmPayloadDetected,
    PreEmphasisActive,
    SampleRateNotIndicated,
    WordLengthNotIndicated,
    VariablePitchClock,
    PullDownScalingActive,
}

impl ChannelStatusWarning {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::CrcMismatch => "crc_mismatch",
            Self::SourceClockUnlocked => "source_clock_unlocked",
            Self::NonPcmPayloadDetected => "non_pcm_payload_detected",
            Self::PreEmphasisActive => "pre_emphasis_active",
            Self::SampleRateNotIndicated => "sample_rate_not_indicated",
            Self::WordLengthNotIndicated => "word_length_not_indicated",
            Self::VariablePitchClock => "variable_pitch_clock",
            Self::PullDownScalingActive => "pull_down_scaling_active",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelStatusBlock {
    pub format: ChannelStatusFormat,
    pub payload_kind: AudioPayloadKind,
    pub pre_emphasis: PreEmphasisKind,
    pub copy_rights: CopyRightsStatus,
    pub lock_indicated: bool,
    pub sample_rate_hz: Option<u32>,
    pub pull_down_scaling: bool,
    pub word_length_bits: Option<u8>,
    pub max_word_length_bits: u8,
    pub channel_mode: ChannelModeKind,
    pub clock_accuracy: ClockAccuracyLevel,
    pub category_code: Option<u8>,
    pub source_number: Option<u8>,
    pub channel_number: Option<u8>,
    pub cgms_a_bits: Option<u8>,
    pub reference_grade: ReferenceSignalGrade,
    pub origin_tag: Option<String>,
    pub destination_tag: Option<String>,
    pub local_sample_address: Option<u32>,
    pub time_of_day_address: Option<u32>,
    pub crc_valid: Option<bool>,
    pub raw_bytes: [u8; CHANNEL_STATUS_BLOCK_LEN],
}

impl ChannelStatusBlock {
    pub fn warnings(&self) -> BTreeSet<ChannelStatusWarning> {
        let mut set = BTreeSet::new();
        if self.crc_valid == Some(false) {
            set.insert(ChannelStatusWarning::CrcMismatch);
        }
        if self.format == ChannelStatusFormat::AesEbuProfessional && !self.lock_indicated {
            set.insert(ChannelStatusWarning::SourceClockUnlocked);
        }
        if self.payload_kind == AudioPayloadKind::NonPcmData {
            set.insert(ChannelStatusWarning::NonPcmPayloadDetected);
        }
        if matches!(
            self.pre_emphasis,
            PreEmphasisKind::Emphasis50Us15Us | PreEmphasisKind::CcittJ17
        ) {
            set.insert(ChannelStatusWarning::PreEmphasisActive);
        }
        if self.sample_rate_hz.is_none() {
            set.insert(ChannelStatusWarning::SampleRateNotIndicated);
        }
        if self.word_length_bits.is_none() {
            set.insert(ChannelStatusWarning::WordLengthNotIndicated);
        }
        if self.clock_accuracy == ClockAccuracyLevel::Level3VariablePitch {
            set.insert(ChannelStatusWarning::VariablePitchClock);
        }
        if self.pull_down_scaling {
            set.insert(ChannelStatusWarning::PullDownScalingActive);
        }
        set
    }

    pub fn summary_map(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        let format_label = match self.format {
            ChannelStatusFormat::SpdifConsumer => "spdif_consumer",
            ChannelStatusFormat::AesEbuProfessional => "aes_ebu_professional",
        };
        map.insert(String::from("format"), String::from(format_label));
        let payload_label = match self.payload_kind {
            AudioPayloadKind::LinearPcm => "linear_pcm",
            AudioPayloadKind::NonPcmData => "non_pcm_data",
        };
        map.insert(String::from("payload_kind"), String::from(payload_label));
        map.insert(
            String::from("lock_indicated"),
            String::from(if self.lock_indicated { "true" } else { "false" }),
        );
        let rate_text = match self.sample_rate_hz {
            Some(rate) => rate.to_string(),
            None => String::from("unknown"),
        };
        map.insert(String::from("sample_rate_hz"), rate_text);
        let word_text = match self.word_length_bits {
            Some(bits) => bits.to_string(),
            None => String::from("unknown"),
        };
        map.insert(String::from("word_length_bits"), word_text);
        map.insert(
            String::from("max_word_length_bits"),
            self.max_word_length_bits.to_string(),
        );
        map.insert(
            String::from("pull_down_scaling"),
            String::from(if self.pull_down_scaling {
                "true"
            } else {
                "false"
            }),
        );
        if let Some(code) = self.category_code {
            map.insert(String::from("category_code"), format!("0x{code:02X}"));
        }
        if let Some(ref origin) = self.origin_tag {
            map.insert(String::from("origin_tag"), origin.clone());
        }
        if let Some(ref dest) = self.destination_tag {
            map.insert(String::from("destination_tag"), dest.clone());
        }
        let crc_text = match self.crc_valid {
            Some(true) => "valid",
            Some(false) => "invalid",
            None => "not_applicable",
        };
        map.insert(String::from("crc_status"), String::from(crc_text));
        map
    }
}

pub fn compute_aes3_crc8(payload: &[u8; 23]) -> u8 {
    let mut crc = AES3_CRC8_INIT;
    for &byte in payload {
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

pub fn parse_channel_status_slice(
    bytes: &[u8],
    strict_crc: bool,
) -> Result<ChannelStatusBlock, ChannelStatusError> {
    if bytes.len() != CHANNEL_STATUS_BLOCK_LEN {
        return Err(ChannelStatusError::InvalidBlockLength {
            actual: bytes.len(),
        });
    }
    let mut block = [0u8; CHANNEL_STATUS_BLOCK_LEN];
    block.copy_from_slice(bytes);
    parse_channel_status_block(&block, strict_crc)
}

pub fn parse_channel_status_block(
    bytes: &[u8; CHANNEL_STATUS_BLOCK_LEN],
    strict_crc: bool,
) -> Result<ChannelStatusBlock, ChannelStatusError> {
    if (bytes[0] & 0x01) != 0 {
        parse_aes_ebu_professional(bytes, strict_crc)
    } else {
        parse_spdif_consumer(bytes)
    }
}

fn decode_word_length(code: u8, max_bits: u8) -> Option<u8> {
    match code & 0x07 {
        0 => None,
        1 => Some(max_bits.saturating_sub(4)),
        2 => Some(max_bits.saturating_sub(2)),
        4 => Some(max_bits.saturating_sub(1)),
        5 => Some(max_bits),
        6 => Some(max_bits.saturating_sub(3)),
        _ => None,
    }
}

fn encode_word_length(word_bits: Option<u8>, max_bits: u8) -> u8 {
    match word_bits {
        None => 0,
        Some(bits) => {
            let diff = max_bits.saturating_sub(bits);
            match diff {
                0 => 5,
                1 => 4,
                2 => 2,
                3 => 6,
                4 => 1,
                _ => 0,
            }
        }
    }
}

fn decode_ascii_tag(bytes: &[u8]) -> Option<String> {
    let mut out = String::with_capacity(bytes.len());
    let mut has_visible = false;
    for &b in bytes {
        if b == 0 {
            continue;
        }
        if (0x20..=0x7E).contains(&b) {
            out.push(b as char);
            if b != b' ' {
                has_visible = true;
            }
        } else {
            return None;
        }
    }
    if has_visible {
        Some(out.trim_end().to_string())
    } else {
        None
    }
}

fn encode_ascii_tag(tag: Option<&str>) -> [u8; 4] {
    let mut out = [0u8; 4];
    if let Some(text) = tag {
        for (idx, b) in text.bytes().take(4).enumerate() {
            out[idx] = b;
        }
    }
    out
}

fn parse_aes_ebu_professional(
    bytes: &[u8; CHANNEL_STATUS_BLOCK_LEN],
    strict_crc: bool,
) -> Result<ChannelStatusBlock, ChannelStatusError> {
    let mut crc_payload = [0u8; 23];
    crc_payload.copy_from_slice(&bytes[0..23]);
    let expected_crc = compute_aes3_crc8(&crc_payload);
    let actual_crc = bytes[23];
    let crc_valid = expected_crc == actual_crc;
    if strict_crc && !crc_valid {
        return Err(ChannelStatusError::InvalidCrc {
            expected: expected_crc,
            actual: actual_crc,
        });
    }

    let b0 = bytes[0];
    let payload_kind = if (b0 & 0x02) == 0 {
        AudioPayloadKind::LinearPcm
    } else {
        AudioPayloadKind::NonPcmData
    };
    let pre_emphasis = match (b0 >> 2) & 0x07 {
        0b000 => PreEmphasisKind::NotIndicated,
        0b100 => PreEmphasisKind::None,
        0b110 => PreEmphasisKind::Emphasis50Us15Us,
        0b111 => PreEmphasisKind::CcittJ17,
        other => PreEmphasisKind::Reserved(other),
    };
    let lock_indicated = (b0 & 0x20) == 0;
    let base_rate = match (b0 >> 6) & 0x03 {
        0b01 => Some(48_000),
        0b10 => Some(44_100),
        0b11 => Some(32_000),
        _ => None,
    };

    let b1 = bytes[1];
    let channel_mode = match b1 & 0x0F {
        0 => ChannelModeKind::NotIndicated,
        1 => ChannelModeKind::TwoChannel,
        2 => ChannelModeKind::SingleChannel,
        3 => ChannelModeKind::PrimarySecondary,
        4 => ChannelModeKind::Stereophonic,
        other => ChannelModeKind::Reserved(other),
    };

    let b2 = bytes[2];
    let max_word_length_bits = if (b2 & 0x07) == 0b001 { 24 } else { 20 };
    let word_length_bits = decode_word_length((b2 >> 3) & 0x07, max_word_length_bits);

    let b4 = bytes[4];
    let reference_grade = match b4 & 0x03 {
        0 => ReferenceSignalGrade::NotReference,
        1 => ReferenceSignalGrade::Grade1,
        2 => ReferenceSignalGrade::Grade2,
        _ => ReferenceSignalGrade::Reserved,
    };
    let pull_down_scaling = (b4 & 0x80) != 0;
    let sample_rate_hz = match base_rate {
        Some(rate) => Some(rate),
        None => match (b4 >> 3) & 0x0F {
            0b0001 => Some(24_000),
            0b0010 => Some(96_000),
            0b0011 => Some(192_000),
            0b1001 => Some(22_050),
            0b1010 => Some(88_200),
            0b1011 => Some(176_400),
            0b1000 => Some(16_000),
            _ => None,
        },
    };

    let origin_tag = decode_ascii_tag(&bytes[6..10]);
    let destination_tag = decode_ascii_tag(&bytes[10..14]);
    let local_sample_address = Some(u32::from_le_bytes([
        bytes[14], bytes[15], bytes[16], bytes[17],
    ]));
    let time_of_day_address = Some(u32::from_le_bytes([
        bytes[18], bytes[19], bytes[20], bytes[21],
    ]));

    Ok(ChannelStatusBlock {
        format: ChannelStatusFormat::AesEbuProfessional,
        payload_kind,
        pre_emphasis,
        copy_rights: CopyRightsStatus::NotApplicable,
        lock_indicated,
        sample_rate_hz,
        pull_down_scaling,
        word_length_bits,
        max_word_length_bits,
        channel_mode,
        clock_accuracy: ClockAccuracyLevel::Level1High50Ppm,
        category_code: None,
        source_number: None,
        channel_number: None,
        cgms_a_bits: None,
        reference_grade,
        origin_tag,
        destination_tag,
        local_sample_address,
        time_of_day_address,
        crc_valid: Some(crc_valid),
        raw_bytes: *bytes,
    })
}

fn parse_spdif_consumer(
    bytes: &[u8; CHANNEL_STATUS_BLOCK_LEN],
) -> Result<ChannelStatusBlock, ChannelStatusError> {
    let b0 = bytes[0];
    let mode = (b0 >> 6) & 0x03;
    if mode != 0 {
        return Err(ChannelStatusError::UnsupportedConsumerMode { mode });
    }
    let payload_kind = if (b0 & 0x02) == 0 {
        AudioPayloadKind::LinearPcm
    } else {
        AudioPayloadKind::NonPcmData
    };
    let copy_rights = if (b0 & 0x04) == 0 {
        CopyRightsStatus::CopyrightAsserted
    } else {
        CopyRightsStatus::CopyrightNotAsserted
    };
    let pre_emphasis = match (b0 >> 3) & 0x07 {
        0b000 => PreEmphasisKind::None,
        0b001 => PreEmphasisKind::Emphasis50Us15Us,
        other => PreEmphasisKind::Reserved(other),
    };

    let category_code = Some(bytes[1]);
    let source_number = Some(bytes[2] & 0x0F);
    let channel_number = Some((bytes[2] >> 4) & 0x0F);

    let b3 = bytes[3];
    let sample_rate_hz = match b3 & 0x0F {
        0b0000 => Some(44_100),
        0b0010 => Some(48_000),
        0b0011 => Some(32_000),
        0b0100 => Some(22_050),
        0b0110 => Some(24_000),
        0b1000 => Some(88_200),
        0b1010 => Some(96_000),
        0b1100 => Some(176_400),
        0b1110 => Some(192_000),
        0b1001 => Some(768_000),
        _ => None,
    };
    let clock_accuracy = match (b3 >> 4) & 0x03 {
        0b00 => ClockAccuracyLevel::Level2Standard1000Ppm,
        0b01 => ClockAccuracyLevel::Level1High50Ppm,
        0b10 => ClockAccuracyLevel::Level3VariablePitch,
        _ => ClockAccuracyLevel::Reserved,
    };

    let b4 = bytes[4];
    let max_word_length_bits = if (b4 & 0x01) != 0 { 24 } else { 20 };
    let word_length_bits = decode_word_length((b4 >> 1) & 0x07, max_word_length_bits);
    let cgms_a_bits = Some(bytes[5] & 0x03);

    Ok(ChannelStatusBlock {
        format: ChannelStatusFormat::SpdifConsumer,
        payload_kind,
        pre_emphasis,
        copy_rights,
        lock_indicated: true,
        sample_rate_hz,
        pull_down_scaling: false,
        word_length_bits,
        max_word_length_bits,
        channel_mode: ChannelModeKind::NotIndicated,
        clock_accuracy,
        category_code,
        source_number,
        channel_number,
        cgms_a_bits,
        reference_grade: ReferenceSignalGrade::NotReference,
        origin_tag: None,
        destination_tag: None,
        local_sample_address: None,
        time_of_day_address: None,
        crc_valid: None,
        raw_bytes: *bytes,
    })
}

pub fn encode_aes_ebu_professional(
    payload_kind: AudioPayloadKind,
    pre_emphasis: PreEmphasisKind,
    lock_indicated: bool,
    sample_rate_hz: Option<u32>,
    pull_down_scaling: bool,
    max_word_length_bits: u8,
    word_length_bits: Option<u8>,
    channel_mode: ChannelModeKind,
    reference_grade: ReferenceSignalGrade,
    origin_tag: Option<&str>,
    destination_tag: Option<&str>,
    local_sample_address: u32,
    time_of_day_address: u32,
) -> [u8; CHANNEL_STATUS_BLOCK_LEN] {
    let mut bytes = [0u8; CHANNEL_STATUS_BLOCK_LEN];
    let mut b0 = 0x01u8;
    if payload_kind == AudioPayloadKind::NonPcmData {
        b0 |= 0x02;
    }
    let emph_bits = match pre_emphasis {
        PreEmphasisKind::NotIndicated => 0b000,
        PreEmphasisKind::None => 0b100,
        PreEmphasisKind::Emphasis50Us15Us => 0b110,
        PreEmphasisKind::CcittJ17 => 0b111,
        PreEmphasisKind::Reserved(val) => val & 0x07,
    };
    b0 |= emph_bits << 2;
    if !lock_indicated {
        b0 |= 0x20;
    }
    let (base_rate_bits, ext_rate_bits) = match sample_rate_hz {
        Some(48_000) => (0b01, 0b0000),
        Some(44_100) => (0b10, 0b0000),
        Some(32_000) => (0b11, 0b0000),
        Some(24_000) => (0b00, 0b0001),
        Some(96_000) => (0b00, 0b0010),
        Some(192_000) => (0b00, 0b0011),
        Some(16_000) => (0b00, 0b1000),
        Some(22_050) => (0b00, 0b1001),
        Some(88_200) => (0b00, 0b1010),
        Some(176_400) => (0b00, 0b1011),
        _ => (0b00, 0b0000),
    };
    b0 |= base_rate_bits << 6;
    bytes[0] = b0;

    bytes[1] = match channel_mode {
        ChannelModeKind::NotIndicated => 0,
        ChannelModeKind::TwoChannel => 1,
        ChannelModeKind::SingleChannel => 2,
        ChannelModeKind::PrimarySecondary => 3,
        ChannelModeKind::Stereophonic => 4,
        ChannelModeKind::Reserved(val) => val & 0x0F,
    };

    let aux_code = if max_word_length_bits >= 24 {
        0b001
    } else {
        0b000
    };
    let effective_max = if max_word_length_bits >= 24 { 24 } else { 20 };
    let wl_code = encode_word_length(word_length_bits, effective_max);
    bytes[2] = aux_code | (wl_code << 3);

    let ref_bits = match reference_grade {
        ReferenceSignalGrade::NotReference => 0,
        ReferenceSignalGrade::Grade1 => 1,
        ReferenceSignalGrade::Grade2 => 2,
        ReferenceSignalGrade::Reserved => 3,
    };
    let mut b4 = ref_bits | (ext_rate_bits << 3);
    if pull_down_scaling {
        b4 |= 0x80;
    }
    bytes[4] = b4;

    let origin = encode_ascii_tag(origin_tag);
    bytes[6..10].copy_from_slice(&origin);
    let dest = encode_ascii_tag(destination_tag);
    bytes[10..14].copy_from_slice(&dest);
    bytes[14..18].copy_from_slice(&local_sample_address.to_le_bytes());
    bytes[18..22].copy_from_slice(&time_of_day_address.to_le_bytes());

    let mut crc_payload = [0u8; 23];
    crc_payload.copy_from_slice(&bytes[0..23]);
    bytes[23] = compute_aes3_crc8(&crc_payload);
    bytes
}

pub fn encode_spdif_consumer(
    payload_kind: AudioPayloadKind,
    copy_rights: CopyRightsStatus,
    pre_emphasis: PreEmphasisKind,
    category_code: u8,
    source_number: u8,
    channel_number: u8,
    sample_rate_hz: Option<u32>,
    clock_accuracy: ClockAccuracyLevel,
    max_word_length_bits: u8,
    word_length_bits: Option<u8>,
    cgms_a_bits: u8,
) -> [u8; CHANNEL_STATUS_BLOCK_LEN] {
    let mut bytes = [0u8; CHANNEL_STATUS_BLOCK_LEN];
    let mut b0 = 0x00u8;
    if payload_kind == AudioPayloadKind::NonPcmData {
        b0 |= 0x02;
    }
    if copy_rights == CopyRightsStatus::CopyrightNotAsserted {
        b0 |= 0x04;
    }
    let emph_bits = match pre_emphasis {
        PreEmphasisKind::Emphasis50Us15Us => 0b001,
        PreEmphasisKind::Reserved(val) => val & 0x07,
        _ => 0b000,
    };
    b0 |= emph_bits << 3;
    bytes[0] = b0;
    bytes[1] = category_code;
    bytes[2] = (source_number & 0x0F) | ((channel_number & 0x0F) << 4);

    let fs_bits = match sample_rate_hz {
        Some(44_100) => 0b0000,
        Some(48_000) => 0b0010,
        Some(32_000) => 0b0011,
        Some(22_050) => 0b0100,
        Some(24_000) => 0b0110,
        Some(88_200) => 0b1000,
        Some(96_000) => 0b1010,
        Some(176_400) => 0b1100,
        Some(192_000) => 0b1110,
        Some(768_000) => 0b1001,
        _ => 0b0001,
    };
    let acc_bits = match clock_accuracy {
        ClockAccuracyLevel::Level2Standard1000Ppm => 0b00,
        ClockAccuracyLevel::Level1High50Ppm => 0b01,
        ClockAccuracyLevel::Level3VariablePitch => 0b10,
        ClockAccuracyLevel::Reserved => 0b11,
    };
    bytes[3] = fs_bits | (acc_bits << 4);

    let effective_max = if max_word_length_bits >= 24 { 24 } else { 20 };
    let max_flag = if max_word_length_bits >= 24 {
        0x01
    } else {
        0x00
    };
    let wl_code = encode_word_length(word_length_bits, effective_max);
    bytes[4] = max_flag | (wl_code << 1);
    bytes[5] = cgms_a_bits & 0x03;
    bytes
}

pub fn diff_channel_status_blocks(
    prev: &ChannelStatusBlock,
    next: &ChannelStatusBlock,
) -> BTreeSet<String> {
    let mut changed = BTreeSet::new();
    if prev.format != next.format {
        changed.insert(String::from("format"));
    }
    if prev.payload_kind != next.payload_kind {
        changed.insert(String::from("payload_kind"));
    }
    if prev.pre_emphasis != next.pre_emphasis {
        changed.insert(String::from("pre_emphasis"));
    }
    if prev.copy_rights != next.copy_rights {
        changed.insert(String::from("copy_rights"));
    }
    if prev.lock_indicated != next.lock_indicated {
        changed.insert(String::from("lock_indicated"));
    }
    if prev.sample_rate_hz != next.sample_rate_hz {
        changed.insert(String::from("sample_rate_hz"));
    }
    if prev.pull_down_scaling != next.pull_down_scaling {
        changed.insert(String::from("pull_down_scaling"));
    }
    if prev.word_length_bits != next.word_length_bits {
        changed.insert(String::from("word_length_bits"));
    }
    if prev.max_word_length_bits != next.max_word_length_bits {
        changed.insert(String::from("max_word_length_bits"));
    }
    if prev.channel_mode != next.channel_mode {
        changed.insert(String::from("channel_mode"));
    }
    if prev.clock_accuracy != next.clock_accuracy {
        changed.insert(String::from("clock_accuracy"));
    }
    if prev.reference_grade != next.reference_grade {
        changed.insert(String::from("reference_grade"));
    }
    if prev.origin_tag != next.origin_tag {
        changed.insert(String::from("origin_tag"));
    }
    if prev.destination_tag != next.destination_tag {
        changed.insert(String::from("destination_tag"));
    }
    changed
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockLockState {
    Unlocked,
    Acquiring,
    Locked,
    Holdover,
    Fault,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockLockConfig {
    pub nominal_sample_rate_hz: f64,
    pub lock_tolerance_ppm: f64,
    pub max_drift_ppm: f64,
    pub slip_threshold_samples: u64,
    pub stable_frames_to_lock: u32,
    pub holdover_grace_frames: u32,
}

impl ClockLockConfig {
    pub fn validate(&self) -> Result<(), ChannelStatusError> {
        if !self.nominal_sample_rate_hz.is_finite() || self.nominal_sample_rate_hz <= 0.0 {
            return Err(ChannelStatusError::InvalidNominalSampleRate {
                rate_hz: format!("{}", self.nominal_sample_rate_hz),
            });
        }
        if !self.lock_tolerance_ppm.is_finite() || self.lock_tolerance_ppm <= 0.0 {
            return Err(ChannelStatusError::InvalidLockTolerance {
                ppm: format!("{}", self.lock_tolerance_ppm),
            });
        }
        if !self.max_drift_ppm.is_finite() || self.max_drift_ppm < self.lock_tolerance_ppm {
            return Err(ChannelStatusError::InvalidConfig {
                reason: String::from("最大允许频偏必须不小于锁定容差"),
            });
        }
        if self.stable_frames_to_lock == 0 {
            return Err(ChannelStatusError::InvalidConfig {
                reason: String::from("稳定锁定所需帧数必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockLockSnapshot {
    pub state: ClockLockState,
    pub drift_ppm: f64,
    pub consecutive_stable_frames: u32,
    pub holdover_frames_used: u32,
    pub total_slip_events: u64,
    pub last_slip_samples: i64,
}

#[derive(Debug, Clone)]
pub struct ClockLockTracker {
    config: ClockLockConfig,
    state: ClockLockState,
    consecutive_stable_frames: u32,
    holdover_frames_used: u32,
    total_slip_events: u64,
    last_drift_ppm: f64,
    last_slip_samples: i64,
}

impl ClockLockTracker {
    pub fn new(config: ClockLockConfig) -> Result<Self, ChannelStatusError> {
        config.validate()?;
        Ok(Self {
            config,
            state: ClockLockState::Unlocked,
            consecutive_stable_frames: 0,
            holdover_frames_used: 0,
            total_slip_events: 0,
            last_drift_ppm: 0.0,
            last_slip_samples: 0,
        })
    }

    pub fn state(&self) -> ClockLockState {
        self.state
    }

    pub fn reset(&mut self) {
        self.state = ClockLockState::Unlocked;
        self.consecutive_stable_frames = 0;
        self.holdover_frames_used = 0;
        self.total_slip_events = 0;
        self.last_drift_ppm = 0.0;
        self.last_slip_samples = 0;
    }

    pub fn observe_frame(
        &mut self,
        measured_rate_hz: f64,
        source_locked_bit: bool,
        crc_valid: bool,
        slip_samples: i64,
    ) -> Result<ClockLockSnapshot, ChannelStatusError> {
        if !measured_rate_hz.is_finite() || measured_rate_hz <= 0.0 {
            return Err(ChannelStatusError::InvalidMeasuredSampleRate {
                rate_hz: format!("{measured_rate_hz}"),
            });
        }
        let drift_ppm = (measured_rate_hz - self.config.nominal_sample_rate_hz)
            / self.config.nominal_sample_rate_hz
            * 1_000_000.0;
        self.last_drift_ppm = drift_ppm;
        self.last_slip_samples = slip_samples;

        let abs_slip = slip_samples.unsigned_abs();
        let has_slip = abs_slip > self.config.slip_threshold_samples;
        if has_slip {
            self.total_slip_events = self.total_slip_events.saturating_add(1);
        }

        let abs_drift = drift_ppm.abs();
        if abs_drift > self.config.max_drift_ppm {
            self.state = ClockLockState::Fault;
            self.consecutive_stable_frames = 0;
            self.holdover_frames_used = 0;
            return Ok(self.snapshot());
        }

        let frame_healthy = crc_valid
            && source_locked_bit
            && !has_slip
            && abs_drift <= self.config.lock_tolerance_ppm;

        if frame_healthy {
            self.holdover_frames_used = 0;
            self.consecutive_stable_frames = self.consecutive_stable_frames.saturating_add(1);
            match self.state {
                ClockLockState::Unlocked | ClockLockState::Fault => {
                    if self.consecutive_stable_frames >= self.config.stable_frames_to_lock {
                        self.state = ClockLockState::Locked;
                    } else {
                        self.state = ClockLockState::Acquiring;
                    }
                }
                ClockLockState::Acquiring => {
                    if self.consecutive_stable_frames >= self.config.stable_frames_to_lock {
                        self.state = ClockLockState::Locked;
                    }
                }
                ClockLockState::Locked | ClockLockState::Holdover => {
                    self.state = ClockLockState::Locked;
                }
            }
        } else {
            self.consecutive_stable_frames = 0;
            match self.state {
                ClockLockState::Locked => {
                    if self.config.holdover_grace_frames > 0 {
                        self.state = ClockLockState::Holdover;
                        self.holdover_frames_used = 1;
                    } else {
                        self.state = ClockLockState::Fault;
                    }
                }
                ClockLockState::Holdover => {
                    self.holdover_frames_used = self.holdover_frames_used.saturating_add(1);
                    if self.holdover_frames_used > self.config.holdover_grace_frames {
                        self.state = ClockLockState::Fault;
                    }
                }
                ClockLockState::Acquiring => {
                    self.state = ClockLockState::Unlocked;
                }
                ClockLockState::Unlocked | ClockLockState::Fault => {
                    self.state = if !crc_valid {
                        ClockLockState::Fault
                    } else {
                        ClockLockState::Unlocked
                    };
                }
            }
        }

        Ok(self.snapshot())
    }

    fn snapshot(&self) -> ClockLockSnapshot {
        ClockLockSnapshot {
            state: self.state,
            drift_ppm: self.last_drift_ppm,
            consecutive_stable_frames: self.consecutive_stable_frames,
            holdover_frames_used: self.holdover_frames_used,
            total_slip_events: self.total_slip_events,
            last_slip_samples: self.last_slip_samples,
        }
    }
}

#[cfg(test)]
mod tests;
