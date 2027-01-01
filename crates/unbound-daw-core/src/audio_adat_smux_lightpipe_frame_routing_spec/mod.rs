use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FRAME_BITS: usize = 256;
const FRAME_BYTES: usize = 32;
const SYNC_ZERO_BITS: usize = 10;
const START_BIT_INDEX: usize = 10;
const USER_BITS_START: usize = 11;
const USER_BITS_LEN: usize = 4;
const USER_STUFF_BIT_INDEX: usize = 15;
const AUDIO_DATA_START: usize = 16;
const PHYSICAL_CHANNELS: usize = 8;
const BITS_PER_SAMPLE_24: usize = 24;
const NIBBLE_BITS: usize = 4;
const NIBBLES_PER_SAMPLE: usize = 6;
const BITS_PER_ENCODED_CHANNEL: usize = 30;
const SAMPLE_24BIT_MIN: i32 = -8_388_608;
const SAMPLE_24BIT_MAX: i32 = 8_388_607;
const MAX_PORTS: u8 = 16;
const LOCK_CONSECUTIVE_FRAMES: u64 = 4;
const MAX_NRZI_SAME_RUN: usize = 14;

pub fn frame_bits_len() -> usize {
    FRAME_BITS
}

pub fn frame_bytes_len() -> usize {
    FRAME_BYTES
}

pub fn physical_channel_count() -> usize {
    PHYSICAL_CHANNELS
}

pub fn min_sample_24bit() -> i32 {
    SAMPLE_24BIT_MIN
}

pub fn max_sample_24bit() -> i32 {
    SAMPLE_24BIT_MAX
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleRate {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
}

impl SampleRate {
    pub fn from_hz(hz: u32) -> Result<Self, AdatError> {
        match hz {
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            88_200 => Ok(Self::Hz88200),
            96_000 => Ok(Self::Hz96000),
            176_400 => Ok(Self::Hz176400),
            192_000 => Ok(Self::Hz192000),
            _ => Err(AdatError::InvalidSampleRate(hz)),
        }
    }

    pub fn to_hz(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
        }
    }

    pub fn base_rate_hz(self) -> u32 {
        match self {
            Self::Hz44100 | Self::Hz88200 | Self::Hz176400 => 44_100,
            Self::Hz48000 | Self::Hz96000 | Self::Hz192000 => 48_000,
        }
    }

    pub fn expected_smux_mode(self) -> SmuxMode {
        match self {
            Self::Hz44100 | Self::Hz48000 => SmuxMode::Single,
            Self::Hz88200 | Self::Hz96000 => SmuxMode::Smux2,
            Self::Hz176400 | Self::Hz192000 => SmuxMode::Smux4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmuxMode {
    Single,
    Smux2,
    Smux4,
}

impl SmuxMode {
    pub fn from_rate(rate: SampleRate) -> Self {
        rate.expected_smux_mode()
    }

    pub fn multiplier(self) -> u8 {
        match self {
            Self::Single => 1,
            Self::Smux2 => 2,
            Self::Smux4 => 4,
        }
    }

    pub fn logical_channels_per_port(self) -> u8 {
        match self {
            Self::Single => 8,
            Self::Smux2 => 4,
            Self::Smux4 => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Single => "单倍速(1x)",
            Self::Smux2 => "S/MUX-2(2x)",
            Self::Smux4 => "S/MUX-4(4x)",
        }
    }

    pub fn validate_rate(self, rate: SampleRate) -> Result<(), AdatError> {
        if rate.expected_smux_mode() == self {
            Ok(())
        } else {
            Err(AdatError::SmuxRateMismatch {
                sample_rate_hz: rate.to_hz(),
                mode: self,
            })
        }
    }

    pub fn slots_for_logical_channel(self, logical_channel: u8) -> Result<Vec<u8>, AdatError> {
        let max_ch = self.logical_channels_per_port();
        if logical_channel >= max_ch {
            return Err(AdatError::InvalidLogicalChannel {
                channel: logical_channel,
                max_channels: max_ch,
                mode: self,
            });
        }
        let mult = self.multiplier();
        let base = logical_channel * mult;
        let mut slots = Vec::with_capacity(usize::from(mult));
        let mut offset = 0u8;
        while offset < mult {
            slots.push(base + offset);
            offset += 1;
        }
        Ok(slots)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdatError {
    InvalidSampleRate(u32),
    SmuxRateMismatch {
        sample_rate_hz: u32,
        mode: SmuxMode,
    },
    SampleOutOfRange24Bit {
        channel: usize,
        value: i32,
    },
    InvalidUserBits(u8),
    InvalidFrameSync {
        observed: u16,
    },
    InvalidStartBit {
        bit_index: usize,
    },
    StuffBitViolation {
        bit_index: usize,
        channel: usize,
        nibble_index: usize,
    },
    UserStuffBitViolation {
        bit_index: usize,
    },
    NrziRunLengthViolation {
        bit_index: usize,
        run_length: usize,
        max_allowed: usize,
    },
    InvalidLogicalChannel {
        channel: u8,
        max_channels: u8,
        mode: SmuxMode,
    },
    InvalidPhysicalSlot {
        slot: u8,
        max_slots: u8,
    },
    InvalidPortIndex {
        port: u8,
        max_ports: u8,
    },
    PortCountOutOfRange {
        count: u8,
    },
    SmuxPhaseOutOfRange {
        phase: u8,
        mode: SmuxMode,
    },
    SmuxPhaseDrift {
        logical_channel: u8,
        expected_phase: u8,
        observed_phase: u8,
    },
    RouteEndpointConflict {
        direction: RouteDirection,
        port: u8,
        slot: u8,
        existing_bus: u16,
        requested_bus: u16,
    },
    RouteBusConflict {
        direction: RouteDirection,
        bus: u16,
        existing_port: u8,
        existing_slot: u8,
        requested_port: u8,
        requested_slot: u8,
    },
    RouteNotFound {
        direction: RouteDirection,
        bus: u16,
    },
    BusRangeOverflow {
        start_bus: u16,
        channel_count: u16,
    },
}

impl fmt::Display for AdatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(hz) => {
                write!(
                    f,
                    "不支持的采样率：{hz} Hz，仅支持 44.1/48/88.2/96/176.4/192 kHz"
                )
            }
            Self::SmuxRateMismatch {
                sample_rate_hz,
                mode,
            } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 与复用模式 {} 不匹配",
                    mode.label_zh()
                )
            }
            Self::SampleOutOfRange24Bit { channel, value } => {
                write!(
                    f,
                    "通道 {channel} 的采样值 {value} 超出有符号 24-bit 范围 [{SAMPLE_24BIT_MIN}, {SAMPLE_24BIT_MAX}]"
                )
            }
            Self::InvalidUserBits(raw) => {
                write!(f, "用户位数值 0x{raw:02X} 非法，有效范围为 0x00..=0x0F")
            }
            Self::InvalidFrameSync { observed } => {
                write!(
                    f,
                    "ADAT 帧同步字损坏：期望 10-bit 全零(0x000)，实测 0x{observed:03X}"
                )
            }
            Self::InvalidStartBit { bit_index } => {
                write!(f, "ADAT 起始位错误：位置 {bit_index} 期望为 1，实测为 0")
            }
            Self::StuffBitViolation {
                bit_index,
                channel,
                nibble_index,
            } => {
                write!(
                    f,
                    "填充位违规：通道 {channel} 第 {nibble_index} 组半字节后的填充位(位 {bit_index})期望为 1，实测为 0"
                )
            }
            Self::UserStuffBitViolation { bit_index } => {
                write!(f, "用户位填充位违规：位 {bit_index} 期望为 1，实测为 0")
            }
            Self::NrziRunLengthViolation {
                bit_index,
                run_length,
                max_allowed,
            } => {
                write!(
                    f,
                    "NRZI 游程长度超限：位置 {bit_index} 连续相同电平长度 {run_length} 超过上限 {max_allowed}"
                )
            }
            Self::InvalidLogicalChannel {
                channel,
                max_channels,
                mode,
            } => {
                write!(
                    f,
                    "模式 {} 下逻辑通道索引 {channel} 越界，有效范围为 0..{max_channels}",
                    mode.label_zh()
                )
            }
            Self::InvalidPhysicalSlot { slot, max_slots } => {
                write!(f, "物理光纤时隙索引 {slot} 越界，有效范围为 0..{max_slots}")
            }
            Self::InvalidPortIndex { port, max_ports } => {
                write!(f, "光纤端口索引 {port} 越界，有效范围为 0..{max_ports}")
            }
            Self::PortCountOutOfRange { count } => {
                write!(f, "光纤端口数量 {count} 非法，有效范围为 1..={MAX_PORTS}")
            }
            Self::SmuxPhaseOutOfRange { phase, mode } => {
                write!(
                    f,
                    "模式 {} 下 S/MUX 相位 {phase} 非法，有效范围为 0..{}",
                    mode.label_zh(),
                    mode.multiplier()
                )
            }
            Self::SmuxPhaseDrift {
                logical_channel,
                expected_phase,
                observed_phase,
            } => {
                write!(
                    f,
                    "逻辑通道 {logical_channel} 检测到 S/MUX 相位漂移：期望 {expected_phase}，实测 {observed_phase}"
                )
            }
            Self::RouteEndpointConflict {
                direction,
                port,
                slot,
                existing_bus,
                requested_bus,
            } => {
                write!(
                    f,
                    "{}路由端口冲突：端口 {port} 时隙 {slot} 已绑定逻辑总线 {existing_bus}，无法重复分配给 {requested_bus}",
                    direction.label_zh()
                )
            }
            Self::RouteBusConflict {
                direction,
                bus,
                existing_port,
                existing_slot,
                requested_port,
                requested_slot,
            } => {
                write!(
                    f,
                    "{}路由总线冲突：逻辑总线 {bus} 已绑定端口 {existing_port} 时隙 {existing_slot}，无法改绑至端口 {requested_port} 时隙 {requested_slot}",
                    direction.label_zh()
                )
            }
            Self::RouteNotFound { direction, bus } => {
                write!(f, "未找到{}逻辑总线 {bus} 的路由映射", direction.label_zh())
            }
            Self::BusRangeOverflow {
                start_bus,
                channel_count,
            } => {
                write!(
                    f,
                    "逻辑总线起始编号 {start_bus} 叠加 {channel_count} 路通道后发生溢出"
                )
            }
        }
    }
}

impl Error for AdatError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UserBits {
    pub timecode_flag: bool,
    pub reserved: bool,
    pub midi_status: bool,
    pub varispeed_sync: bool,
}

impl UserBits {
    pub fn from_raw(raw: u8) -> Result<Self, AdatError> {
        if raw > 0x0F {
            return Err(AdatError::InvalidUserBits(raw));
        }
        Ok(Self {
            timecode_flag: (raw & 0x01) != 0,
            reserved: (raw & 0x02) != 0,
            midi_status: (raw & 0x04) != 0,
            varispeed_sync: (raw & 0x08) != 0,
        })
    }

    pub fn to_raw(self) -> u8 {
        let mut raw = 0u8;
        if self.timecode_flag {
            raw |= 0x01;
        }
        if self.reserved {
            raw |= 0x02;
        }
        if self.midi_status {
            raw |= 0x04;
        }
        if self.varispeed_sync {
            raw |= 0x08;
        }
        raw
    }

    pub fn to_bits(self) -> [bool; USER_BITS_LEN] {
        [
            self.timecode_flag,
            self.reserved,
            self.midi_status,
            self.varispeed_sync,
        ]
    }

    pub fn from_bits(bits: [bool; USER_BITS_LEN]) -> Self {
        Self {
            timecode_flag: bits[0],
            reserved: bits[1],
            midi_status: bits[2],
            varispeed_sync: bits[3],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdatFrame {
    pub user_bits: UserBits,
    pub samples: [i32; PHYSICAL_CHANNELS],
}

impl AdatFrame {
    pub fn new(user_bits: UserBits, samples: [i32; PHYSICAL_CHANNELS]) -> Result<Self, AdatError> {
        for (channel, &value) in samples.iter().enumerate() {
            validate_sample_24bit(channel, value)?;
        }
        Ok(Self { user_bits, samples })
    }

    pub fn encode_bits(&self) -> Result<[bool; FRAME_BITS], AdatError> {
        let mut bits = [false; FRAME_BITS];
        bits[START_BIT_INDEX] = true;

        let u_bits = self.user_bits.to_bits();
        let mut idx = 0usize;
        while idx < USER_BITS_LEN {
            bits[USER_BITS_START + idx] = u_bits[idx];
            idx += 1;
        }
        bits[USER_STUFF_BIT_INDEX] = true;

        for (channel, &sample) in self.samples.iter().enumerate() {
            validate_sample_24bit(channel, sample)?;
            let raw_u24 = (sample as u32) & 0x00FF_FFFF;
            let ch_base = AUDIO_DATA_START + channel * BITS_PER_ENCODED_CHANNEL;
            let mut nibble = 0usize;
            while nibble < NIBBLES_PER_SAMPLE {
                let nibble_base = ch_base + nibble * (NIBBLE_BITS + 1);
                let mut bit_in_nibble = 0usize;
                while bit_in_nibble < NIBBLE_BITS {
                    let data_bit_pos = nibble * NIBBLE_BITS + bit_in_nibble;
                    let shift = BITS_PER_SAMPLE_24 - 1 - data_bit_pos;
                    bits[nibble_base + bit_in_nibble] = ((raw_u24 >> shift) & 1) != 0;
                    bit_in_nibble += 1;
                }
                bits[nibble_base + NIBBLE_BITS] = true;
                nibble += 1;
            }
        }

        Ok(bits)
    }

    pub fn decode_bits(bits: &[bool; FRAME_BITS]) -> Result<Self, AdatError> {
        let mut observed_sync = 0u16;
        let mut sync_idx = 0usize;
        while sync_idx < SYNC_ZERO_BITS {
            if bits[sync_idx] {
                observed_sync |= 1u16 << (SYNC_ZERO_BITS - 1 - sync_idx);
            }
            sync_idx += 1;
        }
        if observed_sync != 0 {
            return Err(AdatError::InvalidFrameSync {
                observed: observed_sync,
            });
        }
        if !bits[START_BIT_INDEX] {
            return Err(AdatError::InvalidStartBit {
                bit_index: START_BIT_INDEX,
            });
        }

        let u_bits = [
            bits[USER_BITS_START],
            bits[USER_BITS_START + 1],
            bits[USER_BITS_START + 2],
            bits[USER_BITS_START + 3],
        ];
        if !bits[USER_STUFF_BIT_INDEX] {
            return Err(AdatError::UserStuffBitViolation {
                bit_index: USER_STUFF_BIT_INDEX,
            });
        }

        let mut samples = [0i32; PHYSICAL_CHANNELS];
        let mut channel = 0usize;
        while channel < PHYSICAL_CHANNELS {
            let ch_base = AUDIO_DATA_START + channel * BITS_PER_ENCODED_CHANNEL;
            let mut raw_u24 = 0u32;
            let mut nibble = 0usize;
            while nibble < NIBBLES_PER_SAMPLE {
                let nibble_base = ch_base + nibble * (NIBBLE_BITS + 1);
                let mut bit_in_nibble = 0usize;
                while bit_in_nibble < NIBBLE_BITS {
                    let data_bit_pos = nibble * NIBBLE_BITS + bit_in_nibble;
                    let shift = BITS_PER_SAMPLE_24 - 1 - data_bit_pos;
                    if bits[nibble_base + bit_in_nibble] {
                        raw_u24 |= 1u32 << shift;
                    }
                    bit_in_nibble += 1;
                }
                let stuff_idx = nibble_base + NIBBLE_BITS;
                if !bits[stuff_idx] {
                    return Err(AdatError::StuffBitViolation {
                        bit_index: stuff_idx,
                        channel,
                        nibble_index: nibble,
                    });
                }
                nibble += 1;
            }
            samples[channel] = sign_extend_24bit(raw_u24);
            channel += 1;
        }

        Ok(Self {
            user_bits: UserBits::from_bits(u_bits),
            samples,
        })
    }

    pub fn encode_bytes(&self) -> Result<[u8; FRAME_BYTES], AdatError> {
        let bits = self.encode_bits()?;
        let mut bytes = [0u8; FRAME_BYTES];
        let mut i = 0usize;
        while i < FRAME_BITS {
            if bits[i] {
                bytes[i / 8] |= 1u8 << (7 - (i % 8));
            }
            i += 1;
        }
        Ok(bytes)
    }

    pub fn decode_bytes(bytes: &[u8; FRAME_BYTES]) -> Result<Self, AdatError> {
        let mut bits = [false; FRAME_BITS];
        let mut i = 0usize;
        while i < FRAME_BITS {
            bits[i] = ((bytes[i / 8] >> (7 - (i % 8))) & 1) != 0;
            i += 1;
        }
        Self::decode_bits(&bits)
    }

    pub fn encode_nrzi(&self, initial_level: bool) -> Result<[bool; FRAME_BITS], AdatError> {
        let bits = self.encode_bits()?;
        Ok(nrzi_encode(&bits, initial_level))
    }

    pub fn decode_nrzi(
        encoded: &[bool; FRAME_BITS],
        initial_level: bool,
    ) -> Result<Self, AdatError> {
        verify_nrzi_integrity(encoded, MAX_NRZI_SAME_RUN)?;
        let bits = nrzi_decode(encoded, initial_level);
        Self::decode_bits(&bits)
    }
}

pub fn validate_sample_24bit(channel: usize, value: i32) -> Result<(), AdatError> {
    if !(SAMPLE_24BIT_MIN..=SAMPLE_24BIT_MAX).contains(&value) {
        return Err(AdatError::SampleOutOfRange24Bit { channel, value });
    }
    Ok(())
}

fn sign_extend_24bit(raw_u24: u32) -> i32 {
    if (raw_u24 & 0x0080_0000) != 0 {
        (raw_u24 | 0xFF00_0000) as i32
    } else {
        (raw_u24 & 0x007F_FFFF) as i32
    }
}

pub fn nrzi_encode(bits: &[bool; FRAME_BITS], initial_level: bool) -> [bool; FRAME_BITS] {
    let mut out = [false; FRAME_BITS];
    let mut level = initial_level;
    let mut i = 0usize;
    while i < FRAME_BITS {
        if bits[i] {
            level = !level;
        }
        out[i] = level;
        i += 1;
    }
    out
}

pub fn nrzi_decode(encoded: &[bool; FRAME_BITS], initial_level: bool) -> [bool; FRAME_BITS] {
    let mut out = [false; FRAME_BITS];
    let mut prev = initial_level;
    let mut i = 0usize;
    while i < FRAME_BITS {
        out[i] = encoded[i] != prev;
        prev = encoded[i];
        i += 1;
    }
    out
}

pub fn verify_nrzi_integrity(
    encoded: &[bool; FRAME_BITS],
    max_same_run: usize,
) -> Result<usize, AdatError> {
    let mut longest = 1usize;
    let mut current = 1usize;
    let mut i = 1usize;
    while i < FRAME_BITS {
        if encoded[i] == encoded[i - 1] {
            current += 1;
            if current > max_same_run {
                return Err(AdatError::NrziRunLengthViolation {
                    bit_index: i,
                    run_length: current,
                    max_allowed: max_same_run,
                });
            }
            if current > longest {
                longest = current;
            }
        } else {
            current = 1;
        }
        i += 1;
    }
    Ok(longest)
}

pub fn pack_single_frame(
    rate: SampleRate,
    user_bits: UserBits,
    samples: &[i32; 8],
) -> Result<AdatFrame, AdatError> {
    SmuxMode::Single.validate_rate(rate)?;
    AdatFrame::new(user_bits, *samples)
}

pub fn unpack_single_frame(rate: SampleRate, frame: &AdatFrame) -> Result<[i32; 8], AdatError> {
    SmuxMode::Single.validate_rate(rate)?;
    for (channel, &value) in frame.samples.iter().enumerate() {
        validate_sample_24bit(channel, value)?;
    }
    Ok(frame.samples)
}

pub fn pack_smux2_frame(
    rate: SampleRate,
    user_bits: UserBits,
    even_samples: &[i32; 4],
    odd_samples: &[i32; 4],
) -> Result<AdatFrame, AdatError> {
    SmuxMode::Smux2.validate_rate(rate)?;
    let mut physical = [0i32; PHYSICAL_CHANNELS];
    let mut k = 0usize;
    while k < 4 {
        validate_sample_24bit(k * 2, even_samples[k])?;
        validate_sample_24bit(k * 2 + 1, odd_samples[k])?;
        physical[k * 2] = even_samples[k];
        physical[k * 2 + 1] = odd_samples[k];
        k += 1;
    }
    AdatFrame::new(user_bits, physical)
}

pub fn unpack_smux2_frame(
    rate: SampleRate,
    frame: &AdatFrame,
) -> Result<([i32; 4], [i32; 4]), AdatError> {
    SmuxMode::Smux2.validate_rate(rate)?;
    let mut even_samples = [0i32; 4];
    let mut odd_samples = [0i32; 4];
    let mut k = 0usize;
    while k < 4 {
        validate_sample_24bit(k * 2, frame.samples[k * 2])?;
        validate_sample_24bit(k * 2 + 1, frame.samples[k * 2 + 1])?;
        even_samples[k] = frame.samples[k * 2];
        odd_samples[k] = frame.samples[k * 2 + 1];
        k += 1;
    }
    Ok((even_samples, odd_samples))
}

pub fn pack_smux4_frame(
    rate: SampleRate,
    user_bits: UserBits,
    quads: &[[i32; 4]; 2],
) -> Result<AdatFrame, AdatError> {
    SmuxMode::Smux4.validate_rate(rate)?;
    let mut physical = [0i32; PHYSICAL_CHANNELS];
    let mut k = 0usize;
    while k < 2 {
        let mut s = 0usize;
        while s < 4 {
            let slot = k * 4 + s;
            validate_sample_24bit(slot, quads[k][s])?;
            physical[slot] = quads[k][s];
            s += 1;
        }
        k += 1;
    }
    AdatFrame::new(user_bits, physical)
}

pub fn unpack_smux4_frame(rate: SampleRate, frame: &AdatFrame) -> Result<[[i32; 4]; 2], AdatError> {
    SmuxMode::Smux4.validate_rate(rate)?;
    let mut quads = [[0i32; 4]; 2];
    let mut k = 0usize;
    while k < 2 {
        let mut s = 0usize;
        while s < 4 {
            let slot = k * 4 + s;
            validate_sample_24bit(slot, frame.samples[slot])?;
            quads[k][s] = frame.samples[slot];
            s += 1;
        }
        k += 1;
    }
    Ok(quads)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmuxPhaseReport {
    pub mode: SmuxMode,
    pub expected_phase: u8,
    pub observed_phase: u8,
    pub drift_slots: u8,
    pub aligned: bool,
}

pub fn detect_smux_phase_drift(
    mode: SmuxMode,
    expected_phase: u8,
    observed_phase: u8,
) -> Result<SmuxPhaseReport, AdatError> {
    let mult = mode.multiplier();
    if expected_phase >= mult {
        return Err(AdatError::SmuxPhaseOutOfRange {
            phase: expected_phase,
            mode,
        });
    }
    if observed_phase >= mult {
        return Err(AdatError::SmuxPhaseOutOfRange {
            phase: observed_phase,
            mode,
        });
    }
    let drift_slots = (observed_phase + mult - expected_phase) % mult;
    Ok(SmuxPhaseReport {
        mode,
        expected_phase,
        observed_phase,
        drift_slots,
        aligned: drift_slots == 0,
    })
}

pub fn validate_smux_phase(
    mode: SmuxMode,
    logical_channel: u8,
    expected_phase: u8,
    observed_phase: u8,
) -> Result<(), AdatError> {
    let max_ch = mode.logical_channels_per_port();
    if logical_channel >= max_ch {
        return Err(AdatError::InvalidLogicalChannel {
            channel: logical_channel,
            max_channels: max_ch,
            mode,
        });
    }
    let report = detect_smux_phase_drift(mode, expected_phase, observed_phase)?;
    if !report.aligned {
        return Err(AdatError::SmuxPhaseDrift {
            logical_channel,
            expected_phase,
            observed_phase,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RouteDirection {
    Input,
    Output,
}

impl RouteDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PhysicalEndpoint {
    pub port: u8,
    pub slot: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouteEntry {
    pub direction: RouteDirection,
    pub endpoint: PhysicalEndpoint,
    pub logical_bus: u16,
    pub logical_channel: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateSwitchPlan {
    pub from_rate: SampleRate,
    pub to_rate: SampleRate,
    pub from_mode: SmuxMode,
    pub to_mode: SmuxMode,
    pub capacity_before: u16,
    pub capacity_after: u16,
    pub preserved_input_buses: BTreeSet<u16>,
    pub dropped_input_buses: BTreeSet<u16>,
    pub preserved_output_buses: BTreeSet<u16>,
    pub dropped_output_buses: BTreeSet<u16>,
    pub remapped_inputs: Vec<RouteEntry>,
    pub remapped_outputs: Vec<RouteEntry>,
}

#[derive(Debug, Clone)]
pub struct AdatRoutingMatrix {
    port_count: u8,
    sample_rate: SampleRate,
    smux_mode: SmuxMode,
    input_routes: BTreeMap<u16, RouteEntry>,
    output_routes: BTreeMap<u16, RouteEntry>,
    input_endpoints: BTreeMap<PhysicalEndpoint, u16>,
    output_endpoints: BTreeMap<PhysicalEndpoint, u16>,
}

impl AdatRoutingMatrix {
    pub fn new(port_count: u8, sample_rate: SampleRate) -> Result<Self, AdatError> {
        if port_count == 0 || port_count > MAX_PORTS {
            return Err(AdatError::PortCountOutOfRange { count: port_count });
        }
        Ok(Self {
            port_count,
            sample_rate,
            smux_mode: SmuxMode::from_rate(sample_rate),
            input_routes: BTreeMap::new(),
            output_routes: BTreeMap::new(),
            input_endpoints: BTreeMap::new(),
            output_endpoints: BTreeMap::new(),
        })
    }

    pub fn port_count(&self) -> u8 {
        self.port_count
    }

    pub fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    pub fn smux_mode(&self) -> SmuxMode {
        self.smux_mode
    }

    pub fn total_logical_channels(&self) -> u16 {
        u16::from(self.port_count) * u16::from(self.smux_mode.logical_channels_per_port())
    }

    pub fn assign_route(
        &mut self,
        direction: RouteDirection,
        port: u8,
        slot: u8,
        logical_bus: u16,
    ) -> Result<RouteEntry, AdatError> {
        if port >= self.port_count {
            return Err(AdatError::InvalidPortIndex {
                port,
                max_ports: self.port_count,
            });
        }
        let max_slots = PHYSICAL_CHANNELS as u8;
        if slot >= max_slots {
            return Err(AdatError::InvalidPhysicalSlot { slot, max_slots });
        }
        let mult = self.smux_mode.multiplier();
        if slot % mult != 0 {
            return Err(AdatError::InvalidPhysicalSlot { slot, max_slots });
        }
        let endpoint = PhysicalEndpoint { port, slot };
        let logical_channel = slot / mult;

        let (routes, endpoints) = match direction {
            RouteDirection::Input => (&mut self.input_routes, &mut self.input_endpoints),
            RouteDirection::Output => (&mut self.output_routes, &mut self.output_endpoints),
        };

        if let Some(&existing_bus) = endpoints.get(&endpoint)
            && existing_bus != logical_bus
        {
            return Err(AdatError::RouteEndpointConflict {
                direction,
                port,
                slot,
                existing_bus,
                requested_bus: logical_bus,
            });
        }

        if let Some(existing) = routes.get(&logical_bus)
            && existing.endpoint != endpoint
        {
            return Err(AdatError::RouteBusConflict {
                direction,
                bus: logical_bus,
                existing_port: existing.endpoint.port,
                existing_slot: existing.endpoint.slot,
                requested_port: port,
                requested_slot: slot,
            });
        }

        let entry = RouteEntry {
            direction,
            endpoint,
            logical_bus,
            logical_channel,
        };
        routes.insert(logical_bus, entry);
        endpoints.insert(endpoint, logical_bus);
        Ok(entry)
    }

    pub fn remove_route(
        &mut self,
        direction: RouteDirection,
        logical_bus: u16,
    ) -> Result<RouteEntry, AdatError> {
        let (routes, endpoints) = match direction {
            RouteDirection::Input => (&mut self.input_routes, &mut self.input_endpoints),
            RouteDirection::Output => (&mut self.output_routes, &mut self.output_endpoints),
        };
        let Some(removed) = routes.remove(&logical_bus) else {
            return Err(AdatError::RouteNotFound {
                direction,
                bus: logical_bus,
            });
        };
        endpoints.remove(&removed.endpoint);
        Ok(removed)
    }

    pub fn auto_map_linear(
        &mut self,
        direction: RouteDirection,
        start_bus: u16,
    ) -> Result<Vec<RouteEntry>, AdatError> {
        let total = self.total_logical_channels();
        if start_bus.checked_add(total).is_none() {
            return Err(AdatError::BusRangeOverflow {
                start_bus,
                channel_count: total,
            });
        }
        match direction {
            RouteDirection::Input => {
                self.input_routes.clear();
                self.input_endpoints.clear();
            }
            RouteDirection::Output => {
                self.output_routes.clear();
                self.output_endpoints.clear();
            }
        }
        let per_port = self.smux_mode.logical_channels_per_port();
        let mult = self.smux_mode.multiplier();
        let mut created = Vec::with_capacity(usize::from(total));
        let mut bus = start_bus;
        let mut port = 0u8;
        while port < self.port_count {
            let mut ch = 0u8;
            while ch < per_port {
                let slot = ch * mult;
                let entry = self.assign_route(direction, port, slot, bus)?;
                created.push(entry);
                bus += 1;
                ch += 1;
            }
            port += 1;
        }
        Ok(created)
    }

    pub fn routes(&self, direction: RouteDirection) -> Vec<RouteEntry> {
        match direction {
            RouteDirection::Input => self.input_routes.values().copied().collect(),
            RouteDirection::Output => self.output_routes.values().copied().collect(),
        }
    }

    pub fn plan_sample_rate_switch(&self, target_rate: SampleRate) -> RateSwitchPlan {
        let to_mode = SmuxMode::from_rate(target_rate);
        let capacity_before = self.total_logical_channels();
        let capacity_after =
            u16::from(self.port_count) * u16::from(to_mode.logical_channels_per_port());

        let (preserved_input_buses, dropped_input_buses, remapped_inputs) =
            plan_direction_remap(&self.input_routes, RouteDirection::Input, to_mode);
        let (preserved_output_buses, dropped_output_buses, remapped_outputs) =
            plan_direction_remap(&self.output_routes, RouteDirection::Output, to_mode);

        RateSwitchPlan {
            from_rate: self.sample_rate,
            to_rate: target_rate,
            from_mode: self.smux_mode,
            to_mode,
            capacity_before,
            capacity_after,
            preserved_input_buses,
            dropped_input_buses,
            preserved_output_buses,
            dropped_output_buses,
            remapped_inputs,
            remapped_outputs,
        }
    }

    pub fn apply_sample_rate_switch(&mut self, target_rate: SampleRate) -> RateSwitchPlan {
        let plan = self.plan_sample_rate_switch(target_rate);
        self.sample_rate = plan.to_rate;
        self.smux_mode = plan.to_mode;

        self.input_routes.clear();
        self.input_endpoints.clear();
        for entry in &plan.remapped_inputs {
            self.input_routes.insert(entry.logical_bus, *entry);
            self.input_endpoints
                .insert(entry.endpoint, entry.logical_bus);
        }

        self.output_routes.clear();
        self.output_endpoints.clear();
        for entry in &plan.remapped_outputs {
            self.output_routes.insert(entry.logical_bus, *entry);
            self.output_endpoints
                .insert(entry.endpoint, entry.logical_bus);
        }

        plan
    }
}

fn plan_direction_remap(
    existing: &BTreeMap<u16, RouteEntry>,
    direction: RouteDirection,
    target_mode: SmuxMode,
) -> (BTreeSet<u16>, BTreeSet<u16>, Vec<RouteEntry>) {
    let target_per_port = target_mode.logical_channels_per_port();
    let target_mult = target_mode.multiplier();
    let mut preserved = BTreeSet::new();
    let mut dropped = BTreeSet::new();
    let mut remapped = Vec::new();
    let mut occupied = BTreeSet::new();

    for (&bus, entry) in existing {
        if entry.logical_channel < target_per_port {
            let new_slot = entry.logical_channel * target_mult;
            let new_endpoint = PhysicalEndpoint {
                port: entry.endpoint.port,
                slot: new_slot,
            };
            if occupied.insert(new_endpoint) {
                preserved.insert(bus);
                remapped.push(RouteEntry {
                    direction,
                    endpoint: new_endpoint,
                    logical_bus: bus,
                    logical_channel: entry.logical_channel,
                });
            } else {
                dropped.insert(bus);
            }
        } else {
            dropped.insert(bus);
        }
    }

    (preserved, dropped, remapped)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortSyncState {
    NoLight,
    SyncUnlocked,
    Locked,
    SmuxMismatch,
}

impl PortSyncState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NoLight => "无光信号",
            Self::SyncUnlocked => "失锁",
            Self::Locked => "已锁定",
            Self::SmuxMismatch => "S/MUX 不匹配",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameErrorKind {
    SyncError,
    StartBitError,
    StuffBitError,
    NrziError,
    PhaseDrift,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PortErrorCounters {
    pub sync_errors: u64,
    pub start_bit_errors: u64,
    pub stuff_bit_errors: u64,
    pub nrzi_errors: u64,
    pub phase_drift_events: u64,
}

impl PortErrorCounters {
    pub fn total(self) -> u64 {
        self.sync_errors
            + self.start_bit_errors
            + self.stuff_bit_errors
            + self.nrzi_errors
            + self.phase_drift_events
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortHealthSnapshot {
    pub port: u8,
    pub state: PortSyncState,
    pub expected_mode: SmuxMode,
    pub detected_mode: Option<SmuxMode>,
    pub sample_offset: i32,
    pub frames_processed: u64,
    pub counters: PortErrorCounters,
}

#[derive(Debug, Clone)]
pub struct AdatPortMonitor {
    port: u8,
    state: PortSyncState,
    expected_mode: SmuxMode,
    detected_mode: Option<SmuxMode>,
    sample_offset: i32,
    frames_processed: u64,
    consecutive_good_frames: u64,
    counters: PortErrorCounters,
}

impl AdatPortMonitor {
    pub fn new(port: u8, expected_mode: SmuxMode) -> Self {
        Self {
            port,
            state: PortSyncState::NoLight,
            expected_mode,
            detected_mode: None,
            sample_offset: 0,
            frames_processed: 0,
            consecutive_good_frames: 0,
            counters: PortErrorCounters::default(),
        }
    }

    pub fn on_signal_lost(&mut self) {
        self.state = PortSyncState::NoLight;
        self.detected_mode = None;
        self.consecutive_good_frames = 0;
    }

    pub fn on_signal_detected(&mut self) {
        if self.state == PortSyncState::NoLight {
            self.state = PortSyncState::SyncUnlocked;
            self.consecutive_good_frames = 0;
        }
    }

    pub fn set_sample_offset(&mut self, offset: i32) {
        self.sample_offset = offset;
    }

    pub fn update_expected_mode(&mut self, mode: SmuxMode) {
        self.expected_mode = mode;
        if let Some(detected) = self.detected_mode
            && self.state != PortSyncState::NoLight
        {
            if detected != mode {
                self.state = PortSyncState::SmuxMismatch;
                self.consecutive_good_frames = 0;
            } else if self.state == PortSyncState::SmuxMismatch {
                self.state = PortSyncState::SyncUnlocked;
                self.consecutive_good_frames = 0;
            }
        }
    }

    pub fn on_frame_result(
        &mut self,
        ok: bool,
        detected_mode: SmuxMode,
        error_kind: Option<FrameErrorKind>,
    ) {
        self.frames_processed += 1;
        self.detected_mode = Some(detected_mode);

        if !ok {
            self.consecutive_good_frames = 0;
            if self.state == PortSyncState::Locked || self.state == PortSyncState::NoLight {
                self.state = PortSyncState::SyncUnlocked;
            }
            if let Some(kind) = error_kind {
                match kind {
                    FrameErrorKind::SyncError => self.counters.sync_errors += 1,
                    FrameErrorKind::StartBitError => self.counters.start_bit_errors += 1,
                    FrameErrorKind::StuffBitError => self.counters.stuff_bit_errors += 1,
                    FrameErrorKind::NrziError => self.counters.nrzi_errors += 1,
                    FrameErrorKind::PhaseDrift => self.counters.phase_drift_events += 1,
                }
            }
            return;
        }

        if detected_mode != self.expected_mode {
            self.state = PortSyncState::SmuxMismatch;
            self.consecutive_good_frames = 0;
            return;
        }

        self.consecutive_good_frames += 1;
        if self.consecutive_good_frames >= LOCK_CONSECUTIVE_FRAMES {
            self.state = PortSyncState::Locked;
        } else {
            self.state = PortSyncState::SyncUnlocked;
        }
    }

    pub fn snapshot(&self) -> PortHealthSnapshot {
        PortHealthSnapshot {
            port: self.port,
            state: self.state,
            expected_mode: self.expected_mode,
            detected_mode: self.detected_mode,
            sample_offset: self.sample_offset,
            frames_processed: self.frames_processed,
            counters: self.counters,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkAuditReport {
    pub total_ports: usize,
    pub locked_ports: usize,
    pub unlocked_ports: usize,
    pub no_light_ports: usize,
    pub mismatch_ports: usize,
    pub max_sample_offset_delta: i64,
    pub total_errors: u64,
    pub healthy: bool,
    pub port_snapshots: Vec<PortHealthSnapshot>,
    pub summary_zh: String,
}

pub fn audit_links(monitors: &[AdatPortMonitor]) -> LinkAuditReport {
    let mut locked_ports = 0usize;
    let mut unlocked_ports = 0usize;
    let mut no_light_ports = 0usize;
    let mut mismatch_ports = 0usize;
    let mut total_errors = 0u64;
    let mut min_offset: Option<i64> = None;
    let mut max_offset: Option<i64> = None;
    let mut port_snapshots = Vec::with_capacity(monitors.len());

    for monitor in monitors {
        let snap = monitor.snapshot();
        match snap.state {
            PortSyncState::Locked => locked_ports += 1,
            PortSyncState::SyncUnlocked => unlocked_ports += 1,
            PortSyncState::NoLight => no_light_ports += 1,
            PortSyncState::SmuxMismatch => mismatch_ports += 1,
        }
        total_errors += snap.counters.total();
        let off = i64::from(snap.sample_offset);
        min_offset = Some(match min_offset {
            Some(cur) if cur <= off => cur,
            _ => off,
        });
        max_offset = Some(match max_offset {
            Some(cur) if cur >= off => cur,
            _ => off,
        });
        port_snapshots.push(snap);
    }

    let max_sample_offset_delta = match (min_offset, max_offset) {
        (Some(lo), Some(hi)) => hi - lo,
        _ => 0,
    };
    let total_ports = monitors.len();
    let healthy = total_ports > 0
        && locked_ports == total_ports
        && mismatch_ports == 0
        && unlocked_ports == 0
        && no_light_ports == 0
        && total_errors == 0
        && max_sample_offset_delta == 0;

    let status_text = if healthy { "健康" } else { "存在异常" };
    let summary_zh = format!(
        "ADAT 链路审计[{status_text}]：总端口 {total_ports}，已锁定 {locked_ports}，失锁 {unlocked_ports}，无光信号 {no_light_ports}，S/MUX 不匹配 {mismatch_ports}，最大采样偏移差 {max_sample_offset_delta}，累计错误 {total_errors}"
    );

    LinkAuditReport {
        total_ports,
        locked_ports,
        unlocked_ports,
        no_light_ports,
        mismatch_ports,
        max_sample_offset_delta,
        total_errors,
        healthy,
        port_snapshots,
        summary_zh,
    }
}

#[cfg(test)]
mod tests;
