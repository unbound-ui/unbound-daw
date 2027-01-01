use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SUBFRAME_BITS: usize = 32;
const SUBFRAME_TIME_SLOTS: usize = 64;
const PREAMBLE_SLOTS: usize = 8;
const DATA_BITS: usize = 28;
const CHANNEL_STATUS_BYTES: usize = 24;
const CHANNEL_STATUS_FRAMES: usize = 192;
const CRCC_POLY_LSB: u8 = 0xB8;
const PREAMBLE_X_PATTERN: u8 = 0b1110_0010;
const PREAMBLE_Y_PATTERN: u8 = 0b1110_0100;
const PREAMBLE_Z_PATTERN: u8 = 0b1110_1000;
const PREAMBLE_X_TAG: u8 = 0b0100;
const PREAMBLE_Y_TAG: u8 = 0b0010;
const PREAMBLE_Z_TAG: u8 = 0b1000;
const MAX_AUDIO_20: i32 = (1 << 19) - 1;
const MIN_AUDIO_20: i32 = -(1 << 19);
const MAX_AUDIO_24: i32 = (1 << 23) - 1;
const MIN_AUDIO_24: i32 = -(1 << 23);
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aes3Error {
    InvalidWordLength { bits: u8 },
    AudioSampleOutOfRange { sample: i32, bits: u8 },
    AuxDataOutOfRange { aux: u8 },
    InvalidPreambleBits { bits: u8 },
    InvalidPreamblePattern { pattern: u8 },
    ParityMismatch { expected: bool, actual: bool },
    InvalidChannelStatusLength { len: usize },
    ChannelStatusFrameOutOfRange { index: usize },
    CrccMismatch { expected: u8, actual: u8 },
    InvalidBmcCellLength { len: usize },
    BmcViolation { slot: usize, detail: String },
    SubframeOutOfSync { index: usize, reason: String },
    EmptyInput,
}

impl fmt::Display for Aes3Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWordLength { bits } => {
                write!(f, "不支持的音频字长：{} 位（仅支持 20 或 24 位）", bits)
            }
            Self::AudioSampleOutOfRange { sample, bits } => {
                write!(f, "音频采样值 {} 超出 {} 位有符号范围", sample, bits)
            }
            Self::AuxDataOutOfRange { aux } => {
                write!(f, "辅助数据值 {} 超出 4 位范围（0..=15）", aux)
            }
            Self::InvalidPreambleBits { bits } => {
                write!(f, "无效的子帧前导码标记位：0b{:04b}", bits)
            }
            Self::InvalidPreamblePattern { pattern } => {
                write!(f, "无效的双相标记前导码电平序列：0b{:08b}", pattern)
            }
            Self::ParityMismatch { expected, actual } => {
                write!(
                    f,
                    "子帧偶校验失败：期望 {}，实际 {}",
                    if *expected { 1 } else { 0 },
                    if *actual { 1 } else { 0 }
                )
            }
            Self::InvalidChannelStatusLength { len } => {
                write!(f, "通道状态块长度无效：实际 {}（需 24 字节或 192 位）", len)
            }
            Self::ChannelStatusFrameOutOfRange { index } => {
                write!(f, "通道状态帧索引越界：{}（有效范围 0..=191）", index)
            }
            Self::CrccMismatch { expected, actual } => {
                write!(
                    f,
                    "通道状态 CRCC 校验失败：期望 0x{:02X}，实际 0x{:02X}",
                    expected, actual
                )
            }
            Self::InvalidBmcCellLength { len } => {
                write!(f, "双相标记单元长度无效：实际 {}（需为 64 的整数倍）", len)
            }
            Self::BmcViolation { slot, detail } => {
                write!(f, "双相标记编码违反规则（时隙 {}）：{}", slot, detail)
            }
            Self::SubframeOutOfSync { index, reason } => {
                write!(f, "子帧 {} 失步：{}", index, reason)
            }
            Self::EmptyInput => write!(f, "输入数据为空，无法执行编解码"),
        }
    }
}

impl Error for Aes3Error {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Preamble {
    X,
    Y,
    Z,
}

impl Preamble {
    pub fn from_tag(bits: u8) -> Result<Self, Aes3Error> {
        match bits & 0x0F {
            PREAMBLE_X_TAG => Ok(Self::X),
            PREAMBLE_Y_TAG => Ok(Self::Y),
            PREAMBLE_Z_TAG => Ok(Self::Z),
            other => Err(Aes3Error::InvalidPreambleBits { bits: other }),
        }
    }

    pub fn to_tag(self) -> u8 {
        match self {
            Self::X => PREAMBLE_X_TAG,
            Self::Y => PREAMBLE_Y_TAG,
            Self::Z => PREAMBLE_Z_TAG,
        }
    }

    pub fn to_bmc_pattern(self, prev_level: bool) -> u8 {
        let base = match self {
            Self::X => PREAMBLE_X_PATTERN,
            Self::Y => PREAMBLE_Y_PATTERN,
            Self::Z => PREAMBLE_Z_PATTERN,
        };
        if prev_level { !base } else { base }
    }

    pub fn from_bmc_pattern(pattern: u8, prev_level: bool) -> Result<Self, Aes3Error> {
        let normalized = if prev_level { !pattern } else { pattern };
        match normalized {
            PREAMBLE_X_PATTERN => Ok(Self::X),
            PREAMBLE_Y_PATTERN => Ok(Self::Y),
            PREAMBLE_Z_PATTERN => Ok(Self::Z),
            _ => Err(Aes3Error::InvalidPreamblePattern { pattern }),
        }
    }

    pub fn is_block_start(self) -> bool {
        matches!(self, Self::Z)
    }

    pub fn is_channel_a(self) -> bool {
        matches!(self, Self::X | Self::Z)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioWordLength {
    Bits20,
    Bits24,
}

impl AudioWordLength {
    pub fn bits(self) -> u8 {
        match self {
            Self::Bits20 => 20,
            Self::Bits24 => 24,
        }
    }

    pub fn from_bits(bits: u8) -> Result<Self, Aes3Error> {
        match bits {
            20 => Ok(Self::Bits20),
            24 => Ok(Self::Bits24),
            other => Err(Aes3Error::InvalidWordLength { bits: other }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Subframe {
    pub preamble: Preamble,
    pub aux_data: u8,
    pub audio_sample: i32,
    pub word_length: AudioWordLength,
    pub validity: bool,
    pub user_data: bool,
    pub channel_status: bool,
    pub parity: bool,
}

impl Subframe {
    pub fn new(
        preamble: Preamble,
        aux_data: u8,
        audio_sample: i32,
        word_length: AudioWordLength,
        validity: bool,
        user_data: bool,
        channel_status: bool,
    ) -> Result<Self, Aes3Error> {
        validate_audio_and_aux(aux_data, audio_sample, word_length)?;
        let resolved_aux = match word_length {
            AudioWordLength::Bits20 => aux_data,
            AudioWordLength::Bits24 => (audio_sample as u32 & 0x0F) as u8,
        };
        let audio_slot_bits = pack_audio_slot_bits(resolved_aux, audio_sample, word_length);
        let parity = compute_even_parity(audio_slot_bits, validity, user_data, channel_status);
        Ok(Self {
            preamble,
            aux_data: resolved_aux,
            audio_sample,
            word_length,
            validity,
            user_data,
            channel_status,
            parity,
        })
    }

    pub fn encode_u32(&self) -> Result<u32, Aes3Error> {
        validate_audio_and_aux(self.aux_data, self.audio_sample, self.word_length)?;
        let audio_slot_bits =
            pack_audio_slot_bits(self.aux_data, self.audio_sample, self.word_length);
        let mut word = u32::from(self.preamble.to_tag()) & 0x0F;
        word |= (audio_slot_bits & 0x00FF_FFFF) << 4;
        if self.validity {
            word |= 1 << 28;
        }
        if self.user_data {
            word |= 1 << 29;
        }
        if self.channel_status {
            word |= 1 << 30;
        }
        if self.parity {
            word |= 1 << 31;
        }
        Ok(word)
    }

    pub fn decode_u32(raw: u32, word_length: AudioWordLength) -> Result<Self, Aes3Error> {
        let preamble = Preamble::from_tag((raw & 0x0F) as u8)?;
        let audio_slot_bits = (raw >> 4) & 0x00FF_FFFF;
        let aux_data = (audio_slot_bits & 0x0F) as u8;
        let audio_sample = match word_length {
            AudioWordLength::Bits20 => {
                let raw20 = ((audio_slot_bits >> 4) & 0x000F_FFFF) as i32;
                (raw20 << 12) >> 12
            }
            AudioWordLength::Bits24 => {
                let raw24 = (audio_slot_bits & 0x00FF_FFFF) as i32;
                (raw24 << 8) >> 8
            }
        };
        let validity = ((raw >> 28) & 1) != 0;
        let user_data = ((raw >> 29) & 1) != 0;
        let channel_status = ((raw >> 30) & 1) != 0;
        let parity = ((raw >> 31) & 1) != 0;
        let expected_parity =
            compute_even_parity(audio_slot_bits, validity, user_data, channel_status);
        if parity != expected_parity {
            return Err(Aes3Error::ParityMismatch {
                expected: expected_parity,
                actual: parity,
            });
        }
        Ok(Self {
            preamble,
            aux_data,
            audio_sample,
            word_length,
            validity,
            user_data,
            channel_status,
            parity,
        })
    }

    pub fn verify_parity(&self) -> Result<(), Aes3Error> {
        let audio_slot_bits =
            pack_audio_slot_bits(self.aux_data, self.audio_sample, self.word_length);
        let expected = compute_even_parity(
            audio_slot_bits,
            self.validity,
            self.user_data,
            self.channel_status,
        );
        if self.parity != expected {
            return Err(Aes3Error::ParityMismatch {
                expected,
                actual: self.parity,
            });
        }
        Ok(())
    }

    pub fn payload_bit_count(&self) -> usize {
        SUBFRAME_BITS - 4
    }
}

fn validate_audio_and_aux(
    aux_data: u8,
    audio_sample: i32,
    word_length: AudioWordLength,
) -> Result<(), Aes3Error> {
    if aux_data > 0x0F {
        return Err(Aes3Error::AuxDataOutOfRange { aux: aux_data });
    }
    match word_length {
        AudioWordLength::Bits20 => {
            if !(MIN_AUDIO_20..=MAX_AUDIO_20).contains(&audio_sample) {
                return Err(Aes3Error::AudioSampleOutOfRange {
                    sample: audio_sample,
                    bits: 20,
                });
            }
        }
        AudioWordLength::Bits24 => {
            if !(MIN_AUDIO_24..=MAX_AUDIO_24).contains(&audio_sample) {
                return Err(Aes3Error::AudioSampleOutOfRange {
                    sample: audio_sample,
                    bits: 24,
                });
            }
        }
    }
    Ok(())
}

fn pack_audio_slot_bits(aux_data: u8, audio_sample: i32, word_length: AudioWordLength) -> u32 {
    match word_length {
        AudioWordLength::Bits20 => {
            let sample20 = (audio_sample as u32) & 0x000F_FFFF;
            (u32::from(aux_data) & 0x0F) | (sample20 << 4)
        }
        AudioWordLength::Bits24 => (audio_sample as u32) & 0x00FF_FFFF,
    }
}

pub fn compute_even_parity(
    audio_slot_bits: u32,
    validity: bool,
    user_data: bool,
    channel_status: bool,
) -> bool {
    let mut ones = (audio_slot_bits & 0x00FF_FFFF).count_ones();
    if validity {
        ones += 1;
    }
    if user_data {
        ones += 1;
    }
    if channel_status {
        ones += 1;
    }
    (ones & 1) == 1
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleRateCode {
    Unspecified,
    Khz32,
    Khz44_1,
    Khz48,
    Khz88_2,
    Khz96,
    Khz176_4,
    Khz192,
    Other(u8),
}

impl SampleRateCode {
    pub fn label(self) -> String {
        match self {
            Self::Unspecified => "未指定".to_string(),
            Self::Khz32 => "32 kHz".to_string(),
            Self::Khz44_1 => "44.1 kHz".to_string(),
            Self::Khz48 => "48 kHz".to_string(),
            Self::Khz88_2 => "88.2 kHz".to_string(),
            Self::Khz96 => "96 kHz".to_string(),
            Self::Khz176_4 => "176.4 kHz".to_string(),
            Self::Khz192 => "192 kHz".to_string(),
            Self::Other(code) => format!("扩展采样率({})", code),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmphasisMode {
    None,
    Microseconds50_15,
    CcitJ17,
    Reserved(u8),
}

impl EmphasisMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "无预加重",
            Self::Microseconds50_15 => "50/15 微秒",
            Self::CcitJ17 => "CCITT J.17",
            Self::Reserved(_) => "保留模式",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelStatusWordLength {
    NotIndicated,
    Bits16,
    Bits18,
    Bits19,
    Bits20,
    Bits22,
    Bits23,
    Bits24,
    Reserved(u8),
}

impl ChannelStatusWordLength {
    pub fn label(self) -> &'static str {
        match self {
            Self::NotIndicated => "未指示",
            Self::Bits16 => "16 位",
            Self::Bits18 => "18 位",
            Self::Bits19 => "19 位",
            Self::Bits20 => "20 位",
            Self::Bits22 => "22 位",
            Self::Bits23 => "23 位",
            Self::Bits24 => "24 位",
            Self::Reserved(_) => "保留字长",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelStatusBlock {
    pub bytes: [u8; CHANNEL_STATUS_BYTES],
    pub professional: bool,
    pub non_audio: bool,
    pub emphasis: EmphasisMode,
    pub unlocked: bool,
    pub sample_rate: SampleRateCode,
    pub word_length: ChannelStatusWordLength,
    pub alignment_level: u8,
    pub multichannel_mode: bool,
    pub origin_label: String,
    pub destination_label: String,
    pub local_sample_address: u32,
    pub time_of_day_address: u32,
    pub crcc_byte: u8,
    pub crcc_valid: bool,
}

impl ChannelStatusBlock {
    pub fn compute_crcc(bytes_23: &[u8; 23]) -> u8 {
        let mut crc: u8 = 0xFF;
        for &byte in bytes_23 {
            let mut val = byte;
            for _ in 0..8 {
                let mix = (crc ^ val) & 1;
                crc >>= 1;
                if mix != 0 {
                    crc ^= CRCC_POLY_LSB;
                }
                val >>= 1;
            }
        }
        crc
    }

    pub fn with_updated_crcc(mut bytes: [u8; CHANNEL_STATUS_BYTES]) -> [u8; CHANNEL_STATUS_BYTES] {
        let mut prefix = [0u8; 23];
        prefix.copy_from_slice(&bytes[..23]);
        bytes[23] = Self::compute_crcc(&prefix);
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Aes3Error> {
        if bytes.len() != CHANNEL_STATUS_BYTES {
            return Err(Aes3Error::InvalidChannelStatusLength { len: bytes.len() });
        }
        let mut raw = [0u8; CHANNEL_STATUS_BYTES];
        raw.copy_from_slice(bytes);
        let b0 = raw[0];
        let b2 = raw[2];
        let b3 = raw[3];
        let b4 = raw[4];

        let professional = (b0 & 0x01) != 0;
        let non_audio = (b0 & 0x02) != 0;
        let emphasis_bits = (b0 >> 2) & 0x07;
        let emphasis = match emphasis_bits {
            0b000 | 0b100 => EmphasisMode::None,
            0b110 => EmphasisMode::Microseconds50_15,
            0b111 => EmphasisMode::CcitJ17,
            other => EmphasisMode::Reserved(other),
        };
        let unlocked = (b0 & 0x20) != 0;
        let fs_base = (b0 >> 6) & 0x03;
        let fs_ext = (b4 >> 3) & 0x0F;
        let sample_rate = match (fs_base, fs_ext) {
            (0b01, 0) => SampleRateCode::Khz48,
            (0b10, 0) => SampleRateCode::Khz44_1,
            (0b11, 0) => SampleRateCode::Khz32,
            (0b00, 0) => SampleRateCode::Unspecified,
            (_, 0b0010) => SampleRateCode::Khz96,
            (_, 0b0011) => SampleRateCode::Khz192,
            (_, 0b1010) => SampleRateCode::Khz88_2,
            (_, 0b1011) => SampleRateCode::Khz176_4,
            (_, other) => SampleRateCode::Other(other),
        };

        let wl_bits = b2 & 0x3F;
        let word_length = match wl_bits {
            0 => ChannelStatusWordLength::NotIndicated,
            0b00_1001 => ChannelStatusWordLength::Bits16,
            0b00_1011 => ChannelStatusWordLength::Bits18,
            0b00_1101 => ChannelStatusWordLength::Bits19,
            0b00_1111 => ChannelStatusWordLength::Bits20,
            0b01_0011 => ChannelStatusWordLength::Bits22,
            0b01_0101 => ChannelStatusWordLength::Bits23,
            0b01_0111 => ChannelStatusWordLength::Bits24,
            other => ChannelStatusWordLength::Reserved(other),
        };

        let alignment_level = (b2 >> 6) & 0x03;
        let multichannel_mode = (b3 & 0x80) != 0;
        let origin_label = parse_ascii_label(&raw[6..10]);
        let destination_label = parse_ascii_label(&raw[10..14]);
        let local_sample_address = u32::from_le_bytes([raw[14], raw[15], raw[16], raw[17]]);
        let time_of_day_address = u32::from_le_bytes([raw[18], raw[19], raw[20], raw[21]]);

        let mut prefix = [0u8; 23];
        prefix.copy_from_slice(&raw[..23]);
        let expected_crcc = Self::compute_crcc(&prefix);
        let crcc_byte = raw[23];
        let crcc_valid = crcc_byte == expected_crcc;

        Ok(Self {
            bytes: raw,
            professional,
            non_audio,
            emphasis,
            unlocked,
            sample_rate,
            word_length,
            alignment_level,
            multichannel_mode,
            origin_label,
            destination_label,
            local_sample_address,
            time_of_day_address,
            crcc_byte,
            crcc_valid,
        })
    }

    pub fn from_subframe_bits(bits: &[bool]) -> Result<Self, Aes3Error> {
        if bits.len() != CHANNEL_STATUS_FRAMES {
            return Err(Aes3Error::InvalidChannelStatusLength { len: bits.len() });
        }
        let mut bytes = [0u8; CHANNEL_STATUS_BYTES];
        for (idx, &bit) in bits.iter().enumerate() {
            if bit {
                bytes[idx / 8] |= 1 << (idx % 8);
            }
        }
        Self::from_bytes(&bytes)
    }

    pub fn to_subframe_bits(&self) -> [bool; CHANNEL_STATUS_FRAMES] {
        let mut bits = [false; CHANNEL_STATUS_FRAMES];
        for (byte_idx, &byte) in self.bytes.iter().enumerate() {
            for bit_idx in 0..8 {
                bits[byte_idx * 8 + bit_idx] = ((byte >> bit_idx) & 1) != 0;
            }
        }
        bits
    }

    pub fn verify_crcc(&self) -> Result<(), Aes3Error> {
        let mut prefix = [0u8; 23];
        prefix.copy_from_slice(&self.bytes[..23]);
        let expected = Self::compute_crcc(&prefix);
        if self.crcc_byte != expected {
            return Err(Aes3Error::CrccMismatch {
                expected,
                actual: self.crcc_byte,
            });
        }
        Ok(())
    }

    pub fn bit_at(&self, frame_index: usize) -> Result<bool, Aes3Error> {
        if frame_index >= CHANNEL_STATUS_FRAMES {
            return Err(Aes3Error::ChannelStatusFrameOutOfRange { index: frame_index });
        }
        Ok(((self.bytes[frame_index / 8] >> (frame_index % 8)) & 1) != 0)
    }
}

fn parse_ascii_label(slice: &[u8]) -> String {
    let mut out = String::new();
    for &b in slice {
        if (0x20..=0x7E).contains(&b) {
            out.push(b as char);
        }
    }
    out.trim().to_string()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BmcEncoder {
    last_level: bool,
    pub encoded_subframes: usize,
    pub encoded_cells: usize,
}

impl Default for BmcEncoder {
    fn default() -> Self {
        Self::new()
    }
}

impl BmcEncoder {
    pub fn new() -> Self {
        Self {
            last_level: false,
            encoded_subframes: 0,
            encoded_cells: 0,
        }
    }

    pub fn last_level(&self) -> bool {
        self.last_level
    }

    pub fn encode_data_bit(&mut self, bit: bool) -> [bool; 2] {
        let first = !self.last_level;
        let second = if bit { !first } else { first };
        self.last_level = second;
        self.encoded_cells += 2;
        [first, second]
    }

    pub fn encode_subframe(
        &mut self,
        subframe: &Subframe,
    ) -> Result<[bool; SUBFRAME_TIME_SLOTS], Aes3Error> {
        let raw = subframe.encode_u32()?;
        let mut cells = [false; SUBFRAME_TIME_SLOTS];
        let pattern = subframe.preamble.to_bmc_pattern(self.last_level);
        for slot in 0..PREAMBLE_SLOTS {
            let level = ((pattern >> (7 - slot)) & 1) != 0;
            cells[slot] = level;
            self.last_level = level;
        }
        self.encoded_cells += PREAMBLE_SLOTS;

        for bit_idx in 4..SUBFRAME_BITS {
            let bit = ((raw >> bit_idx) & 1) != 0;
            let pair = self.encode_data_bit(bit);
            let base = PREAMBLE_SLOTS + (bit_idx - 4) * 2;
            cells[base] = pair[0];
            cells[base + 1] = pair[1];
        }
        self.encoded_subframes += 1;
        Ok(cells)
    }

    pub fn encode_stream(&mut self, subframes: &[Subframe]) -> Result<Vec<bool>, Aes3Error> {
        if subframes.is_empty() {
            return Err(Aes3Error::EmptyInput);
        }
        let mut stream = Vec::with_capacity(subframes.len() * SUBFRAME_TIME_SLOTS);
        for subframe in subframes {
            let cells = self.encode_subframe(subframe)?;
            stream.extend_from_slice(&cells);
        }
        Ok(stream)
    }

    pub fn reset(&mut self) {
        self.last_level = false;
        self.encoded_subframes = 0;
        self.encoded_cells = 0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BmcDiagnosticKind {
    PreambleViolation,
    InvalidPreamble,
    SyncLost,
    ParityError,
    MissingBoundaryTransition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BmcDiagnostic {
    pub slot_index: usize,
    pub kind: BmcDiagnosticKind,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BmcDecoder {
    last_level: bool,
    pub in_sync: bool,
    pub decoded_subframes: usize,
    pub preamble_violations: usize,
    pub parity_errors: usize,
    pub sync_loss_count: usize,
    pub diagnostics: Vec<BmcDiagnostic>,
}

impl Default for BmcDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl BmcDecoder {
    pub fn new() -> Self {
        Self {
            last_level: false,
            in_sync: false,
            decoded_subframes: 0,
            preamble_violations: 0,
            parity_errors: 0,
            sync_loss_count: 0,
            diagnostics: Vec::new(),
        }
    }

    pub fn last_level(&self) -> bool {
        self.last_level
    }

    pub fn decode_subframe(
        &mut self,
        cells: &[bool],
        word_length: AudioWordLength,
    ) -> Result<Subframe, Aes3Error> {
        if cells.len() != SUBFRAME_TIME_SLOTS {
            return Err(Aes3Error::InvalidBmcCellLength { len: cells.len() });
        }
        let mut pattern = 0u8;
        for (slot, &level) in cells.iter().take(PREAMBLE_SLOTS).enumerate() {
            if level {
                pattern |= 1 << (7 - slot);
            }
        }
        let preamble = match Preamble::from_bmc_pattern(pattern, self.last_level) {
            Ok(p) => p,
            Err(err) => {
                if self.in_sync {
                    self.sync_loss_count += 1;
                }
                self.in_sync = false;
                self.preamble_violations += 1;
                self.diagnostics.push(BmcDiagnostic {
                    slot_index: self.decoded_subframes * SUBFRAME_TIME_SLOTS,
                    kind: BmcDiagnosticKind::InvalidPreamble,
                    message: err.to_string(),
                });
                self.last_level = cells[SUBFRAME_TIME_SLOTS - 1];
                return Err(err);
            }
        };

        let mut prev = cells[PREAMBLE_SLOTS - 1];
        let mut raw_word = u32::from(preamble.to_tag()) & 0x0F;
        let base_offset = self.decoded_subframes * SUBFRAME_TIME_SLOTS;

        for bit_offset in 0..DATA_BITS {
            let slot_a = PREAMBLE_SLOTS + bit_offset * 2;
            let first = cells[slot_a];
            let second = cells[slot_a + 1];
            if first == prev {
                let diag = BmcDiagnostic {
                    slot_index: base_offset + slot_a,
                    kind: BmcDiagnosticKind::MissingBoundaryTransition,
                    message: format!("数据位 {} 边界缺少电平跳变", bit_offset + 4),
                };
                self.preamble_violations += 1;
                if self.in_sync {
                    self.sync_loss_count += 1;
                }
                self.in_sync = false;
                self.diagnostics.push(diag);
                self.last_level = cells[SUBFRAME_TIME_SLOTS - 1];
                return Err(Aes3Error::BmcViolation {
                    slot: base_offset + slot_a,
                    detail: format!("数据位 {} 边界缺少电平跳变", bit_offset + 4),
                });
            }
            let bit = second != first;
            if bit {
                raw_word |= 1 << (bit_offset + 4);
            }
            prev = second;
        }

        self.last_level = prev;
        match Subframe::decode_u32(raw_word, word_length) {
            Ok(subframe) => {
                self.in_sync = true;
                self.decoded_subframes += 1;
                Ok(subframe)
            }
            Err(err) => {
                if matches!(err, Aes3Error::ParityMismatch { .. }) {
                    self.parity_errors += 1;
                    self.diagnostics.push(BmcDiagnostic {
                        slot_index: base_offset,
                        kind: BmcDiagnosticKind::ParityError,
                        message: err.to_string(),
                    });
                }
                Err(err)
            }
        }
    }

    pub fn decode_stream(
        &mut self,
        cells: &[bool],
        word_length: AudioWordLength,
    ) -> Result<Vec<Subframe>, Aes3Error> {
        if cells.is_empty() {
            return Err(Aes3Error::EmptyInput);
        }
        if !cells.len().is_multiple_of(SUBFRAME_TIME_SLOTS) {
            return Err(Aes3Error::InvalidBmcCellLength { len: cells.len() });
        }
        let count = cells.len() / SUBFRAME_TIME_SLOTS;
        let mut out = Vec::with_capacity(count);
        for idx in 0..count {
            let start = idx * SUBFRAME_TIME_SLOTS;
            let end = start + SUBFRAME_TIME_SLOTS;
            let subframe = self.decode_subframe(&cells[start..end], word_length)?;
            out.push(subframe);
        }
        Ok(out)
    }

    pub fn detect_preamble_violations(cells: &[bool]) -> Vec<BmcDiagnostic> {
        let mut diags = Vec::new();
        if cells.is_empty() {
            return diags;
        }
        let mut run_start = 0usize;
        let mut run_len = 1usize;
        for idx in 1..cells.len() {
            if cells[idx] == cells[idx - 1] {
                run_len += 1;
            } else {
                record_run_violation(run_start, run_len, &mut diags);
                run_start = idx;
                run_len = 1;
            }
        }
        record_run_violation(run_start, run_len, &mut diags);
        diags
    }

    pub fn reset(&mut self) {
        self.last_level = false;
        self.in_sync = false;
        self.decoded_subframes = 0;
        self.preamble_violations = 0;
        self.parity_errors = 0;
        self.sync_loss_count = 0;
        self.diagnostics.clear();
    }
}

fn record_run_violation(run_start: usize, run_len: usize, diags: &mut Vec<BmcDiagnostic>) {
    if run_len >= 4 {
        diags.push(BmcDiagnostic {
            slot_index: run_start,
            kind: BmcDiagnosticKind::PreambleViolation,
            message: format!(
                "检测到连续 {} 个相同电平单元，超出前导码最大允许长度 3",
                run_len
            ),
        });
    } else if run_len == 3 {
        let offset = run_start % SUBFRAME_TIME_SLOTS;
        if offset >= PREAMBLE_SLOTS {
            diags.push(BmcDiagnostic {
                slot_index: run_start,
                kind: BmcDiagnosticKind::PreambleViolation,
                message: format!(
                    "在数据区时隙 {} 检测到非法 3 单元连平（违反双相标记规则）",
                    run_start
                ),
            });
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aes3Snapshot {
    pub total_subframes: usize,
    pub preamble_counts: BTreeMap<String, usize>,
    pub active_preambles: BTreeSet<String>,
    pub parity_errors: usize,
    pub preamble_violations: usize,
    pub sync_loss_count: usize,
    pub in_sync: bool,
    pub crcc_valid: Option<bool>,
    pub sample_rate_label: String,
    pub canonical_digest: String,
}

#[derive(Clone, Debug, Default)]
pub struct Aes3Session {
    preamble_counts: BTreeMap<String, usize>,
    active_preambles: BTreeSet<String>,
    total_subframes: usize,
    channel_status_bits_a: Vec<bool>,
    latest_channel_status: Option<ChannelStatusBlock>,
    parity_errors: usize,
    preamble_violations: usize,
    sync_loss_count: usize,
    in_sync: bool,
}

impl Aes3Session {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ingest_subframe(&mut self, subframe: &Subframe) {
        let key = subframe.preamble.label().to_string();
        let entry = self.preamble_counts.entry(key.clone()).or_insert(0);
        *entry += 1;
        self.active_preambles.insert(key);
        self.total_subframes += 1;
        self.in_sync = true;

        if subframe.preamble.is_block_start() {
            self.channel_status_bits_a.clear();
        }
        if subframe.preamble.is_channel_a()
            && self.channel_status_bits_a.len() < CHANNEL_STATUS_FRAMES
        {
            self.channel_status_bits_a.push(subframe.channel_status);
            if self.channel_status_bits_a.len() == CHANNEL_STATUS_FRAMES
                && let Ok(block) =
                    ChannelStatusBlock::from_subframe_bits(&self.channel_status_bits_a)
            {
                self.latest_channel_status = Some(block);
            }
        }
    }

    pub fn record_decoder_stats(&mut self, decoder: &BmcDecoder) {
        self.parity_errors = decoder.parity_errors;
        self.preamble_violations = decoder.preamble_violations;
        self.sync_loss_count = decoder.sync_loss_count;
        self.in_sync = decoder.in_sync;
    }

    pub fn latest_channel_status(&self) -> Option<&ChannelStatusBlock> {
        self.latest_channel_status.as_ref()
    }

    pub fn snapshot(&self) -> Aes3Snapshot {
        let crcc_valid = self.latest_channel_status.as_ref().map(|b| b.crcc_valid);
        let sample_rate_label = self
            .latest_channel_status
            .as_ref()
            .map(|b| b.sample_rate.label())
            .unwrap_or_else(|| "未同步".to_string());
        let mut digest_input = format!(
            "subframes={};sync={};pe={};pv={};sl={};crcc={:?};fs={}",
            self.total_subframes,
            self.in_sync,
            self.parity_errors,
            self.preamble_violations,
            self.sync_loss_count,
            crcc_valid,
            sample_rate_label
        );
        for (k, v) in &self.preamble_counts {
            digest_input.push(';');
            digest_input.push_str(k);
            digest_input.push('=');
            digest_input.push_str(&v.to_string());
        }
        let digest = fnv1a_64_hex(digest_input.as_bytes());
        Aes3Snapshot {
            total_subframes: self.total_subframes,
            preamble_counts: self.preamble_counts.clone(),
            active_preambles: self.active_preambles.clone(),
            parity_errors: self.parity_errors,
            preamble_violations: self.preamble_violations,
            sync_loss_count: self.sync_loss_count,
            in_sync: self.in_sync,
            crcc_valid,
            sample_rate_label,
            canonical_digest: digest,
        }
    }
}

fn fnv1a_64_hex(bytes: &[u8]) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    format!("{:016x}", hash)
}

#[cfg(test)]
mod tests;
