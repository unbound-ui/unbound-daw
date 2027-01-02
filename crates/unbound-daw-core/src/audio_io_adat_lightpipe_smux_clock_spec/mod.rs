use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const ADAT_FRAME_BITS: usize = 256;
const ADAT_FRAME_BYTES: usize = 32;
const ADAT_PHYSICAL_SLOTS: usize = 8;
const ADAT_SAMPLE_MIN: i32 = -8_388_608;
const ADAT_SAMPLE_MAX: i32 = 8_388_607;
const MAX_MIDI_PAYLOAD_BYTES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BaseClockFamily {
    Rate44100,
    Rate48000,
}

impl BaseClockFamily {
    pub fn frame_rate_hz(self) -> u32 {
        match self {
            Self::Rate44100 => 44_100,
            Self::Rate48000 => 48_000,
        }
    }

    pub fn bit_clock_hz(self) -> u32 {
        self.frame_rate_hz() * (ADAT_FRAME_BITS as u32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmuxMode {
    SingleSpeed,
    Smux2,
    Smux4,
}

impl SmuxMode {
    pub fn multiplier(self) -> u8 {
        match self {
            Self::SingleSpeed => 1,
            Self::Smux2 => 2,
            Self::Smux4 => 4,
        }
    }

    pub fn logical_channels(self) -> usize {
        match self {
            Self::SingleSpeed => 8,
            Self::Smux2 => 4,
            Self::Smux4 => 2,
        }
    }

    pub fn samples_per_channel_per_frame(self) -> usize {
        usize::from(self.multiplier())
    }

    pub fn slots_per_logical_channel(self) -> usize {
        usize::from(self.multiplier())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdatSampleRate {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
}

impl AdatSampleRate {
    pub fn from_hz(hz: u32) -> Result<Self, AdatSpecError> {
        match hz {
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            88_200 => Ok(Self::Hz88200),
            96_000 => Ok(Self::Hz96000),
            176_400 => Ok(Self::Hz176400),
            192_000 => Ok(Self::Hz192000),
            other => Err(AdatSpecError::UnsupportedSampleRate(other)),
        }
    }

    pub fn as_hz(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
        }
    }

    pub fn clock_family(self) -> BaseClockFamily {
        match self {
            Self::Hz44100 | Self::Hz88200 | Self::Hz176400 => BaseClockFamily::Rate44100,
            Self::Hz48000 | Self::Hz96000 | Self::Hz192000 => BaseClockFamily::Rate48000,
        }
    }

    pub fn smux_mode(self) -> SmuxMode {
        match self {
            Self::Hz44100 | Self::Hz48000 => SmuxMode::SingleSpeed,
            Self::Hz88200 | Self::Hz96000 => SmuxMode::Smux2,
            Self::Hz176400 | Self::Hz192000 => SmuxMode::Smux4,
        }
    }

    pub fn base_frame_rate_hz(self) -> u32 {
        self.clock_family().frame_rate_hz()
    }

    pub fn bit_clock_hz(self) -> u32 {
        self.clock_family().bit_clock_hz()
    }

    pub fn logical_channels(self) -> usize {
        self.smux_mode().logical_channels()
    }

    pub fn samples_per_channel_per_frame(self) -> usize {
        self.smux_mode().samples_per_channel_per_frame()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmuxPackingOrder {
    AdjacentSlotPair,
    BankInterleaved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SmuxSlotAssignment {
    pub slot_index: u8,
    pub logical_channel: u8,
    pub sub_sample_index: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockSource {
    ToslinkOpticalIn,
    ExternalWordClockBnc,
    SpdifCoaxialFallback,
    InternalCrystal,
}

impl ClockSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ToslinkOpticalIn => "TOSLINK 光纤输入时钟",
            Self::ExternalWordClockBnc => "外部 BNC Word Clock",
            Self::SpdifCoaxialFallback => "S/PDIF 同轴备用时钟",
            Self::InternalCrystal => "内部晶振主时钟",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockLockState {
    LockedPrimary,
    Holdover,
    FallbackWordClock,
    FallbackSpdif,
    FallbackInternal,
    UnlockedMuted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimecodeFrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps30,
}

impl TimecodeFrameRate {
    pub fn max_frames_exclusive(self) -> u8 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps30 => 30,
        }
    }

    pub fn code_bits(self) -> u8 {
        match self {
            Self::Fps24 => 0,
            Self::Fps25 => 1,
            Self::Fps2997Drop => 2,
            Self::Fps30 => 3,
        }
    }

    pub fn from_code_bits(code: u8) -> Result<Self, AdatSpecError> {
        match code {
            0 => Ok(Self::Fps24),
            1 => Ok(Self::Fps25),
            2 => Ok(Self::Fps2997Drop),
            3 => Ok(Self::Fps30),
            other => Err(AdatSpecError::InvalidTimecodeField {
                field: "帧率编码",
                value: other,
                limit: 3,
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdatSpecError {
    UnsupportedSampleRate(u32),
    SampleOutOf24BitRange {
        channel: u8,
        sample_index: usize,
        value: i32,
    },
    InvalidChannelCount {
        actual: usize,
        required: usize,
    },
    MissingLogicalChannel(u8),
    InvalidSamplesPerChannel {
        channel: u8,
        actual: usize,
        required: usize,
    },
    InvalidLogicalChannelIndex {
        channel: u8,
        limit_exclusive: usize,
    },
    InvalidSyncPattern {
        leading_zeros: u8,
        stop_bit: bool,
    },
    InvalidGuardBit {
        bit_index: usize,
    },
    InvalidUserBitsNibble(u8),
    InvalidUserBitsParity {
        frame_index: usize,
    },
    InvalidTimecodeField {
        field: &'static str,
        value: u8,
        limit: u8,
    },
    DropFrameIllegalTimecode {
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    EmptyMidiPayload,
    MidiPayloadTooLong {
        actual: usize,
        limit: usize,
    },
    IncompleteUserBitSequence {
        received: usize,
        required: usize,
    },
    InvalidSerialMidiFraming {
        byte_index: usize,
        reason: &'static str,
    },
    InvalidClockConfig(&'static str),
    InvalidTelemetryValue(&'static str),
    EmptyFallbackOrder,
    DuplicateFallbackSource(ClockSource),
}

impl fmt::Display for AdatSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSampleRate(hz) => {
                write!(f, "不支持的 ADAT 采样率：{} Hz", hz)
            }
            Self::SampleOutOf24BitRange {
                channel,
                sample_index,
                value,
            } => write!(
                f,
                "通道 {} 第 {} 个采样值 {} 超出 24 位有符号整数范围",
                channel, sample_index, value
            ),
            Self::InvalidChannelCount { actual, required } => write!(
                f,
                "逻辑通道数量不匹配：实际 {} 个，当前 S/MUX 模式要求 {} 个",
                actual, required
            ),
            Self::MissingLogicalChannel(ch) => {
                write!(f, "缺少必需的逻辑通道索引：{}", ch)
            }
            Self::InvalidSamplesPerChannel {
                channel,
                actual,
                required,
            } => write!(
                f,
                "通道 {} 每帧采样数不匹配：实际 {} 个，要求 {} 个",
                channel, actual, required
            ),
            Self::InvalidLogicalChannelIndex {
                channel,
                limit_exclusive,
            } => write!(
                f,
                "逻辑通道索引 {} 越界，合法范围为 0..{}",
                channel, limit_exclusive
            ),
            Self::InvalidSyncPattern {
                leading_zeros,
                stop_bit,
            } => write!(
                f,
                "ADAT 帧同步字校验失败：前导零位数 {}，终止位 {}",
                leading_zeros,
                if *stop_bit { "1" } else { "0" }
            ),
            Self::InvalidGuardBit { bit_index } => {
                write!(f, "ADAT 256 位帧保护位错误：第 {} 位必须为 1", bit_index)
            }
            Self::InvalidUserBitsNibble(raw) => {
                write!(f, "用户位半字节值 {} 超出 4 位范围（0..=15）", raw)
            }
            Self::InvalidUserBitsParity { frame_index } => {
                write!(f, "第 {} 帧用户位偶校验失败", frame_index)
            }
            Self::InvalidTimecodeField {
                field,
                value,
                limit,
            } => write!(
                f,
                "时间码字段“{}”数值 {} 超出合法上限 {}",
                field, value, limit
            ),
            Self::DropFrameIllegalTimecode {
                minutes,
                seconds,
                frames,
            } => write!(
                f,
                "29.97 丢帧时间码不允许出现 {:02}:{:02}:{:02} 跳帧点",
                minutes, seconds, frames
            ),
            Self::EmptyMidiPayload => write!(f, "用户位 MIDI 载荷不能为空"),
            Self::MidiPayloadTooLong { actual, limit } => {
                write!(
                    f,
                    "用户位 MIDI 载荷长度 {} 字节超出上限 {} 字节",
                    actual, limit
                )
            }
            Self::IncompleteUserBitSequence { received, required } => write!(
                f,
                "用户位帧序列长度不足：已接收 {} 帧，至少需要 {} 帧",
                received, required
            ),
            Self::InvalidSerialMidiFraming { byte_index, reason } => {
                write!(f, "串行 MIDI 第 {} 字节成帧错误：{}", byte_index, reason)
            }
            Self::InvalidClockConfig(msg) => write!(f, "时钟监督配置无效：{}", msg),
            Self::InvalidTelemetryValue(msg) => write!(f, "时钟遥测数据无效：{}", msg),
            Self::EmptyFallbackOrder => write!(f, "时钟回退优先级列表不能为空"),
            Self::DuplicateFallbackSource(src) => {
                write!(f, "时钟回退列表中存在重复时钟源：{}", src.label_zh())
            }
        }
    }
}

impl Error for AdatSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UserBitsNibble {
    pub timecode_bit: bool,
    pub midi_bit: bool,
    pub smux_indicator_bit: bool,
    pub aux_or_parity_bit: bool,
}

impl UserBitsNibble {
    pub fn from_raw_nibble(raw: u8) -> Result<Self, AdatSpecError> {
        if raw > 0x0F {
            return Err(AdatSpecError::InvalidUserBitsNibble(raw));
        }
        Ok(Self {
            timecode_bit: (raw & 0x01) != 0,
            midi_bit: (raw & 0x02) != 0,
            smux_indicator_bit: (raw & 0x04) != 0,
            aux_or_parity_bit: (raw & 0x08) != 0,
        })
    }

    pub fn to_raw_nibble(self) -> u8 {
        let mut raw = 0u8;
        if self.timecode_bit {
            raw |= 0x01;
        }
        if self.midi_bit {
            raw |= 0x02;
        }
        if self.smux_indicator_bit {
            raw |= 0x04;
        }
        if self.aux_or_parity_bit {
            raw |= 0x08;
        }
        raw
    }

    pub fn with_even_parity(timecode_bit: bool, midi_bit: bool, smux_indicator_bit: bool) -> Self {
        let ones = u8::from(timecode_bit) + u8::from(midi_bit) + u8::from(smux_indicator_bit);
        Self {
            timecode_bit,
            midi_bit,
            smux_indicator_bit,
            aux_or_parity_bit: (ones % 2) != 0,
        }
    }

    pub fn has_valid_even_parity(self) -> bool {
        let ones = u8::from(self.timecode_bit)
            + u8::from(self.midi_bit)
            + u8::from(self.smux_indicator_bit)
            + u8::from(self.aux_or_parity_bit);
        (ones % 2) == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdatLightpipeFrame {
    pub user_bits: UserBitsNibble,
    pub slots: [i32; ADAT_PHYSICAL_SLOTS],
}

fn validate_sample_24bit(
    channel: u8,
    sample_index: usize,
    value: i32,
) -> Result<(), AdatSpecError> {
    if !(ADAT_SAMPLE_MIN..=ADAT_SAMPLE_MAX).contains(&value) {
        return Err(AdatSpecError::SampleOutOf24BitRange {
            channel,
            sample_index,
            value,
        });
    }
    Ok(())
}

fn set_bit(buf: &mut [u8; ADAT_FRAME_BYTES], bit_index: usize, bit: bool) {
    if bit {
        let byte_idx = bit_index / 8;
        let bit_pos = 7 - (bit_index % 8);
        buf[byte_idx] |= 1u8 << bit_pos;
    }
}

fn get_bit(buf: &[u8; ADAT_FRAME_BYTES], bit_index: usize) -> bool {
    let byte_idx = bit_index / 8;
    let bit_pos = 7 - (bit_index % 8);
    ((buf[byte_idx] >> bit_pos) & 1u8) != 0
}

impl AdatLightpipeFrame {
    pub fn new(
        user_bits: UserBitsNibble,
        slots: [i32; ADAT_PHYSICAL_SLOTS],
    ) -> Result<Self, AdatSpecError> {
        for (slot_idx, &sample) in slots.iter().enumerate() {
            validate_sample_24bit(slot_idx as u8, 0, sample)?;
        }
        Ok(Self { user_bits, slots })
    }

    pub fn encode_256bit(&self) -> Result<[u8; ADAT_FRAME_BYTES], AdatSpecError> {
        for (slot_idx, &sample) in self.slots.iter().enumerate() {
            validate_sample_24bit(slot_idx as u8, 0, sample)?;
        }
        let mut out = [0u8; ADAT_FRAME_BYTES];
        set_bit(&mut out, 10, true);
        let raw_user = self.user_bits.to_raw_nibble();
        for bit_offset in 0..4usize {
            let bit = ((raw_user >> bit_offset) & 1u8) != 0;
            set_bit(&mut out, 11 + bit_offset, bit);
        }
        set_bit(&mut out, 15, true);

        for (slot_idx, &sample) in self.slots.iter().enumerate() {
            let sample_u32 = (sample as u32) & 0x00FF_FFFF;
            let slot_base = 16 + slot_idx * 30;
            for nibble_idx in 0..6usize {
                let shift = 20 - nibble_idx * 4;
                let nibble = ((sample_u32 >> shift) & 0x0F) as u8;
                let nibble_base = slot_base + nibble_idx * 5;
                for b in 0..4usize {
                    let bit = ((nibble >> (3 - b)) & 1u8) != 0;
                    set_bit(&mut out, nibble_base + b, bit);
                }
                set_bit(&mut out, nibble_base + 4, true);
            }
        }
        Ok(out)
    }

    pub fn decode_256bit(raw: &[u8; ADAT_FRAME_BYTES]) -> Result<Self, AdatSpecError> {
        let mut leading_zeros = 0u8;
        for idx in 0..10usize {
            if !get_bit(raw, idx) {
                leading_zeros += 1;
            }
        }
        let stop_bit = get_bit(raw, 10);
        if leading_zeros != 10 || !stop_bit {
            return Err(AdatSpecError::InvalidSyncPattern {
                leading_zeros,
                stop_bit,
            });
        }

        let mut user_raw = 0u8;
        for bit_offset in 0..4usize {
            if get_bit(raw, 11 + bit_offset) {
                user_raw |= 1u8 << bit_offset;
            }
        }
        if !get_bit(raw, 15) {
            return Err(AdatSpecError::InvalidGuardBit { bit_index: 15 });
        }
        let user_bits = UserBitsNibble::from_raw_nibble(user_raw)?;

        let mut slots = [0i32; ADAT_PHYSICAL_SLOTS];
        for (slot_idx, slot_out) in slots.iter_mut().enumerate() {
            let slot_base = 16 + slot_idx * 30;
            let mut raw_u32 = 0u32;
            for nibble_idx in 0..6usize {
                let nibble_base = slot_base + nibble_idx * 5;
                let mut nibble = 0u32;
                for b in 0..4usize {
                    nibble <<= 1;
                    if get_bit(raw, nibble_base + b) {
                        nibble |= 1;
                    }
                }
                let guard_idx = nibble_base + 4;
                if !get_bit(raw, guard_idx) {
                    return Err(AdatSpecError::InvalidGuardBit {
                        bit_index: guard_idx,
                    });
                }
                raw_u32 = (raw_u32 << 4) | nibble;
            }
            let signed = if (raw_u32 & 0x0080_0000) != 0 {
                (raw_u32 | 0xFF00_0000) as i32
            } else {
                raw_u32 as i32
            };
            *slot_out = signed;
        }

        Ok(Self { user_bits, slots })
    }

    pub fn encode_nrzi(
        raw: &[u8; ADAT_FRAME_BYTES],
        initial_level: bool,
    ) -> ([u8; ADAT_FRAME_BYTES], bool) {
        let mut nrzi = [0u8; ADAT_FRAME_BYTES];
        let mut level = initial_level;
        for bit_index in 0..ADAT_FRAME_BITS {
            if get_bit(raw, bit_index) {
                level = !level;
            }
            set_bit(&mut nrzi, bit_index, level);
        }
        (nrzi, level)
    }

    pub fn decode_nrzi(
        nrzi: &[u8; ADAT_FRAME_BYTES],
        initial_level: bool,
    ) -> ([u8; ADAT_FRAME_BYTES], bool) {
        let mut raw = [0u8; ADAT_FRAME_BYTES];
        let mut prev_level = initial_level;
        for bit_index in 0..ADAT_FRAME_BITS {
            let cur_level = get_bit(nrzi, bit_index);
            let logical_one = cur_level != prev_level;
            set_bit(&mut raw, bit_index, logical_one);
            prev_level = cur_level;
        }
        (raw, prev_level)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdatSmuxMapper {
    sample_rate: AdatSampleRate,
    packing_order: SmuxPackingOrder,
    muted_logical_channels: BTreeSet<u8>,
}

impl AdatSmuxMapper {
    pub fn new(sample_rate: AdatSampleRate, packing_order: SmuxPackingOrder) -> Self {
        Self {
            sample_rate,
            packing_order,
            muted_logical_channels: BTreeSet::new(),
        }
    }

    pub fn sample_rate(&self) -> AdatSampleRate {
        self.sample_rate
    }

    pub fn packing_order(&self) -> SmuxPackingOrder {
        self.packing_order
    }

    pub fn muted_logical_channels(&self) -> &BTreeSet<u8> {
        &self.muted_logical_channels
    }

    pub fn set_channel_muted(
        &mut self,
        logical_channel: u8,
        muted: bool,
    ) -> Result<(), AdatSpecError> {
        let limit = self.sample_rate.logical_channels();
        if usize::from(logical_channel) >= limit {
            return Err(AdatSpecError::InvalidLogicalChannelIndex {
                channel: logical_channel,
                limit_exclusive: limit,
            });
        }
        if muted {
            self.muted_logical_channels.insert(logical_channel);
        } else {
            self.muted_logical_channels.remove(&logical_channel);
        }
        Ok(())
    }

    pub fn slot_map(&self) -> BTreeMap<u8, SmuxSlotAssignment> {
        let logical_channels = self.sample_rate.logical_channels();
        let samples_per_ch = self.sample_rate.samples_per_channel_per_frame();
        let mut mapping = BTreeMap::new();
        for slot_idx in 0..ADAT_PHYSICAL_SLOTS {
            let (logical_ch, sub_idx) = match self.packing_order {
                SmuxPackingOrder::AdjacentSlotPair => {
                    (slot_idx / samples_per_ch, slot_idx % samples_per_ch)
                }
                SmuxPackingOrder::BankInterleaved => {
                    (slot_idx % logical_channels, slot_idx / logical_channels)
                }
            };
            mapping.insert(
                slot_idx as u8,
                SmuxSlotAssignment {
                    slot_index: slot_idx as u8,
                    logical_channel: logical_ch as u8,
                    sub_sample_index: sub_idx as u8,
                },
            );
        }
        mapping
    }

    pub fn pack_frame(
        &self,
        logical_samples: &BTreeMap<u8, Vec<i32>>,
        user_bits: UserBitsNibble,
    ) -> Result<AdatLightpipeFrame, AdatSpecError> {
        let required_channels = self.sample_rate.logical_channels();
        let required_samples = self.sample_rate.samples_per_channel_per_frame();
        if logical_samples.len() != required_channels {
            return Err(AdatSpecError::InvalidChannelCount {
                actual: logical_samples.len(),
                required: required_channels,
            });
        }
        for ch in 0..required_channels {
            let ch_u8 = ch as u8;
            let samples = match logical_samples.get(&ch_u8) {
                Some(v) => v,
                None => return Err(AdatSpecError::MissingLogicalChannel(ch_u8)),
            };
            if samples.len() != required_samples {
                return Err(AdatSpecError::InvalidSamplesPerChannel {
                    channel: ch_u8,
                    actual: samples.len(),
                    required: required_samples,
                });
            }
            for (idx, &val) in samples.iter().enumerate() {
                validate_sample_24bit(ch_u8, idx, val)?;
            }
        }

        let mapping = self.slot_map();
        let mut slots = [0i32; ADAT_PHYSICAL_SLOTS];
        for (slot_idx, assignment) in mapping {
            if self
                .muted_logical_channels
                .contains(&assignment.logical_channel)
            {
                slots[usize::from(slot_idx)] = 0;
            } else if let Some(samples) = logical_samples.get(&assignment.logical_channel) {
                slots[usize::from(slot_idx)] = samples[usize::from(assignment.sub_sample_index)];
            }
        }

        AdatLightpipeFrame::new(user_bits, slots)
    }

    pub fn unpack_frame(&self, frame: &AdatLightpipeFrame) -> BTreeMap<u8, Vec<i32>> {
        let logical_channels = self.sample_rate.logical_channels();
        let samples_per_ch = self.sample_rate.samples_per_channel_per_frame();
        let mut result = BTreeMap::new();
        for ch in 0..logical_channels {
            result.insert(ch as u8, vec![0i32; samples_per_ch]);
        }
        let mapping = self.slot_map();
        for (slot_idx, assignment) in mapping {
            if let Some(ch_buf) = result.get_mut(&assignment.logical_channel) {
                let sample = if self
                    .muted_logical_channels
                    .contains(&assignment.logical_channel)
                {
                    0
                } else {
                    frame.slots[usize::from(slot_idx)]
                };
                ch_buf[usize::from(assignment.sub_sample_index)] = sample;
            }
        }
        result
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub frame_rate: TimecodeFrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        frame_rate: TimecodeFrameRate,
    ) -> Result<Self, AdatSpecError> {
        if hours >= 24 {
            return Err(AdatSpecError::InvalidTimecodeField {
                field: "小时",
                value: hours,
                limit: 23,
            });
        }
        if minutes >= 60 {
            return Err(AdatSpecError::InvalidTimecodeField {
                field: "分钟",
                value: minutes,
                limit: 59,
            });
        }
        if seconds >= 60 {
            return Err(AdatSpecError::InvalidTimecodeField {
                field: "秒",
                value: seconds,
                limit: 59,
            });
        }
        let max_frames = frame_rate.max_frames_exclusive();
        if frames >= max_frames {
            return Err(AdatSpecError::InvalidTimecodeField {
                field: "帧",
                value: frames,
                limit: max_frames - 1,
            });
        }
        if frame_rate == TimecodeFrameRate::Fps2997Drop
            && seconds == 0
            && (minutes % 10) != 0
            && frames < 2
        {
            return Err(AdatSpecError::DropFrameIllegalTimecode {
                minutes,
                seconds,
                frames,
            });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            frame_rate,
        })
    }

    pub fn encode_quarter_frame_user_bits(&self) -> Result<[UserBitsNibble; 8], AdatSpecError> {
        let raw_nibbles = [
            self.frames & 0x0F,
            (self.frames >> 4) & 0x01,
            self.seconds & 0x0F,
            (self.seconds >> 4) & 0x03,
            self.minutes & 0x0F,
            (self.minutes >> 4) & 0x03,
            self.hours & 0x0F,
            ((self.frame_rate.code_bits() & 0x03) << 1) | ((self.hours >> 4) & 0x01),
        ];
        let mut out = [UserBitsNibble::default(); 8];
        for (idx, &raw) in raw_nibbles.iter().enumerate() {
            out[idx] = UserBitsNibble::from_raw_nibble(raw)?;
        }
        Ok(out)
    }

    pub fn decode_quarter_frame_user_bits(
        nibbles: &[UserBitsNibble],
    ) -> Result<Self, AdatSpecError> {
        if nibbles.len() < 8 {
            return Err(AdatSpecError::IncompleteUserBitSequence {
                received: nibbles.len(),
                required: 8,
            });
        }
        let n0 = nibbles[0].to_raw_nibble();
        let n1 = nibbles[1].to_raw_nibble();
        let n2 = nibbles[2].to_raw_nibble();
        let n3 = nibbles[3].to_raw_nibble();
        let n4 = nibbles[4].to_raw_nibble();
        let n5 = nibbles[5].to_raw_nibble();
        let n6 = nibbles[6].to_raw_nibble();
        let n7 = nibbles[7].to_raw_nibble();

        let frames = (n0 & 0x0F) | ((n1 & 0x01) << 4);
        let seconds = (n2 & 0x0F) | ((n3 & 0x03) << 4);
        let minutes = (n4 & 0x0F) | ((n5 & 0x03) << 4);
        let hours = (n6 & 0x0F) | ((n7 & 0x01) << 4);
        let rate_code = (n7 >> 1) & 0x03;
        let frame_rate = TimecodeFrameRate::from_code_bits(rate_code)?;

        Self::new(hours, minutes, seconds, frames, frame_rate)
    }
}

pub fn encode_midi_and_timecode_serial_user_bits(
    midi_bytes: &[u8],
    timecode_bits: &[bool],
    smux_mode: SmuxMode,
) -> Result<Vec<UserBitsNibble>, AdatSpecError> {
    if midi_bytes.is_empty() {
        return Err(AdatSpecError::EmptyMidiPayload);
    }
    if midi_bytes.len() > MAX_MIDI_PAYLOAD_BYTES {
        return Err(AdatSpecError::MidiPayloadTooLong {
            actual: midi_bytes.len(),
            limit: MAX_MIDI_PAYLOAD_BYTES,
        });
    }
    let smux_flag = smux_mode != SmuxMode::SingleSpeed;
    let total_frames = midi_bytes.len() * 10;
    let mut out = Vec::with_capacity(total_frames);
    let mut frame_cursor = 0usize;

    for &byte in midi_bytes {
        let tc_start = matches!(timecode_bits.get(frame_cursor), Some(&true));
        out.push(UserBitsNibble::with_even_parity(tc_start, false, smux_flag));
        frame_cursor += 1;

        for bit_idx in 0..8usize {
            let tc_bit = matches!(timecode_bits.get(frame_cursor), Some(&true));
            let midi_bit = ((byte >> bit_idx) & 1u8) != 0;
            out.push(UserBitsNibble::with_even_parity(
                tc_bit, midi_bit, smux_flag,
            ));
            frame_cursor += 1;
        }

        let tc_stop = matches!(timecode_bits.get(frame_cursor), Some(&true));
        out.push(UserBitsNibble::with_even_parity(tc_stop, true, smux_flag));
        frame_cursor += 1;
    }

    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedUserBitsStream {
    pub midi_bytes: Vec<u8>,
    pub timecode_bits: Vec<bool>,
    pub smux_flagged_frames: usize,
}

pub fn decode_midi_and_timecode_serial_user_bits(
    frames: &[UserBitsNibble],
    verify_parity: bool,
) -> Result<DecodedUserBitsStream, AdatSpecError> {
    if frames.is_empty() || !frames.len().is_multiple_of(10) {
        return Err(AdatSpecError::IncompleteUserBitSequence {
            received: frames.len(),
            required: ((frames.len() / 10) + 1) * 10,
        });
    }
    let byte_count = frames.len() / 10;
    if byte_count > MAX_MIDI_PAYLOAD_BYTES {
        return Err(AdatSpecError::MidiPayloadTooLong {
            actual: byte_count,
            limit: MAX_MIDI_PAYLOAD_BYTES,
        });
    }

    let mut midi_bytes = Vec::with_capacity(byte_count);
    let mut timecode_bits = Vec::with_capacity(frames.len());
    let mut smux_flagged_frames = 0usize;

    for (idx, nibble) in frames.iter().enumerate() {
        if verify_parity && !nibble.has_valid_even_parity() {
            return Err(AdatSpecError::InvalidUserBitsParity { frame_index: idx });
        }
        timecode_bits.push(nibble.timecode_bit);
        if nibble.smux_indicator_bit {
            smux_flagged_frames += 1;
        }
    }

    for byte_idx in 0..byte_count {
        let base = byte_idx * 10;
        if frames[base].midi_bit {
            return Err(AdatSpecError::InvalidSerialMidiFraming {
                byte_index: byte_idx,
                reason: "起始位必须为 0",
            });
        }
        let mut value = 0u8;
        for bit_idx in 0..8usize {
            if frames[base + 1 + bit_idx].midi_bit {
                value |= 1u8 << bit_idx;
            }
        }
        if !frames[base + 9].midi_bit {
            return Err(AdatSpecError::InvalidSerialMidiFraming {
                byte_index: byte_idx,
                reason: "停止位必须为 1",
            });
        }
        midi_bytes.push(value);
    }

    Ok(DecodedUserBitsStream {
        midi_bytes,
        timecode_bits,
        smux_flagged_frames,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpticalSignalTelemetry {
    pub signal_present: bool,
    pub sync_valid: bool,
    pub guard_bit_errors: u32,
    pub measured_frame_rate_hz: f64,
    pub jitter_ns: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WordClockTelemetry {
    pub bnc_present: bool,
    pub termination_75_ohm_ok: bool,
    pub measured_rate_hz: f64,
    pub jitter_ns: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockSupervisorConfig {
    pub nominal_sample_rate: AdatSampleRate,
    pub ppm_tolerance: f64,
    pub max_jitter_ns: f64,
    pub unlock_bad_frame_threshold: u32,
    pub relock_good_frame_threshold: u32,
    pub fallback_order: Vec<ClockSource>,
    pub mute_frames_on_switch: u32,
    pub auto_relock_primary: bool,
}

impl ClockSupervisorConfig {
    pub fn validate(&self) -> Result<(), AdatSpecError> {
        if !self.ppm_tolerance.is_finite()
            || self.ppm_tolerance <= 0.0
            || self.ppm_tolerance > 5_000.0
        {
            return Err(AdatSpecError::InvalidClockConfig(
                "PPM 容差必须为有限正数且不超过 5000",
            ));
        }
        if !self.max_jitter_ns.is_finite() || self.max_jitter_ns <= 0.0 {
            return Err(AdatSpecError::InvalidClockConfig(
                "最大允许抖动必须为有限正数",
            ));
        }
        if self.unlock_bad_frame_threshold == 0 {
            return Err(AdatSpecError::InvalidClockConfig("失锁坏帧阈值不能为 0"));
        }
        if self.relock_good_frame_threshold == 0 {
            return Err(AdatSpecError::InvalidClockConfig("重锁好帧阈值不能为 0"));
        }
        if self.fallback_order.is_empty() {
            return Err(AdatSpecError::EmptyFallbackOrder);
        }
        let mut seen = BTreeSet::new();
        for &src in &self.fallback_order {
            if !seen.insert(src) {
                return Err(AdatSpecError::DuplicateFallbackSource(src));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockTransitionEvent {
    pub frame_index: u64,
    pub from_source: ClockSource,
    pub to_source: ClockSource,
    pub new_state: ClockLockState,
    pub recommended_mute_frames: u32,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockEvaluationSnapshot {
    pub active_source: ClockSource,
    pub lock_state: ClockLockState,
    pub optical_ppm_error: Option<f64>,
    pub word_clock_ppm_error: Option<f64>,
    pub recommended_mute_frames: u32,
    pub transition: Option<ClockTransitionEvent>,
    pub diagnostic: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdatClockSupervisor {
    config: ClockSupervisorConfig,
    active_source: ClockSource,
    lock_state: ClockLockState,
    frame_counter: u64,
    consecutive_bad_optical_frames: u32,
    consecutive_good_optical_frames: u32,
    source_switch_counts: BTreeMap<ClockSource, u32>,
    observed_fault_codes: BTreeSet<String>,
    history: Vec<ClockTransitionEvent>,
}

fn compute_ppm_error(measured_hz: f64, nominal_hz: f64) -> f64 {
    ((measured_hz - nominal_hz) / nominal_hz) * 1_000_000.0
}

impl AdatClockSupervisor {
    pub fn new(config: ClockSupervisorConfig) -> Result<Self, AdatSpecError> {
        config.validate()?;
        let initial_source = config.fallback_order[0];
        let initial_state = match initial_source {
            ClockSource::ToslinkOpticalIn => ClockLockState::LockedPrimary,
            ClockSource::ExternalWordClockBnc => ClockLockState::FallbackWordClock,
            ClockSource::SpdifCoaxialFallback => ClockLockState::FallbackSpdif,
            ClockSource::InternalCrystal => ClockLockState::FallbackInternal,
        };
        Ok(Self {
            config,
            active_source: initial_source,
            lock_state: initial_state,
            frame_counter: 0,
            consecutive_bad_optical_frames: 0,
            consecutive_good_optical_frames: 0,
            source_switch_counts: BTreeMap::new(),
            observed_fault_codes: BTreeSet::new(),
            history: Vec::new(),
        })
    }

    pub fn active_source(&self) -> ClockSource {
        self.active_source
    }

    pub fn lock_state(&self) -> ClockLockState {
        self.lock_state
    }

    pub fn source_switch_counts(&self) -> &BTreeMap<ClockSource, u32> {
        &self.source_switch_counts
    }

    pub fn observed_fault_codes(&self) -> &BTreeSet<String> {
        &self.observed_fault_codes
    }

    pub fn history(&self) -> &[ClockTransitionEvent] {
        &self.history
    }

    fn is_word_clock_healthy(&self, wc: &WordClockTelemetry) -> (bool, Option<f64>) {
        if !wc.bnc_present || !wc.termination_75_ohm_ok {
            return (false, None);
        }
        let base_nominal = f64::from(self.config.nominal_sample_rate.base_frame_rate_hz());
        let full_nominal = f64::from(self.config.nominal_sample_rate.as_hz());
        let ppm_base = compute_ppm_error(wc.measured_rate_hz, base_nominal);
        let ppm_full = compute_ppm_error(wc.measured_rate_hz, full_nominal);
        let best_ppm = if ppm_base.abs() <= ppm_full.abs() {
            ppm_base
        } else {
            ppm_full
        };
        let healthy = best_ppm.abs() <= self.config.ppm_tolerance
            && wc.jitter_ns <= self.config.max_jitter_ns;
        (healthy, Some(best_ppm))
    }

    fn select_fallback_source(&self, wc_healthy: bool) -> (ClockSource, ClockLockState) {
        for &candidate in &self.config.fallback_order {
            match candidate {
                ClockSource::ToslinkOpticalIn => {}
                ClockSource::ExternalWordClockBnc => {
                    if wc_healthy {
                        return (
                            ClockSource::ExternalWordClockBnc,
                            ClockLockState::FallbackWordClock,
                        );
                    }
                }
                ClockSource::SpdifCoaxialFallback => {
                    return (
                        ClockSource::SpdifCoaxialFallback,
                        ClockLockState::FallbackSpdif,
                    );
                }
                ClockSource::InternalCrystal => {
                    return (
                        ClockSource::InternalCrystal,
                        ClockLockState::FallbackInternal,
                    );
                }
            }
        }
        (ClockSource::InternalCrystal, ClockLockState::UnlockedMuted)
    }

    pub fn evaluate_frame(
        &mut self,
        optical: &OpticalSignalTelemetry,
        word_clock: &WordClockTelemetry,
    ) -> Result<ClockEvaluationSnapshot, AdatSpecError> {
        if !optical.measured_frame_rate_hz.is_finite() || optical.measured_frame_rate_hz < 0.0 {
            return Err(AdatSpecError::InvalidTelemetryValue(
                "光纤实测帧率必须为非负有限数",
            ));
        }
        if !optical.jitter_ns.is_finite() || optical.jitter_ns < 0.0 {
            return Err(AdatSpecError::InvalidTelemetryValue(
                "光纤实测抖动必须为非负有限数",
            ));
        }
        if !word_clock.measured_rate_hz.is_finite() || word_clock.measured_rate_hz < 0.0 {
            return Err(AdatSpecError::InvalidTelemetryValue(
                "Word Clock 实测频率必须为非负有限数",
            ));
        }
        if !word_clock.jitter_ns.is_finite() || word_clock.jitter_ns < 0.0 {
            return Err(AdatSpecError::InvalidTelemetryValue(
                "Word Clock 实测抖动必须为非负有限数",
            ));
        }

        self.frame_counter += 1;
        let base_nominal = f64::from(self.config.nominal_sample_rate.base_frame_rate_hz());
        let optical_ppm = if optical.signal_present && optical.measured_frame_rate_hz > 0.0 {
            Some(compute_ppm_error(
                optical.measured_frame_rate_hz,
                base_nominal,
            ))
        } else {
            None
        };

        let mut optical_faults = Vec::new();
        if !optical.signal_present {
            optical_faults.push("TOSLINK_无光信号");
        }
        if !optical.sync_valid {
            optical_faults.push("TOSLINK_同步字失锁");
        }
        if optical.guard_bit_errors > 0 {
            optical_faults.push("TOSLINK_保护位误码");
        }
        if let Some(ppm) = optical_ppm
            && ppm.abs() > self.config.ppm_tolerance
        {
            optical_faults.push("TOSLINK_频偏超限");
        }
        if optical.jitter_ns > self.config.max_jitter_ns {
            optical_faults.push("TOSLINK_抖动超限");
        }

        for &code in &optical_faults {
            self.observed_fault_codes.insert(code.to_string());
        }

        let optical_healthy = optical_faults.is_empty();
        if optical_healthy {
            self.consecutive_good_optical_frames =
                self.consecutive_good_optical_frames.saturating_add(1);
            self.consecutive_bad_optical_frames = 0;
        } else {
            self.consecutive_bad_optical_frames =
                self.consecutive_bad_optical_frames.saturating_add(1);
            self.consecutive_good_optical_frames = 0;
        }

        let (wc_healthy, wc_ppm) = self.is_word_clock_healthy(word_clock);
        if !word_clock.bnc_present {
            self.observed_fault_codes
                .insert("WORDCLOCK_未接入".to_string());
        } else if !word_clock.termination_75_ohm_ok {
            self.observed_fault_codes
                .insert("WORDCLOCK_75欧终端异常".to_string());
        }

        let mut transition = None;
        let mut recommended_mute_frames = 0u32;
        let diagnostic;

        if !optical_healthy {
            if self.active_source == ClockSource::ToslinkOpticalIn {
                if self.consecutive_bad_optical_frames >= self.config.unlock_bad_frame_threshold {
                    let (target_source, target_state) = self.select_fallback_source(wc_healthy);
                    let prev_source = self.active_source;
                    self.active_source = target_source;
                    self.lock_state = target_state;
                    recommended_mute_frames = self.config.mute_frames_on_switch;
                    let counter = self.source_switch_counts.entry(target_source).or_insert(0);
                    *counter = counter.saturating_add(1);
                    let reason = format!(
                        "TOSLINK 连续 {} 帧异常（{}），已回退至{}",
                        self.consecutive_bad_optical_frames,
                        optical_faults.join("、"),
                        target_source.label_zh()
                    );
                    let event = ClockTransitionEvent {
                        frame_index: self.frame_counter,
                        from_source: prev_source,
                        to_source: target_source,
                        new_state: target_state,
                        recommended_mute_frames,
                        reason: reason.clone(),
                    };
                    self.history.push(event.clone());
                    transition = Some(event);
                    diagnostic = reason;
                } else {
                    self.lock_state = ClockLockState::Holdover;
                    diagnostic = format!(
                        "TOSLINK 瞬态异常（{}，{}/{} 帧），处于时钟保持阶段",
                        optical_faults.join("、"),
                        self.consecutive_bad_optical_frames,
                        self.config.unlock_bad_frame_threshold
                    );
                }
            } else if self.active_source == ClockSource::ExternalWordClockBnc && !wc_healthy {
                let (target_source, target_state) = self.select_fallback_source(false);
                let prev_source = self.active_source;
                self.active_source = target_source;
                self.lock_state = target_state;
                recommended_mute_frames = self.config.mute_frames_on_switch;
                let counter = self.source_switch_counts.entry(target_source).or_insert(0);
                *counter = counter.saturating_add(1);
                let reason = format!(
                    "外部 Word Clock 失效，二级回退至{}",
                    target_source.label_zh()
                );
                let event = ClockTransitionEvent {
                    frame_index: self.frame_counter,
                    from_source: prev_source,
                    to_source: target_source,
                    new_state: target_state,
                    recommended_mute_frames,
                    reason: reason.clone(),
                };
                self.history.push(event.clone());
                transition = Some(event);
                diagnostic = reason;
            } else {
                diagnostic = format!(
                    "当前由{}维持同步，TOSLINK 仍处于失锁状态",
                    self.active_source.label_zh()
                );
            }
        } else if self.active_source != ClockSource::ToslinkOpticalIn
            && self.config.auto_relock_primary
            && self
                .config
                .fallback_order
                .contains(&ClockSource::ToslinkOpticalIn)
            && self.consecutive_good_optical_frames >= self.config.relock_good_frame_threshold
        {
            let prev_source = self.active_source;
            self.active_source = ClockSource::ToslinkOpticalIn;
            self.lock_state = ClockLockState::LockedPrimary;
            recommended_mute_frames = self.config.mute_frames_on_switch;
            let counter = self
                .source_switch_counts
                .entry(ClockSource::ToslinkOpticalIn)
                .or_insert(0);
            *counter = counter.saturating_add(1);
            let reason = format!(
                "TOSLINK 连续 {} 帧稳定恢复，已自动重锁为主时钟",
                self.consecutive_good_optical_frames
            );
            let event = ClockTransitionEvent {
                frame_index: self.frame_counter,
                from_source: prev_source,
                to_source: ClockSource::ToslinkOpticalIn,
                new_state: ClockLockState::LockedPrimary,
                recommended_mute_frames,
                reason: reason.clone(),
            };
            self.history.push(event.clone());
            transition = Some(event);
            diagnostic = reason;
        } else {
            if self.active_source == ClockSource::ToslinkOpticalIn {
                self.lock_state = ClockLockState::LockedPrimary;
            }
            diagnostic = format!(
                "时钟稳定锁定于{}（{} Hz）",
                self.active_source.label_zh(),
                self.config.nominal_sample_rate.as_hz()
            );
        }

        Ok(ClockEvaluationSnapshot {
            active_source: self.active_source,
            lock_state: self.lock_state,
            optical_ppm_error: optical_ppm,
            word_clock_ppm_error: wc_ppm,
            recommended_mute_frames,
            transition,
            diagnostic,
        })
    }
}

#[cfg(test)]
mod tests;
