use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MADI_CHANNELS_64: usize = 64;
const MADI_CHANNELS_56: usize = 56;
const MADI_LINK_RATE_HZ: u64 = 125_000_000;
const MADI_PAYLOAD_RATE_HZ: u64 = 100_000_000;
const MADI_MAX_COAX_METERS: u32 = 100;
const MADI_MAX_MULTIMODE_METERS: u32 = 2_000;
const MADI_MAX_SINGLEMODE_METERS: u32 = 10_000;
const MADI_SYNC_JK_PATTERN: u16 = 0b11000_10001;
const MADI_CTRL_J: u8 = 0b11000;
const MADI_CTRL_K: u8 = 0b10001;
const MADI_CTRL_T: u8 = 0b01101;
const MADI_CTRL_R: u8 = 0b00111;
const MADI_CTRL_I: u8 = 0b11111;
const MADI_CTRL_H: u8 = 0b00100;
const PCM24_MIN: i32 = -8_388_608;
const PCM24_MAX: i32 = 8_388_607;
const PCM24_MASK: u32 = 0x00FF_FFFF;
const FNV1A_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const CHANNEL_STATUS_BYTES: usize = 24;

const FOUR_B_FIVE_B_ENCODE: [u8; 16] = [
    0b11110, 0b01001, 0b10100, 0b10101, 0b01010, 0b01011, 0b01110, 0b01111, 0b10010, 0b10011,
    0b10110, 0b10111, 0b11010, 0b11011, 0b11100, 0b11101,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiMedia {
    OpticalMultiMode,
    OpticalSingleMode,
    Coax75OhmBnc,
}

impl MadiMedia {
    pub fn max_cable_length_m(self) -> u32 {
        match self {
            Self::OpticalMultiMode => MADI_MAX_MULTIMODE_METERS,
            Self::OpticalSingleMode => MADI_MAX_SINGLEMODE_METERS,
            Self::Coax75OhmBnc => MADI_MAX_COAX_METERS,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::OpticalMultiMode => "多模光纤",
            Self::OpticalSingleMode => "单模光纤",
            Self::Coax75OhmBnc => "75欧姆BNC同轴",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiSpeedMode {
    SingleSpeed,
    DoubleSpeed,
    QuadSpeed,
}

impl MadiSpeedMode {
    pub fn multiplier(self) -> u8 {
        match self {
            Self::SingleSpeed => 1,
            Self::DoubleSpeed => 2,
            Self::QuadSpeed => 4,
        }
    }

    pub fn logical_channel_count(self, frame_mode: MadiFrameMode) -> usize {
        let base = frame_mode.slot_count();
        base / usize::from(self.multiplier())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiFrameMode {
    Frame64Ch,
    Frame56Ch,
}

impl MadiFrameMode {
    pub fn slot_count(self) -> usize {
        match self {
            Self::Frame64Ch => MADI_CHANNELS_64,
            Self::Frame56Ch => MADI_CHANNELS_56,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiSampleRate {
    Rate44100,
    Rate48000,
    Rate88200,
    Rate96000,
    Rate176400,
    Rate192000,
    Varispeed { nominal_hz: u32, current_hz: u32 },
}

impl MadiSampleRate {
    pub fn effective_hz(self) -> u32 {
        match self {
            Self::Rate44100 => 44_100,
            Self::Rate48000 => 48_000,
            Self::Rate88200 => 88_200,
            Self::Rate96000 => 96_000,
            Self::Rate176400 => 176_400,
            Self::Rate192000 => 192_000,
            Self::Varispeed { current_hz, .. } => current_hz,
        }
    }

    pub fn nominal_hz(self) -> u32 {
        match self {
            Self::Varispeed { nominal_hz, .. } => nominal_hz,
            other => other.effective_hz(),
        }
    }

    pub fn expected_speed_mode(self) -> Option<MadiSpeedMode> {
        match self.nominal_hz() {
            44_100 | 48_000 => Some(MadiSpeedMode::SingleSpeed),
            88_200 | 96_000 => Some(MadiSpeedMode::DoubleSpeed),
            176_400 | 192_000 => Some(MadiSpeedMode::QuadSpeed),
            _ => None,
        }
    }

    pub fn nominal_frame_period_ns(self) -> Option<u64> {
        let hz = u64::from(self.effective_hz());
        if hz == 0 {
            return None;
        }
        Some(1_000_000_000 / hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiSampleFormat {
    Pcm24Bit,
    Pcm20Bit,
    Pcm16Bit,
}

impl MadiSampleFormat {
    pub fn bit_depth(self) -> u8 {
        match self {
            Self::Pcm24Bit => 24,
            Self::Pcm20Bit => 20,
            Self::Pcm16Bit => 16,
        }
    }

    pub fn quantize_pcm24(self, sample: i32) -> i32 {
        match self {
            Self::Pcm24Bit => sample,
            Self::Pcm20Bit => sample & !0x0F,
            Self::Pcm16Bit => sample & !0xFF,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiClockSource {
    Internal,
    WordClockIn,
    MadiInput1,
    MadiInput2,
    AesEbu,
    PtpGrandmaster,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiLinkStatus {
    Unlocked,
    Searching,
    Locking,
    Locked,
    RedundantFailover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiPath {
    Primary,
    Secondary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FailoverDecision {
    KeepCurrent,
    SwitchToSecondary,
    SwitchToPrimary,
    BothDegraded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncHealthGrade {
    Optimal,
    Degraded,
    Critical,
    Offline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FourBFiveBSymbol {
    Data(u8),
    SyncJ,
    SyncK,
    EndT,
    ResetR,
    IdleI,
    HaltH,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MadiSyncError {
    InvalidCableLength {
        media: MadiMedia,
        length_m: u32,
        limit_m: u32,
    },
    UnsupportedSampleRate {
        nominal_hz: u32,
        current_hz: u32,
    },
    SpeedModeMismatch {
        sample_rate_hz: u32,
        speed_mode: MadiSpeedMode,
    },
    InvalidThreshold {
        field: &'static str,
        value: u64,
    },
    InvalidNibble {
        value: u8,
    },
    InvalidFiveBitSymbol {
        symbol: u8,
    },
    OddSymbolCount {
        count: usize,
    },
    SampleOutOfRange {
        sample: i32,
    },
    ParityMismatch {
        slot: u8,
    },
    FrameSlotCountMismatch {
        expected: usize,
        actual: usize,
    },
    InvalidSlotIndex {
        slot: u8,
        limit: usize,
    },
    DuplicateRoutingDestination {
        dst_slot: u8,
    },
    SmuxSlotCountMismatch {
        expected: usize,
        actual: usize,
    },
    TimestampRegression {
        previous_ns: u64,
        current_ns: u64,
    },
    InvalidChannelStatusByteIndex {
        byte_index: usize,
    },
}

impl MadiSyncError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidCableLength {
                media,
                length_m,
                limit_m,
            } => format!(
                "{}线缆长度{}米超过上限{}米",
                media.label_zh(),
                length_m,
                limit_m
            ),
            Self::UnsupportedSampleRate {
                nominal_hz,
                current_hz,
            } => format!(
                "不支持的采样率配置：标称{}Hz，当前{}Hz",
                nominal_hz, current_hz
            ),
            Self::SpeedModeMismatch {
                sample_rate_hz,
                speed_mode,
            } => format!(
                "采样率{}Hz与倍速模式{}x不匹配",
                sample_rate_hz,
                speed_mode.multiplier()
            ),
            Self::InvalidThreshold { field, value } => {
                format!("参数{}的阈值{}无效，必须大于0", field, value)
            }
            Self::InvalidNibble { value } => {
                format!("4B/5B编码输入半字节0x{:X}超出范围0x0..=0xF", value)
            }
            Self::InvalidFiveBitSymbol { symbol } => {
                format!("无效的4B/5B五位符号0b{:05b}", symbol & 0x1F)
            }
            Self::OddSymbolCount { count } => {
                format!("4B/5B数据符号数量{}为奇数，无法还原完整字节", count)
            }
            Self::SampleOutOfRange { sample } => {
                format!(
                    "24位PCM采样值{}超出范围{}..={}",
                    sample, PCM24_MIN, PCM24_MAX
                )
            }
            Self::ParityMismatch { slot } => {
                format!("MADI通道槽位{}偶校验失败", slot)
            }
            Self::FrameSlotCountMismatch { expected, actual } => {
                format!("MADI帧槽位数量不匹配：期望{}，实际{}", expected, actual)
            }
            Self::InvalidSlotIndex { slot, limit } => {
                format!("MADI通道槽位索引{}超出有效上限{}", slot, limit)
            }
            Self::DuplicateRoutingDestination { dst_slot } => {
                format!("通道路由目标槽位{}存在重复映射", dst_slot)
            }
            Self::SmuxSlotCountMismatch { expected, actual } => {
                format!("SMUX逻辑通道数量不匹配：期望{}，实际{}", expected, actual)
            }
            Self::TimestampRegression {
                previous_ns,
                current_ns,
            } => format!(
                "帧同步时间戳回退：上一帧{}纳秒，当前帧{}纳秒",
                previous_ns, current_ns
            ),
            Self::InvalidChannelStatusByteIndex { byte_index } => {
                format!("AES3通道状态字节索引{}超出0..=23", byte_index)
            }
        }
    }
}

impl fmt::Display for MadiSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for MadiSyncError {}

pub fn madi_link_rate_hz() -> u64 {
    MADI_LINK_RATE_HZ
}

pub fn madi_payload_rate_hz() -> u64 {
    MADI_PAYLOAD_RATE_HZ
}

pub fn madi_sync_jk_pattern() -> u16 {
    MADI_SYNC_JK_PATTERN
}

pub fn encode_4b5b_nibble(nibble: u8) -> Result<u8, MadiSyncError> {
    if nibble > 0x0F {
        return Err(MadiSyncError::InvalidNibble { value: nibble });
    }
    Ok(FOUR_B_FIVE_B_ENCODE[usize::from(nibble)])
}

pub fn decode_4b5b_symbol(symbol: u8) -> Result<FourBFiveBSymbol, MadiSyncError> {
    let masked = symbol & 0x1F;
    if symbol > 0x1F {
        return Err(MadiSyncError::InvalidFiveBitSymbol { symbol });
    }
    for (idx, code) in FOUR_B_FIVE_B_ENCODE.iter().enumerate() {
        if *code == masked {
            return Ok(FourBFiveBSymbol::Data(idx as u8));
        }
    }
    match masked {
        MADI_CTRL_J => Ok(FourBFiveBSymbol::SyncJ),
        MADI_CTRL_K => Ok(FourBFiveBSymbol::SyncK),
        MADI_CTRL_T => Ok(FourBFiveBSymbol::EndT),
        MADI_CTRL_R => Ok(FourBFiveBSymbol::ResetR),
        MADI_CTRL_I => Ok(FourBFiveBSymbol::IdleI),
        MADI_CTRL_H => Ok(FourBFiveBSymbol::HaltH),
        _ => Err(MadiSyncError::InvalidFiveBitSymbol { symbol: masked }),
    }
}

pub fn encode_bytes_4b5b(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let hi = (byte >> 4) & 0x0F;
        let lo = byte & 0x0F;
        out.push(FOUR_B_FIVE_B_ENCODE[usize::from(hi)]);
        out.push(FOUR_B_FIVE_B_ENCODE[usize::from(lo)]);
    }
    out
}

pub fn decode_symbols_4b5b(symbols: &[u8]) -> Result<Vec<u8>, MadiSyncError> {
    let mut data_nibbles = Vec::with_capacity(symbols.len());
    for sym in symbols {
        match decode_4b5b_symbol(*sym)? {
            FourBFiveBSymbol::Data(n) => data_nibbles.push(n),
            FourBFiveBSymbol::SyncJ
            | FourBFiveBSymbol::SyncK
            | FourBFiveBSymbol::EndT
            | FourBFiveBSymbol::ResetR
            | FourBFiveBSymbol::IdleI
            | FourBFiveBSymbol::HaltH => {}
        }
    }
    if data_nibbles.len() % 2 != 0 {
        return Err(MadiSyncError::OddSymbolCount {
            count: data_nibbles.len(),
        });
    }
    let mut out = Vec::with_capacity(data_nibbles.len() / 2);
    for pair in data_nibbles.chunks_exact(2) {
        out.push((pair[0] << 4) | pair[1]);
    }
    Ok(out)
}

pub fn nrzi_encode_bits(bits: &[bool], initial_level: bool) -> Vec<bool> {
    let mut level = initial_level;
    let mut out = Vec::with_capacity(bits.len());
    for bit in bits {
        if *bit {
            level = !level;
        }
        out.push(level);
    }
    out
}

pub fn nrzi_decode_bits(levels: &[bool], initial_level: bool) -> Vec<bool> {
    let mut prev = initial_level;
    let mut out = Vec::with_capacity(levels.len());
    for level in levels {
        out.push(*level != prev);
        prev = *level;
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadiSubframe {
    pub start_of_frame: bool,
    pub block_start: bool,
    pub active_channel: bool,
    pub flag_aux: bool,
    pub sample_24bit: i32,
    pub validity: bool,
    pub user_bit: bool,
    pub channel_status: bool,
}

impl MadiSubframe {
    pub fn from_pcm24(
        sample: i32,
        start_of_frame: bool,
        channel_status: bool,
    ) -> Result<Self, MadiSyncError> {
        if !(PCM24_MIN..=PCM24_MAX).contains(&sample) {
            return Err(MadiSyncError::SampleOutOfRange { sample });
        }
        Ok(Self {
            start_of_frame,
            block_start: false,
            active_channel: true,
            flag_aux: false,
            sample_24bit: sample,
            validity: false,
            user_bit: false,
            channel_status,
        })
    }

    pub fn pack_word(self) -> Result<u32, MadiSyncError> {
        if !(PCM24_MIN..=PCM24_MAX).contains(&self.sample_24bit) {
            return Err(MadiSyncError::SampleOutOfRange {
                sample: self.sample_24bit,
            });
        }
        let mut word: u32 = 0;
        if self.start_of_frame {
            word |= 1 << 0;
        }
        if self.block_start {
            word |= 1 << 1;
        }
        if self.active_channel {
            word |= 1 << 2;
        }
        if self.flag_aux {
            word |= 1 << 3;
        }
        let sample_bits = (self.sample_24bit as u32) & PCM24_MASK;
        word |= sample_bits << 4;
        if self.validity {
            word |= 1 << 28;
        }
        if self.user_bit {
            word |= 1 << 29;
        }
        if self.channel_status {
            word |= 1 << 30;
        }
        if word.count_ones() % 2 != 0 {
            word |= 1 << 31;
        }
        Ok(word)
    }

    pub fn unpack_word(word: u32, slot: u8) -> Result<Self, MadiSyncError> {
        if word.count_ones() % 2 != 0 {
            return Err(MadiSyncError::ParityMismatch { slot });
        }
        let raw_sample = (word >> 4) & PCM24_MASK;
        let sample_24bit = if (raw_sample & 0x0080_0000) != 0 {
            (raw_sample | 0xFF00_0000) as i32
        } else {
            raw_sample as i32
        };
        Ok(Self {
            start_of_frame: (word & (1 << 0)) != 0,
            block_start: (word & (1 << 1)) != 0,
            active_channel: (word & (1 << 2)) != 0,
            flag_aux: (word & (1 << 3)) != 0,
            sample_24bit,
            validity: (word & (1 << 28)) != 0,
            user_bit: (word & (1 << 29)) != 0,
            channel_status: (word & (1 << 30)) != 0,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiFrame {
    pub frame_index: u64,
    pub mode: MadiFrameMode,
    pub speed: MadiSpeedMode,
    pub sync_symbol_ok: bool,
    pub subframes: Vec<MadiSubframe>,
}

impl MadiFrame {
    pub fn silence(frame_index: u64, mode: MadiFrameMode, speed: MadiSpeedMode) -> Self {
        let count = mode.slot_count();
        let mut subframes = Vec::with_capacity(count);
        for slot in 0..count {
            subframes.push(MadiSubframe {
                start_of_frame: slot == 0,
                block_start: frame_index % 192 == 0 && slot == 0,
                active_channel: true,
                flag_aux: false,
                sample_24bit: 0,
                validity: false,
                user_bit: false,
                channel_status: false,
            });
        }
        Self {
            frame_index,
            mode,
            speed,
            sync_symbol_ok: true,
            subframes,
        }
    }

    pub fn validate(&self) -> Result<(), MadiSyncError> {
        let expected = self.mode.slot_count();
        if self.subframes.len() != expected {
            return Err(MadiSyncError::FrameSlotCountMismatch {
                expected,
                actual: self.subframes.len(),
            });
        }
        for (idx, sf) in self.subframes.iter().enumerate() {
            if !(PCM24_MIN..=PCM24_MAX).contains(&sf.sample_24bit) {
                return Err(MadiSyncError::SampleOutOfRange {
                    sample: sf.sample_24bit,
                });
            }
            let _ = idx;
        }
        Ok(())
    }

    pub fn pack_words(&self) -> Result<Vec<u32>, MadiSyncError> {
        self.validate()?;
        let mut words = Vec::with_capacity(self.subframes.len());
        for sf in &self.subframes {
            words.push(sf.pack_word()?);
        }
        Ok(words)
    }

    pub fn unpack_words(
        frame_index: u64,
        mode: MadiFrameMode,
        speed: MadiSpeedMode,
        sync_symbol_ok: bool,
        words: &[u32],
    ) -> Result<Self, MadiSyncError> {
        let expected = mode.slot_count();
        if words.len() != expected {
            return Err(MadiSyncError::FrameSlotCountMismatch {
                expected,
                actual: words.len(),
            });
        }
        let mut subframes = Vec::with_capacity(expected);
        for (idx, word) in words.iter().enumerate() {
            subframes.push(MadiSubframe::unpack_word(*word, idx as u8)?);
        }
        Ok(Self {
            frame_index,
            mode,
            speed,
            sync_symbol_ok,
            subframes,
        })
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET;
        hash = fnv1a_u64(hash, self.frame_index);
        hash = fnv1a_u8(hash, self.mode.slot_count() as u8);
        hash = fnv1a_u8(hash, self.speed.multiplier());
        hash = fnv1a_u8(hash, u8::from(self.sync_symbol_ok));
        for sf in &self.subframes {
            hash = fnv1a_u8(hash, u8::from(sf.start_of_frame));
            hash = fnv1a_u8(hash, u8::from(sf.validity));
            hash = fnv1a_u8(hash, u8::from(sf.user_bit));
            hash = fnv1a_u8(hash, u8::from(sf.channel_status));
            hash = fnv1a_u32(hash, sf.sample_24bit as u32);
        }
        hash
    }
}

pub fn encode_smux_frame(
    frame_index: u64,
    mode: MadiFrameMode,
    speed: MadiSpeedMode,
    logical_samples: &[Vec<i32>],
) -> Result<MadiFrame, MadiSyncError> {
    let expected_channels = speed.logical_channel_count(mode);
    if logical_samples.len() != expected_channels {
        return Err(MadiSyncError::SmuxSlotCountMismatch {
            expected: expected_channels,
            actual: logical_samples.len(),
        });
    }
    let mult = usize::from(speed.multiplier());
    let mut subframes = Vec::with_capacity(mode.slot_count());
    for (ch_idx, group) in logical_samples.iter().enumerate() {
        if group.len() != mult {
            return Err(MadiSyncError::SmuxSlotCountMismatch {
                expected: mult,
                actual: group.len(),
            });
        }
        for (phase, sample) in group.iter().enumerate() {
            let is_sof = ch_idx == 0 && phase == 0;
            subframes.push(MadiSubframe::from_pcm24(*sample, is_sof, false)?);
        }
    }
    Ok(MadiFrame {
        frame_index,
        mode,
        speed,
        sync_symbol_ok: true,
        subframes,
    })
}

pub fn decode_smux_frame(frame: &MadiFrame) -> Result<Vec<Vec<i32>>, MadiSyncError> {
    frame.validate()?;
    let mult = usize::from(frame.speed.multiplier());
    let ch_count = frame.speed.logical_channel_count(frame.mode);
    let mut out = Vec::with_capacity(ch_count);
    for ch_idx in 0..ch_count {
        let base = ch_idx * mult;
        let mut group = Vec::with_capacity(mult);
        for phase in 0..mult {
            group.push(frame.subframes[base + phase].sample_24bit);
        }
        out.push(group);
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelStatusBlock {
    bytes: [u8; CHANNEL_STATUS_BYTES],
    bit_cursor: usize,
}

impl ChannelStatusBlock {
    pub fn empty() -> Self {
        Self {
            bytes: [0u8; CHANNEL_STATUS_BYTES],
            bit_cursor: 0,
        }
    }

    pub fn push_bit(&mut self, bit: bool, block_start: bool) {
        if block_start {
            self.bit_cursor = 0;
        }
        if self.bit_cursor < CHANNEL_STATUS_BYTES * 8 {
            let byte_idx = self.bit_cursor / 8;
            let bit_idx = self.bit_cursor % 8;
            if bit {
                self.bytes[byte_idx] |= 1 << bit_idx;
            } else {
                self.bytes[byte_idx] &= !(1 << bit_idx);
            }
            self.bit_cursor += 1;
        }
    }

    pub fn byte(&self, index: usize) -> Result<u8, MadiSyncError> {
        if index >= CHANNEL_STATUS_BYTES {
            return Err(MadiSyncError::InvalidChannelStatusByteIndex { byte_index: index });
        }
        Ok(self.bytes[index])
    }

    pub fn is_complete(&self) -> bool {
        self.bit_cursor >= CHANNEL_STATUS_BYTES * 8
    }

    pub fn is_professional_mode(&self) -> bool {
        (self.bytes[0] & 0x01) != 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiChannelRouter {
    slot_limit: usize,
    routes: BTreeMap<u8, u8>,
    muted_slots: BTreeSet<u8>,
}

impl MadiChannelRouter {
    pub fn identity(mode: MadiFrameMode) -> Self {
        let limit = mode.slot_count();
        let mut routes = BTreeMap::new();
        for slot in 0..limit {
            let s = slot as u8;
            routes.insert(s, s);
        }
        Self {
            slot_limit: limit,
            routes,
            muted_slots: BTreeSet::new(),
        }
    }

    pub fn set_route(&mut self, src_slot: u8, dst_slot: u8) -> Result<(), MadiSyncError> {
        if usize::from(src_slot) >= self.slot_limit {
            return Err(MadiSyncError::InvalidSlotIndex {
                slot: src_slot,
                limit: self.slot_limit,
            });
        }
        if usize::from(dst_slot) >= self.slot_limit {
            return Err(MadiSyncError::InvalidSlotIndex {
                slot: dst_slot,
                limit: self.slot_limit,
            });
        }
        for (existing_src, existing_dst) in &self.routes {
            if *existing_src != src_slot && *existing_dst == dst_slot {
                return Err(MadiSyncError::DuplicateRoutingDestination { dst_slot });
            }
        }
        self.routes.insert(src_slot, dst_slot);
        Ok(())
    }

    pub fn swap_routes(&mut self, slot_a: u8, slot_b: u8) -> Result<(), MadiSyncError> {
        if usize::from(slot_a) >= self.slot_limit {
            return Err(MadiSyncError::InvalidSlotIndex {
                slot: slot_a,
                limit: self.slot_limit,
            });
        }
        if usize::from(slot_b) >= self.slot_limit {
            return Err(MadiSyncError::InvalidSlotIndex {
                slot: slot_b,
                limit: self.slot_limit,
            });
        }
        let dst_a = self.routes.get(&slot_a).copied();
        let dst_b = self.routes.get(&slot_b).copied();
        if let Some(da) = dst_a {
            self.routes.insert(slot_b, da);
        } else {
            self.routes.remove(&slot_b);
        }
        if let Some(db) = dst_b {
            self.routes.insert(slot_a, db);
        } else {
            self.routes.remove(&slot_a);
        }
        Ok(())
    }

    pub fn set_muted(&mut self, slot: u8, muted: bool) -> Result<(), MadiSyncError> {
        if usize::from(slot) >= self.slot_limit {
            return Err(MadiSyncError::InvalidSlotIndex {
                slot,
                limit: self.slot_limit,
            });
        }
        if muted {
            self.muted_slots.insert(slot);
        } else {
            self.muted_slots.remove(&slot);
        }
        Ok(())
    }

    pub fn route_frame(&self, frame: &MadiFrame) -> Result<MadiFrame, MadiSyncError> {
        frame.validate()?;
        if frame.mode.slot_count() != self.slot_limit {
            return Err(MadiSyncError::FrameSlotCountMismatch {
                expected: self.slot_limit,
                actual: frame.mode.slot_count(),
            });
        }
        let mut out_slots = vec![
            MadiSubframe {
                start_of_frame: false,
                block_start: false,
                active_channel: false,
                flag_aux: false,
                sample_24bit: 0,
                validity: true,
                user_bit: false,
                channel_status: false,
            };
            self.slot_limit
        ];
        for (src, dst) in &self.routes {
            let mut sf = frame.subframes[usize::from(*src)];
            if self.muted_slots.contains(src) {
                sf.sample_24bit = 0;
            }
            sf.start_of_frame = *dst == 0;
            out_slots[usize::from(*dst)] = sf;
        }
        Ok(MadiFrame {
            frame_index: frame.frame_index,
            mode: frame.mode,
            speed: frame.speed,
            sync_symbol_ok: frame.sync_symbol_ok,
            subframes: out_slots,
        })
    }

    pub fn active_route_count(&self) -> usize {
        self.routes.len()
    }

    pub fn muted_slot_count(&self) -> usize {
        self.muted_slots.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameSyncConfig {
    pub media: MadiMedia,
    pub sample_rate: MadiSampleRate,
    pub frame_mode: MadiFrameMode,
    pub speed_mode: MadiSpeedMode,
    pub clock_source: MadiClockSource,
    pub sample_format: MadiSampleFormat,
    pub lock_threshold_frames: u32,
    pub unlock_threshold_errors: u32,
    pub max_jitter_ns: u64,
    pub max_drift_ppm: u32,
    pub redundancy_enabled: bool,
    pub cable_length_m: u32,
}

impl FrameSyncConfig {
    pub fn studio_64ch_48k_optical() -> Self {
        Self {
            media: MadiMedia::OpticalMultiMode,
            sample_rate: MadiSampleRate::Rate48000,
            frame_mode: MadiFrameMode::Frame64Ch,
            speed_mode: MadiSpeedMode::SingleSpeed,
            clock_source: MadiClockSource::WordClockIn,
            sample_format: MadiSampleFormat::Pcm24Bit,
            lock_threshold_frames: 8,
            unlock_threshold_errors: 3,
            max_jitter_ns: 250,
            max_drift_ppm: 50,
            redundancy_enabled: true,
            cable_length_m: 150,
        }
    }

    pub fn live_64ch_48k_coax() -> Self {
        Self {
            media: MadiMedia::Coax75OhmBnc,
            sample_rate: MadiSampleRate::Rate48000,
            frame_mode: MadiFrameMode::Frame64Ch,
            speed_mode: MadiSpeedMode::SingleSpeed,
            clock_source: MadiClockSource::MadiInput1,
            sample_format: MadiSampleFormat::Pcm24Bit,
            lock_threshold_frames: 12,
            unlock_threshold_errors: 4,
            max_jitter_ns: 400,
            max_drift_ppm: 100,
            redundancy_enabled: true,
            cable_length_m: 60,
        }
    }
}

pub fn validate_config(cfg: &FrameSyncConfig) -> Result<(), MadiSyncError> {
    let limit = cfg.media.max_cable_length_m();
    if cfg.cable_length_m == 0 || cfg.cable_length_m > limit {
        return Err(MadiSyncError::InvalidCableLength {
            media: cfg.media,
            length_m: cfg.cable_length_m,
            limit_m: limit,
        });
    }
    let expected_speed =
        cfg.sample_rate
            .expected_speed_mode()
            .ok_or(MadiSyncError::UnsupportedSampleRate {
                nominal_hz: cfg.sample_rate.nominal_hz(),
                current_hz: cfg.sample_rate.effective_hz(),
            })?;
    if cfg.sample_rate.effective_hz() == 0 {
        return Err(MadiSyncError::UnsupportedSampleRate {
            nominal_hz: cfg.sample_rate.nominal_hz(),
            current_hz: 0,
        });
    }
    if expected_speed != cfg.speed_mode {
        return Err(MadiSyncError::SpeedModeMismatch {
            sample_rate_hz: cfg.sample_rate.nominal_hz(),
            speed_mode: cfg.speed_mode,
        });
    }
    if cfg.lock_threshold_frames == 0 {
        return Err(MadiSyncError::InvalidThreshold {
            field: "lock_threshold_frames",
            value: 0,
        });
    }
    if cfg.unlock_threshold_errors == 0 {
        return Err(MadiSyncError::InvalidThreshold {
            field: "unlock_threshold_errors",
            value: 0,
        });
    }
    if cfg.max_jitter_ns == 0 {
        return Err(MadiSyncError::InvalidThreshold {
            field: "max_jitter_ns",
            value: 0,
        });
    }
    if cfg.max_drift_ppm == 0 {
        return Err(MadiSyncError::InvalidThreshold {
            field: "max_drift_ppm",
            value: 0,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameSyncReport {
    pub status: MadiLinkStatus,
    pub active_path: MadiPath,
    pub frame_index: u64,
    pub interval_ns: u64,
    pub jitter_ns: u64,
    pub drift_ppm: i64,
    pub sync_valid: bool,
    pub jitter_exceeded: bool,
    pub drift_exceeded: bool,
    pub frame_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiAuditSummary {
    pub status: MadiLinkStatus,
    pub health_grade: SyncHealthGrade,
    pub active_path: MadiPath,
    pub total_frames: u64,
    pub sync_error_frames: u64,
    pub parity_errors: u64,
    pub four_b_five_b_errors: u64,
    pub slip_events: u64,
    pub failover_count: u64,
    pub error_rate_ppm: u32,
    pub peak_jitter_ns: u64,
    pub max_abs_drift_ppm: u64,
    pub session_fingerprint: u64,
    pub diagnostics_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameSyncEngine {
    config: FrameSyncConfig,
    status: MadiLinkStatus,
    active_path: MadiPath,
    last_timestamp_ns: Option<u64>,
    last_frame_index: Option<u64>,
    consecutive_good: u32,
    consecutive_bad: u32,
    total_frames: u64,
    sync_error_frames: u64,
    parity_errors: u64,
    four_b_five_b_errors: u64,
    slip_events: u64,
    failover_count: u64,
    peak_jitter_ns: u64,
    max_abs_drift_ppm: u64,
    session_hash: u64,
}

impl FrameSyncEngine {
    pub fn new(config: FrameSyncConfig) -> Result<Self, MadiSyncError> {
        validate_config(&config)?;
        Ok(Self {
            config,
            status: MadiLinkStatus::Searching,
            active_path: MadiPath::Primary,
            last_timestamp_ns: None,
            last_frame_index: None,
            consecutive_good: 0,
            consecutive_bad: 0,
            total_frames: 0,
            sync_error_frames: 0,
            parity_errors: 0,
            four_b_five_b_errors: 0,
            slip_events: 0,
            failover_count: 0,
            peak_jitter_ns: 0,
            max_abs_drift_ppm: 0,
            session_hash: FNV1A_OFFSET,
        })
    }

    pub fn config(&self) -> &FrameSyncConfig {
        &self.config
    }

    pub fn status(&self) -> MadiLinkStatus {
        self.status
    }

    pub fn active_path(&self) -> MadiPath {
        self.active_path
    }

    pub fn record_parity_error(&mut self) {
        self.parity_errors += 1;
        self.consecutive_bad += 1;
        self.consecutive_good = 0;
        if self.consecutive_bad >= self.config.unlock_threshold_errors {
            self.status = MadiLinkStatus::Unlocked;
        }
    }

    pub fn record_4b5b_error(&mut self) {
        self.four_b_five_b_errors += 1;
        self.consecutive_bad += 1;
        self.consecutive_good = 0;
        if self.consecutive_bad >= self.config.unlock_threshold_errors {
            self.status = MadiLinkStatus::Unlocked;
        }
    }

    pub fn observe_frame(
        &mut self,
        frame: &MadiFrame,
        timestamp_ns: u64,
    ) -> Result<FrameSyncReport, MadiSyncError> {
        frame.validate()?;
        if let Some(prev_ts) = self.last_timestamp_ns
            && timestamp_ns < prev_ts
        {
            return Err(MadiSyncError::TimestampRegression {
                previous_ns: prev_ts,
                current_ns: timestamp_ns,
            });
        }
        let nominal_period = self
            .config
            .sample_rate
            .nominal_frame_period_ns()
            .unwrap_or(1);
        let interval_ns = match self.last_timestamp_ns {
            Some(prev_ts) => timestamp_ns - prev_ts,
            None => nominal_period,
        };
        let jitter_ns = interval_ns.abs_diff(nominal_period);
        let drift_ppm = if self.last_timestamp_ns.is_some() && nominal_period > 0 {
            let delta = i128::from(interval_ns) - i128::from(nominal_period);
            ((delta * 1_000_000) / i128::from(nominal_period)) as i64
        } else {
            0
        };
        if let Some(prev_idx) = self.last_frame_index
            && frame.frame_index != prev_idx + 1
        {
            self.slip_events += 1;
        }
        let mode_ok = frame.mode == self.config.frame_mode;
        let speed_ok = frame.speed == self.config.speed_mode;
        let sof_ok = frame.subframes.first().is_some_and(|sf| sf.start_of_frame);
        let sync_valid = frame.sync_symbol_ok && mode_ok && speed_ok && sof_ok;
        let jitter_exceeded = jitter_ns > self.config.max_jitter_ns;
        let drift_exceeded = drift_ppm.unsigned_abs() > u64::from(self.config.max_drift_ppm);

        self.total_frames += 1;
        if jitter_ns > self.peak_jitter_ns {
            self.peak_jitter_ns = jitter_ns;
        }
        if drift_ppm.unsigned_abs() > self.max_abs_drift_ppm {
            self.max_abs_drift_ppm = drift_ppm.unsigned_abs();
        }

        if sync_valid && !jitter_exceeded && !drift_exceeded {
            self.consecutive_good += 1;
            self.consecutive_bad = 0;
            if self.consecutive_good >= self.config.lock_threshold_frames {
                if self.active_path == MadiPath::Secondary {
                    self.status = MadiLinkStatus::RedundantFailover;
                } else {
                    self.status = MadiLinkStatus::Locked;
                }
            } else if self.status == MadiLinkStatus::Unlocked
                || self.status == MadiLinkStatus::Searching
            {
                self.status = MadiLinkStatus::Locking;
            }
        } else {
            self.sync_error_frames += 1;
            self.consecutive_bad += 1;
            self.consecutive_good = 0;
            if self.consecutive_bad >= self.config.unlock_threshold_errors {
                self.status = MadiLinkStatus::Unlocked;
            }
        }

        let fp = frame.fingerprint();
        self.session_hash = fnv1a_u64(self.session_hash, fp);
        self.session_hash = fnv1a_u64(self.session_hash, timestamp_ns);
        self.last_timestamp_ns = Some(timestamp_ns);
        self.last_frame_index = Some(frame.frame_index);

        Ok(FrameSyncReport {
            status: self.status,
            active_path: self.active_path,
            frame_index: frame.frame_index,
            interval_ns,
            jitter_ns,
            drift_ppm,
            sync_valid,
            jitter_exceeded,
            drift_exceeded,
            frame_fingerprint: fp,
        })
    }

    pub fn evaluate_redundancy_failover(
        &mut self,
        secondary_healthy: bool,
        secondary_error_rate_ppm: u32,
    ) -> FailoverDecision {
        if !self.config.redundancy_enabled {
            return FailoverDecision::KeepCurrent;
        }
        let primary_bad = self.status == MadiLinkStatus::Unlocked
            || self.consecutive_bad >= self.config.unlock_threshold_errors;
        match self.active_path {
            MadiPath::Primary => {
                if primary_bad && secondary_healthy && secondary_error_rate_ppm < 1_000 {
                    self.active_path = MadiPath::Secondary;
                    self.status = MadiLinkStatus::RedundantFailover;
                    self.failover_count += 1;
                    self.consecutive_bad = 0;
                    FailoverDecision::SwitchToSecondary
                } else if primary_bad && !secondary_healthy {
                    FailoverDecision::BothDegraded
                } else {
                    FailoverDecision::KeepCurrent
                }
            }
            MadiPath::Secondary => {
                if !secondary_healthy && !primary_bad {
                    self.active_path = MadiPath::Primary;
                    self.status = MadiLinkStatus::Locking;
                    self.failover_count += 1;
                    FailoverDecision::SwitchToPrimary
                } else if !secondary_healthy && primary_bad {
                    FailoverDecision::BothDegraded
                } else {
                    FailoverDecision::KeepCurrent
                }
            }
        }
    }

    pub fn audit_summary(&self) -> MadiAuditSummary {
        let error_rate_ppm = if self.total_frames == 0 {
            0
        } else {
            let total_err = u128::from(self.sync_error_frames)
                + u128::from(self.parity_errors)
                + u128::from(self.four_b_five_b_errors);
            let ppm = (total_err * 1_000_000) / u128::from(self.total_frames);
            ppm.min(u128::from(u32::MAX)) as u32
        };
        let health_grade = match self.status {
            MadiLinkStatus::Unlocked | MadiLinkStatus::Searching => SyncHealthGrade::Offline,
            MadiLinkStatus::RedundantFailover => SyncHealthGrade::Degraded,
            MadiLinkStatus::Locking => SyncHealthGrade::Degraded,
            MadiLinkStatus::Locked => {
                if error_rate_ppm == 0 && self.slip_events == 0 {
                    SyncHealthGrade::Optimal
                } else if error_rate_ppm < 1_000 {
                    SyncHealthGrade::Degraded
                } else {
                    SyncHealthGrade::Critical
                }
            }
        };
        let mut diagnostics_zh = Vec::new();
        diagnostics_zh.push(format!(
            "介质：{}（{}米），模式：{}通道/{}x倍速",
            self.config.media.label_zh(),
            self.config.cable_length_m,
            self.config.frame_mode.slot_count(),
            self.config.speed_mode.multiplier()
        ));
        if self.slip_events > 0 {
            diagnostics_zh.push(format!("检测到{}次帧序号跳变", self.slip_events));
        }
        if self.parity_errors > 0 {
            diagnostics_zh.push(format!("检测到{}次偶校验错误", self.parity_errors));
        }
        if self.four_b_five_b_errors > 0 {
            diagnostics_zh.push(format!(
                "检测到{}次4B/5B解码错误",
                self.four_b_five_b_errors
            ));
        }
        if self.failover_count > 0 {
            diagnostics_zh.push(format!("已发生{}次冗余链路切换", self.failover_count));
        }
        MadiAuditSummary {
            status: self.status,
            health_grade,
            active_path: self.active_path,
            total_frames: self.total_frames,
            sync_error_frames: self.sync_error_frames,
            parity_errors: self.parity_errors,
            four_b_five_b_errors: self.four_b_five_b_errors,
            slip_events: self.slip_events,
            failover_count: self.failover_count,
            error_rate_ppm,
            peak_jitter_ns: self.peak_jitter_ns,
            max_abs_drift_ppm: self.max_abs_drift_ppm,
            session_fingerprint: self.session_hash,
            diagnostics_zh,
        }
    }
}

fn fnv1a_u8(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV1A_PRIME)
}

fn fnv1a_u32(mut hash: u64, value: u32) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_u8(hash, b);
    }
    hash
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_u8(hash, b);
    }
    hash
}

#[cfg(test)]
mod tests;
