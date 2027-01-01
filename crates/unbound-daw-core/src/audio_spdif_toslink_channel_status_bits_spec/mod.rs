use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const CHANNEL_STATUS_BYTES: usize = 24;
const AES3_CRC8_INIT: u8 = 0xFF;
const AES3_CRC8_POLY_REFLECTED: u8 = 0xB8;
const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelStatusMode {
    Consumer,
    Professional,
}

impl ChannelStatusMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Consumer => "消费级 S/PDIF (IEC 60958-3)",
            Self::Professional => "专业级 AES3 (IEC 60958-4)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioDataFormat {
    LinearPcm,
    NonPcmCompressed,
}

impl AudioDataFormat {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LinearPcm => "线性 PCM 音频",
            Self::NonPcmCompressed => "非 PCM 压缩流",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreEmphasisMode {
    NotIndicated,
    None,
    Emphasis50Us15Us,
    CcittJ17,
    Reserved(u8),
}

impl PreEmphasisMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NotIndicated => "未指示",
            Self::None => "无预加重",
            Self::Emphasis50Us15Us => "50/15 微秒预加重",
            Self::CcittJ17 => "CCITT J.17 预加重",
            Self::Reserved(_) => "保留预加重编码",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SamplingFrequency {
    NotIndicated,
    Rate22050,
    Rate24000,
    Rate32000,
    Rate44100,
    Rate48000,
    Rate88200,
    Rate96000,
    Rate176400,
    Rate192000,
    Reserved(u8),
}

impl SamplingFrequency {
    pub fn frequency_hz(self) -> Option<u32> {
        match self {
            Self::NotIndicated | Self::Reserved(_) => None,
            Self::Rate22050 => Some(22_050),
            Self::Rate24000 => Some(24_000),
            Self::Rate32000 => Some(32_000),
            Self::Rate44100 => Some(44_100),
            Self::Rate48000 => Some(48_000),
            Self::Rate88200 => Some(88_200),
            Self::Rate96000 => Some(96_000),
            Self::Rate176400 => Some(176_400),
            Self::Rate192000 => Some(192_000),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NotIndicated => "未指示采样率",
            Self::Rate22050 => "22.05 kHz",
            Self::Rate24000 => "24 kHz",
            Self::Rate32000 => "32 kHz",
            Self::Rate44100 => "44.1 kHz",
            Self::Rate48000 => "48 kHz",
            Self::Rate88200 => "88.2 kHz",
            Self::Rate96000 => "96 kHz",
            Self::Rate176400 => "176.4 kHz",
            Self::Rate192000 => "192 kHz",
            Self::Reserved(_) => "保留采样率编码",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    Reserved(u8),
}

impl SampleWordLength {
    pub fn bit_depth(self) -> Option<u8> {
        match self {
            Self::NotIndicated | Self::Reserved(_) => None,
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuxBitsUsage {
    Maximum20BitUndefined,
    Maximum24BitMainAudio,
    Maximum20BitCoordination,
    Reserved(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockAccuracy {
    Level2Normal,
    Level1High,
    Level3VariablePitch,
    InterfaceNotMatched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProfessionalChannelMode {
    NotIndicated,
    TwoChannel,
    SingleChannel,
    PrimarySecondary,
    Stereophonic,
    SingleChannelDoubleFrequency,
    StereophonicDoubleFrequency,
    Reserved(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScmsState {
    CopyFree,
    CopyOnceOriginal,
    CopyNoMore,
}

impl ScmsState {
    pub fn from_flags(copyright_not_asserted: bool, original_generation_bit: bool) -> Self {
        if copyright_not_asserted {
            Self::CopyFree
        } else if original_generation_bit {
            Self::CopyOnceOriginal
        } else {
            Self::CopyNoMore
        }
    }

    pub fn to_flags(self) -> (bool, bool) {
        match self {
            Self::CopyFree => (true, false),
            Self::CopyOnceOriginal => (false, true),
            Self::CopyNoMore => (false, false),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CopyFree => "自由拷贝（无版权限制）",
            Self::CopyOnceOriginal => "受保护原创（允许一代拷贝）",
            Self::CopyNoMore => "受保护拷贝（禁止再次拷贝）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScmsTransitionAction {
    PassThrough,
    RecordDigitalCopy,
    ResetToOriginal,
    StripCopyright,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScmsTransitionEvent {
    pub from: ScmsState,
    pub to: ScmsState,
    pub action: ScmsTransitionAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScmsTransitionOutcome {
    pub allowed: bool,
    pub resulting_state: ScmsState,
    pub description_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ParityMode {
    Even,
    Odd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubframePreamble {
    BlockStartZ,
    ChannelAX,
    ChannelBY,
}

impl SubframePreamble {
    pub fn bmc_pattern(self, previous_level: bool) -> [bool; 8] {
        let base = match self {
            Self::BlockStartZ => [true, true, true, false, true, false, false, false],
            Self::ChannelAX => [true, true, true, false, false, false, true, false],
            Self::ChannelBY => [true, true, true, false, false, true, true, false],
        };
        if previous_level {
            [
                !base[0], !base[1], !base[2], !base[3], !base[4], !base[5], !base[6], !base[7],
            ]
        } else {
            base
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BmcValidationReport {
    pub decoded_bits: Vec<bool>,
    pub boundary_violation_indices: Vec<usize>,
    pub run_length_violation_indices: Vec<usize>,
    pub is_valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsumerChannelStatus {
    pub audio_format: AudioDataFormat,
    pub copyright_not_asserted: bool,
    pub pre_emphasis: PreEmphasisMode,
    pub mode_bits: u8,
    pub category_code: u8,
    pub original_generation_bit: bool,
    pub source_number: u8,
    pub channel_number: u8,
    pub sampling_frequency: SamplingFrequency,
    pub clock_accuracy: ClockAccuracy,
    pub max_word_length_24bit: bool,
    pub word_length: SampleWordLength,
    pub original_sampling_frequency_code: u8,
    pub cgms_a_bits: u8,
}

impl ConsumerChannelStatus {
    pub fn scms_state(&self) -> ScmsState {
        ScmsState::from_flags(self.copyright_not_asserted, self.original_generation_bit)
    }

    pub fn set_scms_state(&mut self, state: ScmsState) {
        let (cp_not_asserted, l_bit) = state.to_flags();
        self.copyright_not_asserted = cp_not_asserted;
        self.original_generation_bit = l_bit;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfessionalChannelStatus {
    pub audio_format: AudioDataFormat,
    pub pre_emphasis: PreEmphasisMode,
    pub source_sampling_unlocked: bool,
    pub sampling_frequency: SamplingFrequency,
    pub channel_mode: ProfessionalChannelMode,
    pub user_bits_management: u8,
    pub aux_bits_usage: AuxBitsUsage,
    pub word_length: SampleWordLength,
    pub alignment_level_bits: u8,
    pub reference_signal_bits: u8,
    pub multichannel_mode_byte: u8,
    pub origin_ascii: [u8; 4],
    pub destination_ascii: [u8; 4],
    pub local_sample_address: u32,
    pub time_of_day_sample_address: u32,
    pub reliability_flags: u8,
    pub crc8: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelStatusBlock {
    Consumer(ConsumerChannelStatus),
    Professional(ProfessionalChannelStatus),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelStatusError {
    InvalidBlockLength {
        actual: usize,
    },
    InvalidFieldRange {
        field_zh: &'static str,
        value: u8,
        max_value: u8,
    },
    UnsupportedPreEmphasisForMode {
        mode: ChannelStatusMode,
        pre_emphasis: PreEmphasisMode,
    },
    UnsupportedSamplingRateForMode {
        mode: ChannelStatusMode,
        rate: SamplingFrequency,
    },
    UnsupportedWordLengthForCapacity {
        max_24bit: bool,
        length: SampleWordLength,
    },
    Aes3CrcMismatch {
        computed: u8,
        stored: u8,
    },
    InvalidBmcHalfCellLength {
        length: usize,
    },
    IllegalScmsTransition {
        from: ScmsState,
        to: ScmsState,
        action: ScmsTransitionAction,
    },
}

impl fmt::Display for ChannelStatusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBlockLength { actual } => {
                write!(
                    f,
                    "通道状态块字节长度无效：要求 24 字节，实际为 {} 字节",
                    actual
                )
            }
            Self::InvalidFieldRange {
                field_zh,
                value,
                max_value,
            } => {
                write!(
                    f,
                    "字段“{}”数值 {} 超出允许范围 0..={}",
                    field_zh, value, max_value
                )
            }
            Self::UnsupportedPreEmphasisForMode { mode, pre_emphasis } => {
                write!(
                    f,
                    "{} 不支持预加重模式“{}”",
                    mode.label_zh(),
                    pre_emphasis.label_zh()
                )
            }
            Self::UnsupportedSamplingRateForMode { mode, rate } => {
                write!(
                    f,
                    "{} 不支持采样率编码“{}”",
                    mode.label_zh(),
                    rate.label_zh()
                )
            }
            Self::UnsupportedWordLengthForCapacity { max_24bit, length } => {
                let cap = if *max_24bit { "24 位" } else { "20 位" };
                write!(f, "最大字长 {} 配置下不支持采样字长 {:?}", cap, length)
            }
            Self::Aes3CrcMismatch { computed, stored } => {
                write!(
                    f,
                    "AES3 通道状态块第 23 字节 CRC-8 校验失败：计算值为 0x{:02X}，报文存储值为 0x{:02X}",
                    computed, stored
                )
            }
            Self::InvalidBmcHalfCellLength { length } => {
                write!(f, "双相标记编码半单元流长度 {} 无效：必须为偶数", length)
            }
            Self::IllegalScmsTransition { from, to, action } => {
                write!(
                    f,
                    "非法 SCMS 拷贝状态迁移：执行动作 {:?} 时禁止从“{}”迁移到“{}”",
                    action,
                    from.label_zh(),
                    to.label_zh()
                )
            }
        }
    }
}

impl std::error::Error for ChannelStatusError {}

pub fn compute_aes3_crc8(payload_23_bytes: &[u8]) -> Result<u8, ChannelStatusError> {
    if payload_23_bytes.len() != CHANNEL_STATUS_BYTES - 1 {
        return Err(ChannelStatusError::InvalidBlockLength {
            actual: payload_23_bytes.len(),
        });
    }
    let mut crc = AES3_CRC8_INIT;
    for &byte in payload_23_bytes {
        crc ^= byte;
        for _ in 0..8 {
            if (crc & 0x01) != 0 {
                crc = (crc >> 1) ^ AES3_CRC8_POLY_REFLECTED;
            } else {
                crc >>= 1;
            }
        }
    }
    Ok(crc)
}

pub fn verify_aes3_crc8(block_24_bytes: &[u8]) -> Result<bool, ChannelStatusError> {
    if block_24_bytes.len() != CHANNEL_STATUS_BYTES {
        return Err(ChannelStatusError::InvalidBlockLength {
            actual: block_24_bytes.len(),
        });
    }
    let computed = compute_aes3_crc8(&block_24_bytes[..CHANNEL_STATUS_BYTES - 1])?;
    Ok(computed == block_24_bytes[CHANNEL_STATUS_BYTES - 1])
}

pub fn compute_subframe_parity_bit(subframe_word: u32, mode: ParityMode) -> bool {
    let payload_bits = (subframe_word >> 4) & 0x07FF_FFFF;
    let ones = payload_bits.count_ones();
    match mode {
        ParityMode::Even => (ones % 2) != 0,
        ParityMode::Odd => (ones % 2) == 0,
    }
}

pub fn apply_subframe_parity(subframe_word: u32, mode: ParityMode) -> u32 {
    let parity_bit = compute_subframe_parity_bit(subframe_word, mode);
    if parity_bit {
        subframe_word | (1_u32 << 31)
    } else {
        subframe_word & !(1_u32 << 31)
    }
}

pub fn verify_subframe_parity(subframe_word: u32, mode: ParityMode) -> bool {
    let checked_bits = (subframe_word >> 4) & 0x0FFF_FFFF;
    let ones = checked_bits.count_ones();
    match mode {
        ParityMode::Even => (ones % 2) == 0,
        ParityMode::Odd => (ones % 2) != 0,
    }
}

pub fn encode_bmc_bits(bits: &[bool], initial_level: bool) -> Vec<bool> {
    let mut half_cells = Vec::with_capacity(bits.len() * 2);
    let mut current_level = initial_level;
    for &bit in bits {
        current_level = !current_level;
        half_cells.push(current_level);
        if bit {
            current_level = !current_level;
        }
        half_cells.push(current_level);
    }
    half_cells
}

pub fn validate_bmc_stream(
    half_cells: &[bool],
    previous_level: Option<bool>,
) -> Result<BmcValidationReport, ChannelStatusError> {
    if !half_cells.len().is_multiple_of(2) {
        return Err(ChannelStatusError::InvalidBmcHalfCellLength {
            length: half_cells.len(),
        });
    }
    let mut decoded_bits = Vec::with_capacity(half_cells.len() / 2);
    let mut boundary_violation_indices = Vec::new();
    let mut run_length_violation_indices = Vec::new();

    let mut prev_tail = previous_level;
    let mut current_run_level: Option<bool> = previous_level;
    let mut current_run_len: usize = usize::from(previous_level.is_some());

    for (cell_idx, &cell) in half_cells.iter().enumerate() {
        if current_run_level == Some(cell) {
            current_run_len += 1;
            if current_run_len > 2 {
                run_length_violation_indices.push(cell_idx);
            }
        } else {
            current_run_level = Some(cell);
            current_run_len = 1;
        }
    }

    for bit_idx in 0..(half_cells.len() / 2) {
        let first = half_cells[bit_idx * 2];
        let second = half_cells[bit_idx * 2 + 1];
        if let Some(prev) = prev_tail
            && first == prev
        {
            boundary_violation_indices.push(bit_idx);
        }
        decoded_bits.push(first != second);
        prev_tail = Some(second);
    }

    let is_valid = boundary_violation_indices.is_empty() && run_length_violation_indices.is_empty();
    Ok(BmcValidationReport {
        decoded_bits,
        boundary_violation_indices,
        run_length_violation_indices,
        is_valid,
    })
}

pub fn detect_subframe_preamble(
    eight_half_cells: &[bool; 8],
    previous_level: bool,
) -> Option<SubframePreamble> {
    for candidate in [
        SubframePreamble::BlockStartZ,
        SubframePreamble::ChannelAX,
        SubframePreamble::ChannelBY,
    ] {
        if candidate.bmc_pattern(previous_level) == *eight_half_cells {
            return Some(candidate);
        }
    }
    None
}

pub fn validate_scms_transition(
    from: ScmsState,
    to: ScmsState,
    action: ScmsTransitionAction,
) -> Result<ScmsTransitionOutcome, ChannelStatusError> {
    let allowed = match action {
        ScmsTransitionAction::PassThrough => from == to,
        ScmsTransitionAction::RecordDigitalCopy => match from {
            ScmsState::CopyFree => to == ScmsState::CopyFree,
            ScmsState::CopyOnceOriginal => to == ScmsState::CopyNoMore,
            ScmsState::CopyNoMore => false,
        },
        ScmsTransitionAction::ResetToOriginal | ScmsTransitionAction::StripCopyright => false,
    };

    if allowed {
        let description_zh = match action {
            ScmsTransitionAction::PassThrough => {
                format!("透传保持 SCMS 状态“{}”合法", to.label_zh())
            }
            ScmsTransitionAction::RecordDigitalCopy => {
                format!(
                    "数字拷贝合法：SCMS 状态由“{}”转换为“{}”",
                    from.label_zh(),
                    to.label_zh()
                )
            }
            ScmsTransitionAction::ResetToOriginal | ScmsTransitionAction::StripCopyright => {
                String::new()
            }
        };
        Ok(ScmsTransitionOutcome {
            allowed: true,
            resulting_state: to,
            description_zh,
        })
    } else {
        Err(ChannelStatusError::IllegalScmsTransition { from, to, action })
    }
}

pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn encode_consumer_pre_emphasis(mode: PreEmphasisMode) -> Result<u8, ChannelStatusError> {
    match mode {
        PreEmphasisMode::None => Ok(0b000),
        PreEmphasisMode::Emphasis50Us15Us => Ok(0b001),
        PreEmphasisMode::Reserved(code) if code <= 0b111 && code != 0b000 && code != 0b001 => {
            Ok(code)
        }
        other => Err(ChannelStatusError::UnsupportedPreEmphasisForMode {
            mode: ChannelStatusMode::Consumer,
            pre_emphasis: other,
        }),
    }
}

fn decode_consumer_pre_emphasis(bits: u8) -> PreEmphasisMode {
    match bits & 0b111 {
        0b000 => PreEmphasisMode::None,
        0b001 => PreEmphasisMode::Emphasis50Us15Us,
        other => PreEmphasisMode::Reserved(other),
    }
}

fn encode_professional_pre_emphasis(mode: PreEmphasisMode) -> Result<u8, ChannelStatusError> {
    match mode {
        PreEmphasisMode::NotIndicated => Ok(0b000),
        PreEmphasisMode::None => Ok(0b100),
        PreEmphasisMode::Emphasis50Us15Us => Ok(0b110),
        PreEmphasisMode::CcittJ17 => Ok(0b111),
        PreEmphasisMode::Reserved(code)
            if code <= 0b111
                && code != 0b000
                && code != 0b100
                && code != 0b110
                && code != 0b111 =>
        {
            Ok(code)
        }
        other => Err(ChannelStatusError::UnsupportedPreEmphasisForMode {
            mode: ChannelStatusMode::Professional,
            pre_emphasis: other,
        }),
    }
}

fn decode_professional_pre_emphasis(bits: u8) -> PreEmphasisMode {
    match bits & 0b111 {
        0b000 => PreEmphasisMode::NotIndicated,
        0b100 => PreEmphasisMode::None,
        0b110 => PreEmphasisMode::Emphasis50Us15Us,
        0b111 => PreEmphasisMode::CcittJ17,
        other => PreEmphasisMode::Reserved(other),
    }
}

fn encode_consumer_sampling_frequency(rate: SamplingFrequency) -> Result<u8, ChannelStatusError> {
    match rate {
        SamplingFrequency::Rate44100 => Ok(0x0),
        SamplingFrequency::NotIndicated => Ok(0x1),
        SamplingFrequency::Rate48000 => Ok(0x2),
        SamplingFrequency::Rate32000 => Ok(0x3),
        SamplingFrequency::Rate22050 => Ok(0x4),
        SamplingFrequency::Rate24000 => Ok(0x6),
        SamplingFrequency::Rate88200 => Ok(0x8),
        SamplingFrequency::Rate96000 => Ok(0xA),
        SamplingFrequency::Rate176400 => Ok(0xC),
        SamplingFrequency::Rate192000 => Ok(0xE),
        SamplingFrequency::Reserved(code) if code <= 0xF => Ok(code),
        other => Err(ChannelStatusError::UnsupportedSamplingRateForMode {
            mode: ChannelStatusMode::Consumer,
            rate: other,
        }),
    }
}

fn decode_consumer_sampling_frequency(nibble: u8) -> SamplingFrequency {
    match nibble & 0x0F {
        0x0 => SamplingFrequency::Rate44100,
        0x1 => SamplingFrequency::NotIndicated,
        0x2 => SamplingFrequency::Rate48000,
        0x3 => SamplingFrequency::Rate32000,
        0x4 => SamplingFrequency::Rate22050,
        0x6 => SamplingFrequency::Rate24000,
        0x8 => SamplingFrequency::Rate88200,
        0xA => SamplingFrequency::Rate96000,
        0xC => SamplingFrequency::Rate176400,
        0xE => SamplingFrequency::Rate192000,
        other => SamplingFrequency::Reserved(other),
    }
}

fn encode_professional_sampling_frequency(
    rate: SamplingFrequency,
) -> Result<(u8, u8), ChannelStatusError> {
    match rate {
        SamplingFrequency::NotIndicated => Ok((0b00, 0x0)),
        SamplingFrequency::Rate48000 => Ok((0b01, 0x0)),
        SamplingFrequency::Rate44100 => Ok((0b10, 0x0)),
        SamplingFrequency::Rate32000 => Ok((0b11, 0x0)),
        SamplingFrequency::Rate24000 => Ok((0b00, 0x1)),
        SamplingFrequency::Rate96000 => Ok((0b00, 0x2)),
        SamplingFrequency::Rate192000 => Ok((0b00, 0x3)),
        SamplingFrequency::Rate22050 => Ok((0b00, 0x9)),
        SamplingFrequency::Rate88200 => Ok((0b00, 0xA)),
        SamplingFrequency::Rate176400 => Ok((0b00, 0xB)),
        SamplingFrequency::Reserved(code) if code <= 0x0F => Ok((0b00, code)),
        other => Err(ChannelStatusError::UnsupportedSamplingRateForMode {
            mode: ChannelStatusMode::Professional,
            rate: other,
        }),
    }
}

fn decode_professional_sampling_frequency(base_bits: u8, ext_bits: u8) -> SamplingFrequency {
    match base_bits & 0b11 {
        0b01 => SamplingFrequency::Rate48000,
        0b10 => SamplingFrequency::Rate44100,
        0b11 => SamplingFrequency::Rate32000,
        _ => match ext_bits & 0x0F {
            0x0 => SamplingFrequency::NotIndicated,
            0x1 => SamplingFrequency::Rate24000,
            0x2 => SamplingFrequency::Rate96000,
            0x3 => SamplingFrequency::Rate192000,
            0x9 => SamplingFrequency::Rate22050,
            0xA => SamplingFrequency::Rate88200,
            0xB => SamplingFrequency::Rate176400,
            other => SamplingFrequency::Reserved(other),
        },
    }
}

fn encode_word_length(max_24bit: bool, length: SampleWordLength) -> Result<u8, ChannelStatusError> {
    if max_24bit {
        match length {
            SampleWordLength::NotIndicated => Ok(0b000),
            SampleWordLength::Bits20 => Ok(0b001),
            SampleWordLength::Bits22 => Ok(0b010),
            SampleWordLength::Bits23 => Ok(0b100),
            SampleWordLength::Bits24 => Ok(0b101),
            SampleWordLength::Bits21 => Ok(0b110),
            SampleWordLength::Reserved(code) if code <= 0b111 => Ok(code),
            other => Err(ChannelStatusError::UnsupportedWordLengthForCapacity {
                max_24bit: true,
                length: other,
            }),
        }
    } else {
        match length {
            SampleWordLength::NotIndicated => Ok(0b000),
            SampleWordLength::Bits16 => Ok(0b001),
            SampleWordLength::Bits18 => Ok(0b010),
            SampleWordLength::Bits19 => Ok(0b100),
            SampleWordLength::Bits20 => Ok(0b101),
            SampleWordLength::Bits17 => Ok(0b110),
            SampleWordLength::Reserved(code) if code <= 0b111 => Ok(code),
            other => Err(ChannelStatusError::UnsupportedWordLengthForCapacity {
                max_24bit: false,
                length: other,
            }),
        }
    }
}

fn decode_word_length(max_24bit: bool, bits: u8) -> SampleWordLength {
    let code = bits & 0b111;
    if max_24bit {
        match code {
            0b000 => SampleWordLength::NotIndicated,
            0b001 => SampleWordLength::Bits20,
            0b010 => SampleWordLength::Bits22,
            0b100 => SampleWordLength::Bits23,
            0b101 => SampleWordLength::Bits24,
            0b110 => SampleWordLength::Bits21,
            other => SampleWordLength::Reserved(other),
        }
    } else {
        match code {
            0b000 => SampleWordLength::NotIndicated,
            0b001 => SampleWordLength::Bits16,
            0b010 => SampleWordLength::Bits18,
            0b100 => SampleWordLength::Bits19,
            0b101 => SampleWordLength::Bits20,
            0b110 => SampleWordLength::Bits17,
            other => SampleWordLength::Reserved(other),
        }
    }
}

fn encode_aux_bits_usage(usage: AuxBitsUsage) -> Result<u8, ChannelStatusError> {
    match usage {
        AuxBitsUsage::Maximum20BitUndefined => Ok(0b000),
        AuxBitsUsage::Maximum24BitMainAudio => Ok(0b001),
        AuxBitsUsage::Maximum20BitCoordination => Ok(0b010),
        AuxBitsUsage::Reserved(code) if code <= 0b111 => Ok(code),
        AuxBitsUsage::Reserved(code) => Err(ChannelStatusError::InvalidFieldRange {
            field_zh: "专业级辅助采样位用途",
            value: code,
            max_value: 0b111,
        }),
    }
}

fn decode_aux_bits_usage(bits: u8) -> AuxBitsUsage {
    match bits & 0b111 {
        0b000 => AuxBitsUsage::Maximum20BitUndefined,
        0b001 => AuxBitsUsage::Maximum24BitMainAudio,
        0b010 => AuxBitsUsage::Maximum20BitCoordination,
        other => AuxBitsUsage::Reserved(other),
    }
}

fn encode_pro_channel_mode(mode: ProfessionalChannelMode) -> Result<u8, ChannelStatusError> {
    match mode {
        ProfessionalChannelMode::NotIndicated => Ok(0x0),
        ProfessionalChannelMode::TwoChannel => Ok(0x1),
        ProfessionalChannelMode::SingleChannel => Ok(0x2),
        ProfessionalChannelMode::PrimarySecondary => Ok(0x3),
        ProfessionalChannelMode::Stereophonic => Ok(0x4),
        ProfessionalChannelMode::SingleChannelDoubleFrequency => Ok(0x5),
        ProfessionalChannelMode::StereophonicDoubleFrequency => Ok(0x6),
        ProfessionalChannelMode::Reserved(code) if code <= 0x0F => Ok(code),
        ProfessionalChannelMode::Reserved(code) => Err(ChannelStatusError::InvalidFieldRange {
            field_zh: "专业级声道模式",
            value: code,
            max_value: 0x0F,
        }),
    }
}

fn decode_pro_channel_mode(bits: u8) -> ProfessionalChannelMode {
    match bits & 0x0F {
        0x0 => ProfessionalChannelMode::NotIndicated,
        0x1 => ProfessionalChannelMode::TwoChannel,
        0x2 => ProfessionalChannelMode::SingleChannel,
        0x3 => ProfessionalChannelMode::PrimarySecondary,
        0x4 => ProfessionalChannelMode::Stereophonic,
        0x5 => ProfessionalChannelMode::SingleChannelDoubleFrequency,
        0x6 => ProfessionalChannelMode::StereophonicDoubleFrequency,
        other => ProfessionalChannelMode::Reserved(other),
    }
}

fn encode_clock_accuracy(acc: ClockAccuracy) -> u8 {
    match acc {
        ClockAccuracy::Level2Normal => 0b00,
        ClockAccuracy::Level1High => 0b01,
        ClockAccuracy::Level3VariablePitch => 0b10,
        ClockAccuracy::InterfaceNotMatched => 0b11,
    }
}

fn decode_clock_accuracy(bits: u8) -> ClockAccuracy {
    match bits & 0b11 {
        0b00 => ClockAccuracy::Level2Normal,
        0b01 => ClockAccuracy::Level1High,
        0b10 => ClockAccuracy::Level3VariablePitch,
        _ => ClockAccuracy::InterfaceNotMatched,
    }
}

fn check_range(field_zh: &'static str, value: u8, max_value: u8) -> Result<(), ChannelStatusError> {
    if value > max_value {
        return Err(ChannelStatusError::InvalidFieldRange {
            field_zh,
            value,
            max_value,
        });
    }
    Ok(())
}

impl ChannelStatusBlock {
    pub fn mode(&self) -> ChannelStatusMode {
        match self {
            Self::Consumer(_) => ChannelStatusMode::Consumer,
            Self::Professional(_) => ChannelStatusMode::Professional,
        }
    }

    pub fn sampling_frequency(&self) -> SamplingFrequency {
        match self {
            Self::Consumer(c) => c.sampling_frequency,
            Self::Professional(p) => p.sampling_frequency,
        }
    }

    pub fn audio_format(&self) -> AudioDataFormat {
        match self {
            Self::Consumer(c) => c.audio_format,
            Self::Professional(p) => p.audio_format,
        }
    }

    pub fn encode(&self) -> Result<[u8; CHANNEL_STATUS_BYTES], ChannelStatusError> {
        let mut bytes = [0_u8; CHANNEL_STATUS_BYTES];
        match self {
            Self::Consumer(c) => {
                check_range("消费级模式字段", c.mode_bits, 0b11)?;
                check_range("消费级分类码", c.category_code, 0x7F)?;
                check_range("消费级源编号", c.source_number, 0x0F)?;
                check_range("消费级声道编号", c.channel_number, 0x0F)?;
                check_range(
                    "消费级原始采样率编码",
                    c.original_sampling_frequency_code,
                    0x0F,
                )?;
                check_range("消费级 CGMS-A 标志", c.cgms_a_bits, 0b11)?;

                let format_bit = u8::from(c.audio_format == AudioDataFormat::NonPcmCompressed);
                let cp_bit = u8::from(c.copyright_not_asserted);
                let pre_bits = encode_consumer_pre_emphasis(c.pre_emphasis)?;
                bytes[0] = (format_bit << 1)
                    | (cp_bit << 2)
                    | ((pre_bits & 0b111) << 3)
                    | ((c.mode_bits & 0b11) << 6);

                bytes[1] = (c.category_code & 0x7F) | (u8::from(c.original_generation_bit) << 7);
                bytes[2] = (c.source_number & 0x0F) | ((c.channel_number & 0x0F) << 4);

                let fs_nibble = encode_consumer_sampling_frequency(c.sampling_frequency)?;
                let clock_bits = encode_clock_accuracy(c.clock_accuracy);
                bytes[3] = (fs_nibble & 0x0F) | ((clock_bits & 0b11) << 4);

                let wl_bits = encode_word_length(c.max_word_length_24bit, c.word_length)?;
                bytes[4] = u8::from(c.max_word_length_24bit)
                    | ((wl_bits & 0b111) << 1)
                    | ((c.original_sampling_frequency_code & 0x0F) << 4);
                bytes[5] = c.cgms_a_bits & 0b11;
            }
            Self::Professional(p) => {
                check_range("专业级用户位管理", p.user_bits_management, 0x0F)?;
                check_range("专业级对齐电平字段", p.alignment_level_bits, 0b11)?;
                check_range("专业级数字音频参考信号", p.reference_signal_bits, 0b11)?;

                let format_bit = u8::from(p.audio_format == AudioDataFormat::NonPcmCompressed);
                let pre_bits = encode_professional_pre_emphasis(p.pre_emphasis)?;
                let lock_bit = u8::from(p.source_sampling_unlocked);
                let (base_fs, ext_fs) =
                    encode_professional_sampling_frequency(p.sampling_frequency)?;
                bytes[0] = 0x01
                    | (format_bit << 1)
                    | ((pre_bits & 0b111) << 2)
                    | (lock_bit << 5)
                    | ((base_fs & 0b11) << 6);

                let ch_mode = encode_pro_channel_mode(p.channel_mode)?;
                bytes[1] = (ch_mode & 0x0F) | ((p.user_bits_management & 0x0F) << 4);

                let aux_bits = encode_aux_bits_usage(p.aux_bits_usage)?;
                let max_24bit = p.aux_bits_usage == AuxBitsUsage::Maximum24BitMainAudio;
                let wl_bits = encode_word_length(max_24bit, p.word_length)?;
                bytes[2] = (aux_bits & 0b111)
                    | ((wl_bits & 0b111) << 3)
                    | ((p.alignment_level_bits & 0b11) << 6);

                bytes[3] = p.multichannel_mode_byte;
                bytes[4] = (p.reference_signal_bits & 0b11) | ((ext_fs & 0x0F) << 3);

                bytes[6..10].copy_from_slice(&p.origin_ascii);
                bytes[10..14].copy_from_slice(&p.destination_ascii);
                bytes[14..18].copy_from_slice(&p.local_sample_address.to_le_bytes());
                bytes[18..22].copy_from_slice(&p.time_of_day_sample_address.to_le_bytes());
                bytes[22] = p.reliability_flags;
                bytes[23] = compute_aes3_crc8(&bytes[..CHANNEL_STATUS_BYTES - 1])?;
            }
        }
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ChannelStatusError> {
        let (block, crc_valid) = Self::decode_with_crc_status(bytes)?;
        if let Self::Professional(ref pro) = block
            && !crc_valid
        {
            let computed = compute_aes3_crc8(&bytes[..CHANNEL_STATUS_BYTES - 1])?;
            return Err(ChannelStatusError::Aes3CrcMismatch {
                computed,
                stored: pro.crc8,
            });
        }
        Ok(block)
    }

    pub fn decode_with_crc_status(bytes: &[u8]) -> Result<(Self, bool), ChannelStatusError> {
        if bytes.len() != CHANNEL_STATUS_BYTES {
            return Err(ChannelStatusError::InvalidBlockLength {
                actual: bytes.len(),
            });
        }

        let is_professional = (bytes[0] & 0x01) != 0;
        let audio_format = if (bytes[0] & 0x02) != 0 {
            AudioDataFormat::NonPcmCompressed
        } else {
            AudioDataFormat::LinearPcm
        };

        if !is_professional {
            let max_24bit = (bytes[4] & 0x01) != 0;
            let consumer = ConsumerChannelStatus {
                audio_format,
                copyright_not_asserted: (bytes[0] & 0x04) != 0,
                pre_emphasis: decode_consumer_pre_emphasis((bytes[0] >> 3) & 0b111),
                mode_bits: (bytes[0] >> 6) & 0b11,
                category_code: bytes[1] & 0x7F,
                original_generation_bit: (bytes[1] & 0x80) != 0,
                source_number: bytes[2] & 0x0F,
                channel_number: (bytes[2] >> 4) & 0x0F,
                sampling_frequency: decode_consumer_sampling_frequency(bytes[3] & 0x0F),
                clock_accuracy: decode_clock_accuracy((bytes[3] >> 4) & 0b11),
                max_word_length_24bit: max_24bit,
                word_length: decode_word_length(max_24bit, (bytes[4] >> 1) & 0b111),
                original_sampling_frequency_code: (bytes[4] >> 4) & 0x0F,
                cgms_a_bits: bytes[5] & 0b11,
            };
            Ok((Self::Consumer(consumer), true))
        } else {
            let aux_bits_usage = decode_aux_bits_usage(bytes[2] & 0b111);
            let max_24bit = aux_bits_usage == AuxBitsUsage::Maximum24BitMainAudio;
            let crc_ok = verify_aes3_crc8(bytes)?;

            let mut origin_ascii = [0_u8; 4];
            origin_ascii.copy_from_slice(&bytes[6..10]);
            let mut destination_ascii = [0_u8; 4];
            destination_ascii.copy_from_slice(&bytes[10..14]);
            let local_sample_address =
                u32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]);
            let time_of_day_sample_address =
                u32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);

            let pro = ProfessionalChannelStatus {
                audio_format,
                pre_emphasis: decode_professional_pre_emphasis((bytes[0] >> 2) & 0b111),
                source_sampling_unlocked: (bytes[0] & 0x20) != 0,
                sampling_frequency: decode_professional_sampling_frequency(
                    (bytes[0] >> 6) & 0b11,
                    (bytes[4] >> 3) & 0x0F,
                ),
                channel_mode: decode_pro_channel_mode(bytes[1] & 0x0F),
                user_bits_management: (bytes[1] >> 4) & 0x0F,
                aux_bits_usage,
                word_length: decode_word_length(max_24bit, (bytes[2] >> 3) & 0b111),
                alignment_level_bits: (bytes[2] >> 6) & 0b11,
                reference_signal_bits: bytes[4] & 0b11,
                multichannel_mode_byte: bytes[3],
                origin_ascii,
                destination_ascii,
                local_sample_address,
                time_of_day_sample_address,
                reliability_flags: bytes[22],
                crc8: bytes[23],
            };
            Ok((Self::Professional(pro), crc_ok))
        }
    }

    pub fn fingerprint_fnv1a_64(&self) -> Result<u64, ChannelStatusError> {
        let encoded = self.encode()?;
        Ok(compute_fnv1a_64(&encoded))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticCode {
    SampleRateMismatch,
    Aes3CrcError,
    SubframeParityError,
    BmcEncodingViolation,
    IllegalScmsTransition,
    InvalidBlockLength,
}

impl DiagnosticCode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SampleRateMismatch => "采样率不匹配",
            Self::Aes3CrcError => "AES3 CRC-8 校验错误",
            Self::SubframeParityError => "子帧奇偶校验错误",
            Self::BmcEncodingViolation => "双相标记编码违例",
            Self::IllegalScmsTransition => "非法 SCMS 拷贝状态迁移",
            Self::InvalidBlockLength => "通道状态块长度异常",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticFinding {
    pub block_index: usize,
    pub code: DiagnosticCode,
    pub severity: DiagnosticSeverity,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelStatusDiagnosticReport {
    pub inspected_blocks: usize,
    pub sample_rate_mismatch_count: usize,
    pub crc_error_count: usize,
    pub parity_error_count: usize,
    pub bmc_violation_count: usize,
    pub illegal_scms_transition_count: usize,
    pub issue_counts_by_code: BTreeMap<DiagnosticCode, usize>,
    pub affected_block_indices: BTreeSet<usize>,
    pub findings: Vec<DiagnosticFinding>,
    pub fingerprint_fnv1a_64: u64,
    pub summary_zh: String,
}

impl ChannelStatusDiagnosticReport {
    pub fn is_clean(&self) -> bool {
        self.findings.is_empty()
    }
}

#[derive(Debug, Default)]
pub struct ChannelStatusAuditor {
    inspected_blocks: usize,
    sample_rate_mismatch_count: usize,
    crc_error_count: usize,
    parity_error_count: usize,
    bmc_violation_count: usize,
    illegal_scms_transition_count: usize,
    issue_counts_by_code: BTreeMap<DiagnosticCode, usize>,
    affected_block_indices: BTreeSet<usize>,
    findings: Vec<DiagnosticFinding>,
    fingerprint_buffer: Vec<u8>,
}

impl ChannelStatusAuditor {
    pub fn new() -> Self {
        Self::default()
    }

    fn record_issue(
        &mut self,
        block_index: usize,
        code: DiagnosticCode,
        severity: DiagnosticSeverity,
        message_zh: String,
    ) {
        *self.issue_counts_by_code.entry(code).or_insert(0) += 1;
        self.affected_block_indices.insert(block_index);
        self.findings.push(DiagnosticFinding {
            block_index,
            code,
            severity,
            message_zh,
        });
    }

    pub fn inspect_raw_block(
        &mut self,
        block_index: usize,
        raw_bytes: &[u8],
        nominal_sample_rate_hz: Option<u32>,
    ) {
        self.inspected_blocks += 1;
        self.fingerprint_buffer
            .extend_from_slice(&(block_index as u64).to_le_bytes());
        self.fingerprint_buffer
            .extend_from_slice(&(raw_bytes.len() as u64).to_le_bytes());
        self.fingerprint_buffer.extend_from_slice(raw_bytes);

        match ChannelStatusBlock::decode_with_crc_status(raw_bytes) {
            Err(err) => {
                self.record_issue(
                    block_index,
                    DiagnosticCode::InvalidBlockLength,
                    DiagnosticSeverity::Error,
                    format!("第 {} 块解码失败：{}", block_index, err),
                );
            }
            Ok((block, crc_ok)) => {
                if !crc_ok {
                    self.crc_error_count += 1;
                    let computed = match compute_aes3_crc8(&raw_bytes[..CHANNEL_STATUS_BYTES - 1]) {
                        Ok(v) => v,
                        Err(_) => 0,
                    };
                    let stored = raw_bytes[CHANNEL_STATUS_BYTES - 1];
                    self.record_issue(
                        block_index,
                        DiagnosticCode::Aes3CrcError,
                        DiagnosticSeverity::Error,
                        format!(
                            "第 {} 块 AES3 CRC-8 校验失败：计算值为 0x{:02X}，存储值为 0x{:02X}",
                            block_index, computed, stored
                        ),
                    );
                }

                if let Some(target_hz) = nominal_sample_rate_hz {
                    match block.sampling_frequency().frequency_hz() {
                        Some(declared_hz) if declared_hz != target_hz => {
                            self.sample_rate_mismatch_count += 1;
                            self.record_issue(
                                block_index,
                                DiagnosticCode::SampleRateMismatch,
                                DiagnosticSeverity::Error,
                                format!(
                                    "第 {} 块采样率不匹配：声明为 {} Hz，参考时钟为 {} Hz",
                                    block_index, declared_hz, target_hz
                                ),
                            );
                        }
                        None => {
                            self.sample_rate_mismatch_count += 1;
                            self.record_issue(
                                block_index,
                                DiagnosticCode::SampleRateMismatch,
                                DiagnosticSeverity::Warning,
                                format!(
                                    "第 {} 块未声明有效采样率（{}），无法与参考时钟 {} Hz 对齐",
                                    block_index,
                                    block.sampling_frequency().label_zh(),
                                    target_hz
                                ),
                            );
                        }
                        Some(_) => {}
                    }
                }
            }
        }
    }

    pub fn inspect_subframe_parity(
        &mut self,
        block_index: usize,
        subframe_word: u32,
        mode: ParityMode,
    ) {
        self.fingerprint_buffer
            .extend_from_slice(&subframe_word.to_le_bytes());
        if !verify_subframe_parity(subframe_word, mode) {
            self.parity_error_count += 1;
            let mode_label = match mode {
                ParityMode::Even => "偶校验",
                ParityMode::Odd => "奇校验",
            };
            self.record_issue(
                block_index,
                DiagnosticCode::SubframeParityError,
                DiagnosticSeverity::Error,
                format!(
                    "第 {} 块子帧 0x{:08X} 未通过{}检查",
                    block_index, subframe_word, mode_label
                ),
            );
        }
    }

    pub fn inspect_bmc_stream(
        &mut self,
        block_index: usize,
        half_cells: &[bool],
        previous_level: Option<bool>,
    ) {
        for &cell in half_cells {
            self.fingerprint_buffer.push(u8::from(cell));
        }
        match validate_bmc_stream(half_cells, previous_level) {
            Err(err) => {
                self.bmc_violation_count += 1;
                self.record_issue(
                    block_index,
                    DiagnosticCode::BmcEncodingViolation,
                    DiagnosticSeverity::Error,
                    format!("第 {} 块双相标记编码检查失败：{}", block_index, err),
                );
            }
            Ok(report) if !report.is_valid => {
                let total_violations = report.boundary_violation_indices.len()
                    + report.run_length_violation_indices.len();
                self.bmc_violation_count += total_violations;
                self.record_issue(
                    block_index,
                    DiagnosticCode::BmcEncodingViolation,
                    DiagnosticSeverity::Error,
                    format!(
                        "第 {} 块检测到 {} 处双相标记编码违例（边界缺失 {} 处，连长超限 {} 处）",
                        block_index,
                        total_violations,
                        report.boundary_violation_indices.len(),
                        report.run_length_violation_indices.len()
                    ),
                );
            }
            Ok(_) => {}
        }
    }

    pub fn inspect_scms_transition(&mut self, block_index: usize, event: ScmsTransitionEvent) {
        self.fingerprint_buffer.push(event.from as u8);
        self.fingerprint_buffer.push(event.to as u8);
        self.fingerprint_buffer.push(event.action as u8);
        if let Err(err) = validate_scms_transition(event.from, event.to, event.action) {
            self.illegal_scms_transition_count += 1;
            self.record_issue(
                block_index,
                DiagnosticCode::IllegalScmsTransition,
                DiagnosticSeverity::Error,
                format!("第 {} 块检测到{}", block_index, err),
            );
        }
    }

    pub fn finalize_report(self) -> ChannelStatusDiagnosticReport {
        let mut digest_input = self.fingerprint_buffer;
        digest_input.extend_from_slice(&(self.inspected_blocks as u64).to_le_bytes());
        digest_input.extend_from_slice(&(self.sample_rate_mismatch_count as u64).to_le_bytes());
        digest_input.extend_from_slice(&(self.crc_error_count as u64).to_le_bytes());
        digest_input.extend_from_slice(&(self.parity_error_count as u64).to_le_bytes());
        digest_input.extend_from_slice(&(self.bmc_violation_count as u64).to_le_bytes());
        digest_input.extend_from_slice(&(self.illegal_scms_transition_count as u64).to_le_bytes());
        let fingerprint = compute_fnv1a_64(&digest_input);

        let status_zh = if self.findings.is_empty() {
            "全部校验通过"
        } else {
            "存在异常告警或错误"
        };

        let summary_zh = format!(
            "S/PDIF 与 AES3 通道状态诊断报告（{}）：共检查 {} 个状态块，采样率不匹配 {} 次，CRC-8 错误 {} 次，子帧奇偶校验错误 {} 次，双相标记编码违例 {} 次，非法 SCMS 拷贝状态迁移 {} 次，涉及异常块 {} 个，FNV-1a 指纹 0x{:016X}。",
            status_zh,
            self.inspected_blocks,
            self.sample_rate_mismatch_count,
            self.crc_error_count,
            self.parity_error_count,
            self.bmc_violation_count,
            self.illegal_scms_transition_count,
            self.affected_block_indices.len(),
            fingerprint
        );

        ChannelStatusDiagnosticReport {
            inspected_blocks: self.inspected_blocks,
            sample_rate_mismatch_count: self.sample_rate_mismatch_count,
            crc_error_count: self.crc_error_count,
            parity_error_count: self.parity_error_count,
            bmc_violation_count: self.bmc_violation_count,
            illegal_scms_transition_count: self.illegal_scms_transition_count,
            issue_counts_by_code: self.issue_counts_by_code,
            affected_block_indices: self.affected_block_indices,
            findings: self.findings,
            fingerprint_fnv1a_64: fingerprint,
            summary_zh,
        }
    }
}

#[cfg(test)]
mod tests;
