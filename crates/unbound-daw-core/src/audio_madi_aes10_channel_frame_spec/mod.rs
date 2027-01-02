use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MadiSpecError {
    UnsupportedFramingCombination {
        speed: SpeedMultiplier,
        framing: HighSpeedFraming,
    },
    VarispeedOutOfRange {
        ppm: i32,
        max_abs_ppm: i32,
    },
    ChannelOutOfRange {
        channel: u8,
        max_channels: u8,
    },
    WireSlotOutOfRange {
        slot: u8,
        max_slots: u8,
    },
    SampleOutOf24BitRange {
        sample: i32,
    },
    SampleCountMismatch {
        expected: usize,
        actual: usize,
    },
    ParityMismatch {
        word: u32,
    },
    ChannelStatusIncomplete {
        collected_bits: u16,
    },
    ChannelStatusCrcMismatch {
        expected: u8,
        actual: u8,
    },
    InvalidSyncConfig {
        reason: String,
    },
    InvalidRedundancyPolicy {
        reason: String,
    },
    InvalidSlipAlarmConfig {
        reason: String,
    },
    NonMonotonicTimestamp {
        previous_ns: u64,
        current_ns: u64,
    },
    InvalidTelemetryValue {
        field: String,
    },
}

impl fmt::Display for MadiSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedFramingCombination { speed, framing } => {
                write!(
                    f,
                    "不支持的倍速与帧格式组合：倍速 {:?} 不能与帧格式 {:?} 搭配",
                    speed, framing
                )
            }
            Self::VarispeedOutOfRange { ppm, max_abs_ppm } => {
                write!(
                    f,
                    "变速偏移超出允许范围：当前 {} ppm，允许范围为正负 {} ppm",
                    ppm, max_abs_ppm
                )
            }
            Self::ChannelOutOfRange {
                channel,
                max_channels,
            } => {
                write!(
                    f,
                    "逻辑通道号越界：请求通道 {}，当前模式下有效通道数为 {}",
                    channel, max_channels
                )
            }
            Self::WireSlotOutOfRange { slot, max_slots } => {
                write!(
                    f,
                    "物理槽位号越界：请求槽位 {}，当前帧模式下有效槽位数为 {}",
                    slot, max_slots
                )
            }
            Self::SampleOutOf24BitRange { sample } => {
                write!(f, "音频采样值超出 24 位有符号整数范围：当前值为 {}", sample)
            }
            Self::SampleCountMismatch { expected, actual } => {
                write!(
                    f,
                    "帧采样数量不匹配：期望 {} 个采样，实际传入 {} 个",
                    expected, actual
                )
            }
            Self::ParityMismatch { word } => {
                write!(f, "子帧偶校验失败：子帧字 0x{:08X} 校验位异常", word)
            }
            Self::ChannelStatusIncomplete { collected_bits } => {
                write!(
                    f,
                    "通道状态块尚未收集完整：已收集 {} 位，需满 192 位",
                    collected_bits
                )
            }
            Self::ChannelStatusCrcMismatch { expected, actual } => {
                write!(
                    f,
                    "通道状态块 CRC-8 校验失败：期望 0x{:02X}，实际 0x{:02X}",
                    expected, actual
                )
            }
            Self::InvalidSyncConfig { reason } => {
                write!(f, "字时钟同步配置无效：{}", reason)
            }
            Self::InvalidRedundancyPolicy { reason } => {
                write!(f, "冗余链路切换策略无效：{}", reason)
            }
            Self::InvalidSlipAlarmConfig { reason } => {
                write!(f, "帧滑移告警配置无效：{}", reason)
            }
            Self::NonMonotonicTimestamp {
                previous_ns,
                current_ns,
            } => {
                write!(
                    f,
                    "观测时间戳未单调递增：上次 {} ns，本次 {} ns",
                    previous_ns, current_ns
                )
            }
            Self::InvalidTelemetryValue { field } => {
                write!(f, "遥测字段数值无效或非有限数：{}", field)
            }
        }
    }
}

impl std::error::Error for MadiSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiChannelMode {
    Legacy56,
    Extended64,
}

impl MadiChannelMode {
    pub fn base_slot_count(self) -> u8 {
        match self {
            Self::Legacy56 => 56,
            Self::Extended64 => 64,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Legacy56 => "56 通道传统模式（AES10-1991/2003）",
            Self::Extended64 => "64 通道扩展模式（AES10-2008）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BaseSampleRateFamily {
    Rate44100,
    Rate48000,
}

impl BaseSampleRateFamily {
    pub fn base_hz(self) -> u32 {
        match self {
            Self::Rate44100 => 44_100,
            Self::Rate48000 => 48_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeedMultiplier {
    Single1x,
    Double2x,
    Quad4x,
}

impl SpeedMultiplier {
    pub fn factor(self) -> u8 {
        match self {
            Self::Single1x => 1,
            Self::Double2x => 2,
            Self::Quad4x => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HighSpeedFraming {
    Standard1x,
    SmuxLegacy,
    Frame96k,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlotGroupingOrder {
    InterleavedAdjacent,
    SplitBank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadiLinkFormat {
    pub channel_mode: MadiChannelMode,
    pub base_family: BaseSampleRateFamily,
    pub speed: SpeedMultiplier,
    pub framing: HighSpeedFraming,
    pub grouping_order: SlotGroupingOrder,
    pub varispeed_ppm: i32,
}

impl MadiLinkFormat {
    pub fn new(
        channel_mode: MadiChannelMode,
        base_family: BaseSampleRateFamily,
        speed: SpeedMultiplier,
        framing: HighSpeedFraming,
        grouping_order: SlotGroupingOrder,
        varispeed_ppm: i32,
    ) -> Result<Self, MadiSpecError> {
        let format = Self {
            channel_mode,
            base_family,
            speed,
            framing,
            grouping_order,
            varispeed_ppm,
        };
        format.validate()?;
        Ok(format)
    }

    pub fn validate(&self) -> Result<(), MadiSpecError> {
        let valid_combo = matches!(
            (self.speed, self.framing),
            (SpeedMultiplier::Single1x, HighSpeedFraming::Standard1x)
                | (SpeedMultiplier::Double2x, HighSpeedFraming::SmuxLegacy)
                | (SpeedMultiplier::Double2x, HighSpeedFraming::Frame96k)
                | (SpeedMultiplier::Quad4x, HighSpeedFraming::SmuxLegacy)
        );
        if !valid_combo {
            return Err(MadiSpecError::UnsupportedFramingCombination {
                speed: self.speed,
                framing: self.framing,
            });
        }
        let max_abs_ppm = 125_000;
        if self.varispeed_ppm.abs() > max_abs_ppm {
            return Err(MadiSpecError::VarispeedOutOfRange {
                ppm: self.varispeed_ppm,
                max_abs_ppm,
            });
        }
        Ok(())
    }

    pub fn audio_sample_rate_hz(&self) -> u32 {
        self.base_family.base_hz() * u32::from(self.speed.factor())
    }

    pub fn effective_audio_sample_rate_hz(&self) -> f64 {
        let nominal = f64::from(self.audio_sample_rate_hz());
        nominal * (1.0 + f64::from(self.varispeed_ppm) / 1_000_000.0)
    }

    pub fn frame_rate_hz(&self) -> u32 {
        match self.framing {
            HighSpeedFraming::Standard1x | HighSpeedFraming::SmuxLegacy => {
                self.base_family.base_hz()
            }
            HighSpeedFraming::Frame96k => self.base_family.base_hz() * 2,
        }
    }

    pub fn wire_slots_per_frame(&self) -> u8 {
        match self.framing {
            HighSpeedFraming::Standard1x | HighSpeedFraming::SmuxLegacy => {
                self.channel_mode.base_slot_count()
            }
            HighSpeedFraming::Frame96k => self.channel_mode.base_slot_count() / 2,
        }
    }

    pub fn slots_per_logical_channel(&self) -> u8 {
        match (self.speed, self.framing) {
            (SpeedMultiplier::Single1x, HighSpeedFraming::Standard1x) => 1,
            (SpeedMultiplier::Double2x, HighSpeedFraming::SmuxLegacy) => 2,
            (SpeedMultiplier::Double2x, HighSpeedFraming::Frame96k) => 1,
            (SpeedMultiplier::Quad4x, HighSpeedFraming::SmuxLegacy) => 4,
            _ => 1,
        }
    }

    pub fn logical_channel_count(&self) -> u8 {
        self.wire_slots_per_frame() / self.slots_per_logical_channel()
    }

    pub fn payload_bitrate_mbps(&self) -> f64 {
        let bits_per_frame = f64::from(self.wire_slots_per_frame()) * 32.0;
        let effective_frame_rate =
            f64::from(self.frame_rate_hz()) * (1.0 + f64::from(self.varispeed_ppm) / 1_000_000.0);
        (bits_per_frame * effective_frame_rate) / 1_000_000.0
    }

    pub fn line_baud_rate_mbps(&self) -> f64 {
        125.0
    }

    pub fn sync_overhead_ratio(&self) -> f64 {
        let encoded_payload_mbps = self.payload_bitrate_mbps() * 1.25;
        let remaining = (self.line_baud_rate_mbps() - encoded_payload_mbps).max(0.0);
        remaining / self.line_baud_rate_mbps()
    }

    pub fn nominal_frame_period_ns(&self) -> f64 {
        let effective_frame_rate =
            f64::from(self.frame_rate_hz()) * (1.0 + f64::from(self.varispeed_ppm) / 1_000_000.0);
        1_000_000_000.0 / effective_frame_rate
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelSlotBinding {
    pub logical_channel: u8,
    pub wire_slots: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WireSlotTarget {
    pub logical_channel: u8,
    pub subsample_phase: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiSlotMap {
    format: MadiLinkFormat,
    logical_to_wire: BTreeMap<u8, ChannelSlotBinding>,
    wire_to_logical: BTreeMap<u8, WireSlotTarget>,
}

impl MadiSlotMap {
    pub fn build(format: MadiLinkFormat) -> Result<Self, MadiSpecError> {
        format.validate()?;
        let logical_count = format.logical_channel_count();
        let stride = format.slots_per_logical_channel();
        let mut logical_to_wire = BTreeMap::new();
        let mut wire_to_logical = BTreeMap::new();

        for ch in 0..logical_count {
            let mut slots = Vec::with_capacity(usize::from(stride));
            for phase in 0..stride {
                let wire_slot = match format.grouping_order {
                    SlotGroupingOrder::InterleavedAdjacent => ch * stride + phase,
                    SlotGroupingOrder::SplitBank => phase * logical_count + ch,
                };
                slots.push(wire_slot);
                wire_to_logical.insert(
                    wire_slot,
                    WireSlotTarget {
                        logical_channel: ch,
                        subsample_phase: phase,
                    },
                );
            }
            logical_to_wire.insert(
                ch,
                ChannelSlotBinding {
                    logical_channel: ch,
                    wire_slots: slots,
                },
            );
        }

        Ok(Self {
            format,
            logical_to_wire,
            wire_to_logical,
        })
    }

    pub fn format(&self) -> MadiLinkFormat {
        self.format
    }

    pub fn logical_binding(
        &self,
        logical_channel: u8,
    ) -> Result<&ChannelSlotBinding, MadiSpecError> {
        self.logical_to_wire
            .get(&logical_channel)
            .ok_or(MadiSpecError::ChannelOutOfRange {
                channel: logical_channel,
                max_channels: self.format.logical_channel_count(),
            })
    }

    pub fn wire_target(&self, wire_slot: u8) -> Result<WireSlotTarget, MadiSpecError> {
        self.wire_to_logical
            .get(&wire_slot)
            .copied()
            .ok_or(MadiSpecError::WireSlotOutOfRange {
                slot: wire_slot,
                max_slots: self.format.wire_slots_per_frame(),
            })
    }

    pub fn verify_bijection(&self) -> bool {
        let expected_wire = usize::from(self.format.wire_slots_per_frame());
        let expected_logical = usize::from(self.format.logical_channel_count());
        let expected_phases = usize::from(self.format.slots_per_logical_channel());
        if self.logical_to_wire.len() != expected_logical
            || self.wire_to_logical.len() != expected_wire
        {
            return false;
        }
        let mut seen_wire = BTreeSet::new();
        for (&ch, binding) in &self.logical_to_wire {
            if binding.logical_channel != ch || binding.wire_slots.len() != expected_phases {
                return false;
            }
            for (phase_idx, &slot) in binding.wire_slots.iter().enumerate() {
                if !seen_wire.insert(slot) {
                    return false;
                }
                match self.wire_to_logical.get(&slot) {
                    Some(target)
                        if target.logical_channel == ch
                            && usize::from(target.subsample_phase) == phase_idx => {}
                    _ => return false,
                }
            }
        }
        seen_wire.len() == expected_wire
    }

    pub fn pack_logical_samples(
        &self,
        logical_samples_by_phase: &[Vec<i32>],
        base_status: SubframeStatusBits,
    ) -> Result<Vec<MadiSubframeWord>, MadiSpecError> {
        let phases = usize::from(self.format.slots_per_logical_channel());
        let logical_count = usize::from(self.format.logical_channel_count());
        if logical_samples_by_phase.len() != phases {
            return Err(MadiSpecError::SampleCountMismatch {
                expected: phases,
                actual: logical_samples_by_phase.len(),
            });
        }
        for phase_slice in logical_samples_by_phase {
            if phase_slice.len() != logical_count {
                return Err(MadiSpecError::SampleCountMismatch {
                    expected: logical_count,
                    actual: phase_slice.len(),
                });
            }
        }
        let total_slots = usize::from(self.format.wire_slots_per_frame());
        let mut words = Vec::with_capacity(total_slots);
        for slot in 0..self.format.wire_slots_per_frame() {
            let target = self.wire_target(slot)?;
            let sample = logical_samples_by_phase[usize::from(target.subsample_phase)]
                [usize::from(target.logical_channel)];
            let mut status = base_status;
            status.channel_active = true;
            status.frame_marker_b = (slot % 2) == 1;
            words.push(MadiSubframeWord::encode(sample, status)?);
        }
        Ok(words)
    }

    pub fn unpack_wire_words(
        &self,
        wire_words: &[MadiSubframeWord],
    ) -> Result<Vec<Vec<i32>>, MadiSpecError> {
        let total_slots = usize::from(self.format.wire_slots_per_frame());
        if wire_words.len() != total_slots {
            return Err(MadiSpecError::SampleCountMismatch {
                expected: total_slots,
                actual: wire_words.len(),
            });
        }
        let phases = usize::from(self.format.slots_per_logical_channel());
        let logical_count = usize::from(self.format.logical_channel_count());
        let mut out = vec![vec![0_i32; logical_count]; phases];
        for (slot_idx, word) in wire_words.iter().enumerate() {
            let (sample, _status) = word.decode()?;
            let target = self.wire_target(slot_idx as u8)?;
            out[usize::from(target.subsample_phase)][usize::from(target.logical_channel)] = sample;
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SubframeStatusBits {
    pub channel_active: bool,
    pub frame_marker_b: bool,
    pub block_start: bool,
    pub reserved_bit: bool,
    pub validity_invalid: bool,
    pub user_data: bool,
    pub channel_status: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadiSubframeWord {
    raw: u32,
}

impl MadiSubframeWord {
    pub fn encode(sample_24bit: i32, status: SubframeStatusBits) -> Result<Self, MadiSpecError> {
        if !(-8_388_608..=8_388_607).contains(&sample_24bit) {
            return Err(MadiSpecError::SampleOutOf24BitRange {
                sample: sample_24bit,
            });
        }
        let mut word: u32 = 0;
        if status.channel_active {
            word |= 1 << 0;
        }
        if status.frame_marker_b {
            word |= 1 << 1;
        }
        if status.block_start {
            word |= 1 << 2;
        }
        if status.reserved_bit {
            word |= 1 << 3;
        }
        let payload = (sample_24bit as u32) & 0x00FF_FFFF;
        word |= payload << 4;
        if status.validity_invalid {
            word |= 1 << 28;
        }
        if status.user_data {
            word |= 1 << 29;
        }
        if status.channel_status {
            word |= 1 << 30;
        }
        let parity_region = (word >> 4) & 0x07FF_FFFF;
        if parity_region.count_ones() % 2 == 1 {
            word |= 1 << 31;
        }
        Ok(Self { raw: word })
    }

    pub fn from_raw(raw: u32) -> Self {
        Self { raw }
    }

    pub fn raw(self) -> u32 {
        self.raw
    }

    pub fn verify_parity(self) -> bool {
        let parity_region = self.raw >> 4;
        parity_region.count_ones().is_multiple_of(2)
    }

    pub fn decode(self) -> Result<(i32, SubframeStatusBits), MadiSpecError> {
        if !self.verify_parity() {
            return Err(MadiSpecError::ParityMismatch { word: self.raw });
        }
        let raw_sample = (self.raw >> 4) & 0x00FF_FFFF;
        let signed_sample = if (raw_sample & 0x0080_0000) != 0 {
            (raw_sample | 0xFF00_0000) as i32
        } else {
            raw_sample as i32
        };
        let status = SubframeStatusBits {
            channel_active: (self.raw & (1 << 0)) != 0,
            frame_marker_b: (self.raw & (1 << 1)) != 0,
            block_start: (self.raw & (1 << 2)) != 0,
            reserved_bit: (self.raw & (1 << 3)) != 0,
            validity_invalid: (self.raw & (1 << 28)) != 0,
            user_data: (self.raw & (1 << 29)) != 0,
            channel_status: (self.raw & (1 << 30)) != 0,
        };
        Ok((signed_sample, status))
    }
}

pub fn compute_aes3_channel_status_crc8(bytes_0_to_22: &[u8; 23]) -> u8 {
    let mut crc: u8 = 0xFF;
    for &byte in bytes_0_to_22 {
        for bit in 0..8 {
            let input_bit = (byte >> bit) & 1;
            let feedback = ((crc >> 7) & 1) ^ input_bit;
            crc <<= 1;
            if feedback != 0 {
                crc ^= 0x1D;
            }
        }
    }
    crc
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelStatusBlockAccumulator {
    bytes: [u8; 24],
    bit_cursor: u16,
    completed_blocks: u64,
    crc_error_count: u64,
}

impl Default for ChannelStatusBlockAccumulator {
    fn default() -> Self {
        Self::new()
    }
}

impl ChannelStatusBlockAccumulator {
    pub fn new() -> Self {
        Self {
            bytes: [0_u8; 24],
            bit_cursor: 0,
            completed_blocks: 0,
            crc_error_count: 0,
        }
    }

    pub fn push_bit(
        &mut self,
        block_start: bool,
        c_bit: bool,
    ) -> Option<Result<[u8; 24], MadiSpecError>> {
        if block_start {
            self.bytes = [0_u8; 24];
            self.bit_cursor = 0;
        }
        let byte_idx = usize::from(self.bit_cursor / 8);
        let bit_idx = self.bit_cursor % 8;
        if c_bit {
            self.bytes[byte_idx] |= 1_u8 << bit_idx;
        }
        self.bit_cursor += 1;
        if self.bit_cursor == 192 {
            let completed = self.bytes;
            self.bytes = [0_u8; 24];
            self.bit_cursor = 0;
            self.completed_blocks += 1;
            let mut prefix = [0_u8; 23];
            prefix.copy_from_slice(&completed[0..23]);
            let expected_crc = compute_aes3_channel_status_crc8(&prefix);
            let actual_crc = completed[23];
            if expected_crc == actual_crc {
                return Some(Ok(completed));
            }
            self.crc_error_count += 1;
            return Some(Err(MadiSpecError::ChannelStatusCrcMismatch {
                expected: expected_crc,
                actual: actual_crc,
            }));
        }
        None
    }

    pub fn collected_bits(&self) -> u16 {
        self.bit_cursor
    }

    pub fn completed_blocks(&self) -> u64 {
        self.completed_blocks
    }

    pub fn crc_error_count(&self) -> u64 {
        self.crc_error_count
    }

    pub fn finalize_strict(&self) -> Result<[u8; 24], MadiSpecError> {
        Err(MadiSpecError::ChannelStatusIncomplete {
            collected_bits: self.bit_cursor,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockSource {
    Internal,
    WordClockBnc,
    MadiOptical,
    MadiCoaxial,
    PtpV2Bridge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SyncLockState {
    Unlocked,
    Acquiring,
    Locked,
    Holdover,
    Faulted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WordClockSyncConfig {
    pub source: ClockSource,
    pub nominal_rate_hz: u32,
    pub max_ppm_tolerance: f64,
    pub max_jitter_ns: f64,
    pub lock_acquire_frames: u32,
    pub holdover_trigger_frames: u32,
    pub max_holdover_frames: u32,
}

impl WordClockSyncConfig {
    pub fn validate(&self) -> Result<(), MadiSpecError> {
        if self.nominal_rate_hz == 0 {
            return Err(MadiSpecError::InvalidSyncConfig {
                reason: String::from("标称字时钟频率必须大于 0 Hz"),
            });
        }
        if !self.max_ppm_tolerance.is_finite() || self.max_ppm_tolerance <= 0.0 {
            return Err(MadiSpecError::InvalidSyncConfig {
                reason: String::from("频偏容差必须为正有限数"),
            });
        }
        if !self.max_jitter_ns.is_finite() || self.max_jitter_ns <= 0.0 {
            return Err(MadiSpecError::InvalidSyncConfig {
                reason: String::from("相位抖动门限必须为正有限数"),
            });
        }
        if self.lock_acquire_frames == 0 {
            return Err(MadiSpecError::InvalidSyncConfig {
                reason: String::from("锁定确认帧数必须大于 0"),
            });
        }
        if self.holdover_trigger_frames == 0 {
            return Err(MadiSpecError::InvalidSyncConfig {
                reason: String::from("保持模式触发帧数必须大于 0"),
            });
        }
        if self.max_holdover_frames == 0 {
            return Err(MadiSpecError::InvalidSyncConfig {
                reason: String::from("最大保持帧数必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WordClockObservation {
    pub timestamp_ns: u64,
    pub measured_ppm_offset: f64,
    pub phase_jitter_ns: f64,
    pub signal_present: bool,
    pub parity_error_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyncHealthSnapshot {
    pub state: SyncLockState,
    pub source: ClockSource,
    pub consecutive_good_frames: u32,
    pub consecutive_bad_frames: u32,
    pub holdover_frames_used: u32,
    pub total_lock_acquisitions: u64,
    pub total_lock_losses: u64,
    pub peak_abs_ppm_offset: f64,
    pub peak_jitter_ns: f64,
}

#[derive(Debug, Clone)]
pub struct WordClockSyncMonitor {
    config: WordClockSyncConfig,
    state: SyncLockState,
    last_timestamp_ns: Option<u64>,
    consecutive_good_frames: u32,
    consecutive_bad_frames: u32,
    holdover_frames_used: u32,
    total_lock_acquisitions: u64,
    total_lock_losses: u64,
    peak_abs_ppm_offset: f64,
    peak_jitter_ns: f64,
}

impl WordClockSyncMonitor {
    pub fn new(config: WordClockSyncConfig) -> Result<Self, MadiSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            state: SyncLockState::Unlocked,
            last_timestamp_ns: None,
            consecutive_good_frames: 0,
            consecutive_bad_frames: 0,
            holdover_frames_used: 0,
            total_lock_acquisitions: 0,
            total_lock_losses: 0,
            peak_abs_ppm_offset: 0.0,
            peak_jitter_ns: 0.0,
        })
    }

    pub fn observe(
        &mut self,
        obs: WordClockObservation,
    ) -> Result<SyncHealthSnapshot, MadiSpecError> {
        if let Some(prev) = self.last_timestamp_ns
            && obs.timestamp_ns < prev
        {
            return Err(MadiSpecError::NonMonotonicTimestamp {
                previous_ns: prev,
                current_ns: obs.timestamp_ns,
            });
        }
        if !obs.measured_ppm_offset.is_finite() {
            return Err(MadiSpecError::InvalidTelemetryValue {
                field: String::from("measured_ppm_offset"),
            });
        }
        if !obs.phase_jitter_ns.is_finite() || obs.phase_jitter_ns < 0.0 {
            return Err(MadiSpecError::InvalidTelemetryValue {
                field: String::from("phase_jitter_ns"),
            });
        }
        self.last_timestamp_ns = Some(obs.timestamp_ns);

        let abs_ppm = obs.measured_ppm_offset.abs();
        if abs_ppm > self.peak_abs_ppm_offset {
            self.peak_abs_ppm_offset = abs_ppm;
        }
        if obs.phase_jitter_ns > self.peak_jitter_ns {
            self.peak_jitter_ns = obs.phase_jitter_ns;
        }

        let is_good = obs.signal_present
            && abs_ppm <= self.config.max_ppm_tolerance
            && obs.phase_jitter_ns <= self.config.max_jitter_ns
            && obs.parity_error_count == 0;

        if is_good {
            self.consecutive_good_frames = self.consecutive_good_frames.saturating_add(1);
            self.consecutive_bad_frames = 0;
            match self.state {
                SyncLockState::Unlocked | SyncLockState::Faulted => {
                    if self.consecutive_good_frames >= self.config.lock_acquire_frames {
                        self.state = SyncLockState::Locked;
                        self.total_lock_acquisitions += 1;
                    } else {
                        self.state = SyncLockState::Acquiring;
                    }
                }
                SyncLockState::Acquiring => {
                    if self.consecutive_good_frames >= self.config.lock_acquire_frames {
                        self.state = SyncLockState::Locked;
                        self.total_lock_acquisitions += 1;
                    }
                }
                SyncLockState::Holdover => {
                    if self.consecutive_good_frames >= self.config.lock_acquire_frames {
                        self.state = SyncLockState::Locked;
                        self.holdover_frames_used = 0;
                    }
                }
                SyncLockState::Locked => {
                    self.holdover_frames_used = 0;
                }
            }
        } else {
            self.consecutive_bad_frames = self.consecutive_bad_frames.saturating_add(1);
            self.consecutive_good_frames = 0;
            match self.state {
                SyncLockState::Locked => {
                    if self.consecutive_bad_frames >= self.config.holdover_trigger_frames {
                        self.state = SyncLockState::Holdover;
                        self.holdover_frames_used = 1;
                    }
                }
                SyncLockState::Holdover => {
                    self.holdover_frames_used = self.holdover_frames_used.saturating_add(1);
                    if self.holdover_frames_used > self.config.max_holdover_frames {
                        self.state = if obs.signal_present {
                            SyncLockState::Faulted
                        } else {
                            SyncLockState::Unlocked
                        };
                        self.total_lock_losses += 1;
                        self.holdover_frames_used = 0;
                    }
                }
                SyncLockState::Acquiring => {
                    self.state = SyncLockState::Unlocked;
                }
                SyncLockState::Unlocked | SyncLockState::Faulted => {
                    if !obs.signal_present {
                        self.state = SyncLockState::Unlocked;
                    }
                }
            }
        }

        Ok(self.snapshot())
    }

    pub fn snapshot(&self) -> SyncHealthSnapshot {
        SyncHealthSnapshot {
            state: self.state,
            source: self.config.source,
            consecutive_good_frames: self.consecutive_good_frames,
            consecutive_bad_frames: self.consecutive_bad_frames,
            holdover_frames_used: self.holdover_frames_used,
            total_lock_acquisitions: self.total_lock_acquisitions,
            total_lock_losses: self.total_lock_losses,
            peak_abs_ppm_offset: self.peak_abs_ppm_offset,
            peak_jitter_ns: self.peak_jitter_ns,
        }
    }

    pub fn config(&self) -> WordClockSyncConfig {
        self.config
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiTransportMedium {
    OpticalMultimode,
    OpticalSinglemode,
    CoaxialBnc75Ohm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LinkPathId {
    Primary,
    Secondary,
}

impl LinkPathId {
    pub fn other(self) -> Self {
        match self {
            Self::Primary => Self::Secondary,
            Self::Secondary => Self::Primary,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Primary => "主链路",
            Self::Secondary => "备链路",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkTelemetrySample {
    pub medium: MadiTransportMedium,
    pub optical_rx_dbm: Option<f64>,
    pub coax_vpp_mv: Option<f64>,
    pub signal_lock: bool,
    pub frame_sync_ok: bool,
    pub parity_errors: u32,
    pub slip_events: u32,
    pub phase_offset_ns: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RedundancyPolicy {
    pub auto_failover_enabled: bool,
    pub optical_min_rx_dbm: f64,
    pub coax_min_vpp_mv: f64,
    pub max_parity_errors: u32,
    pub max_slips_per_step: u32,
    pub failover_confirm_frames: u32,
    pub revertive_switchback: bool,
    pub switchback_stable_frames: u32,
    pub hitless_phase_window_ns: f64,
}

impl RedundancyPolicy {
    pub fn validate(&self) -> Result<(), MadiSpecError> {
        if !self.optical_min_rx_dbm.is_finite()
            || self.optical_min_rx_dbm < -45.0
            || self.optical_min_rx_dbm > 0.0
        {
            return Err(MadiSpecError::InvalidRedundancyPolicy {
                reason: String::from("光纤接收光功率门限需位于 -45.0 至 0.0 dBm 之间"),
            });
        }
        if !self.coax_min_vpp_mv.is_finite() || self.coax_min_vpp_mv <= 0.0 {
            return Err(MadiSpecError::InvalidRedundancyPolicy {
                reason: String::from("同轴峰峰值电压门限必须大于 0 mV"),
            });
        }
        if self.failover_confirm_frames == 0 {
            return Err(MadiSpecError::InvalidRedundancyPolicy {
                reason: String::from("故障倒换确认帧数必须大于 0"),
            });
        }
        if self.revertive_switchback && self.switchback_stable_frames == 0 {
            return Err(MadiSpecError::InvalidRedundancyPolicy {
                reason: String::from("启用主链路回切时稳定确认帧数必须大于 0"),
            });
        }
        if !self.hitless_phase_window_ns.is_finite() || self.hitless_phase_window_ns < 0.0 {
            return Err(MadiSpecError::InvalidRedundancyPolicy {
                reason: String::from("无损切换相位窗口必须为非负有限数"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FailoverEvent {
    pub frame_index: u64,
    pub from_path: LinkPathId,
    pub to_path: LinkPathId,
    pub hitless: bool,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FailoverDecision {
    pub active_path: LinkPathId,
    pub switched: bool,
    pub hitless: bool,
    pub dual_link_failed: bool,
    pub primary_healthy: bool,
    pub secondary_healthy: bool,
    pub primary_score: u8,
    pub secondary_score: u8,
    pub reason_zh: String,
}

#[derive(Debug, Clone)]
pub struct RedundantLinkController {
    policy: RedundancyPolicy,
    active_path: LinkPathId,
    forced_path: Option<LinkPathId>,
    active_unhealthy_streak: u32,
    primary_stable_streak: u32,
    total_switches: u64,
    hitless_switches: u64,
    history: Vec<FailoverEvent>,
}

impl RedundantLinkController {
    pub fn new(policy: RedundancyPolicy, initial_path: LinkPathId) -> Result<Self, MadiSpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            active_path: initial_path,
            forced_path: None,
            active_unhealthy_streak: 0,
            primary_stable_streak: 0,
            total_switches: 0,
            hitless_switches: 0,
            history: Vec::new(),
        })
    }

    pub fn set_forced_path(&mut self, path: Option<LinkPathId>) {
        self.forced_path = path;
        if let Some(target) = path {
            self.active_path = target;
            self.active_unhealthy_streak = 0;
            self.primary_stable_streak = 0;
        }
    }

    pub fn active_path(&self) -> LinkPathId {
        self.active_path
    }

    pub fn total_switches(&self) -> u64 {
        self.total_switches
    }

    pub fn hitless_switches(&self) -> u64 {
        self.hitless_switches
    }

    pub fn history(&self) -> &[FailoverEvent] {
        &self.history
    }

    fn evaluate_link_health(
        &self,
        sample: LinkTelemetrySample,
    ) -> Result<(bool, u8), MadiSpecError> {
        if !sample.phase_offset_ns.is_finite() {
            return Err(MadiSpecError::InvalidTelemetryValue {
                field: String::from("phase_offset_ns"),
            });
        }
        let physical_ok = match sample.medium {
            MadiTransportMedium::OpticalMultimode | MadiTransportMedium::OpticalSinglemode => {
                match sample.optical_rx_dbm {
                    Some(dbm) => {
                        if !dbm.is_finite() {
                            return Err(MadiSpecError::InvalidTelemetryValue {
                                field: String::from("optical_rx_dbm"),
                            });
                        }
                        dbm >= self.policy.optical_min_rx_dbm
                    }
                    None => false,
                }
            }
            MadiTransportMedium::CoaxialBnc75Ohm => match sample.coax_vpp_mv {
                Some(mv) => {
                    if !mv.is_finite() || mv < 0.0 {
                        return Err(MadiSpecError::InvalidTelemetryValue {
                            field: String::from("coax_vpp_mv"),
                        });
                    }
                    mv >= self.policy.coax_min_vpp_mv
                }
                None => false,
            },
        };

        let mut score: u8 = 0;
        if physical_ok {
            score += 30;
        }
        if sample.signal_lock {
            score += 25;
        }
        if sample.frame_sync_ok {
            score += 25;
        }
        if sample.parity_errors <= self.policy.max_parity_errors {
            score += 10;
        }
        if sample.slip_events <= self.policy.max_slips_per_step {
            score += 10;
        }

        let healthy = physical_ok
            && sample.signal_lock
            && sample.frame_sync_ok
            && sample.parity_errors <= self.policy.max_parity_errors
            && sample.slip_events <= self.policy.max_slips_per_step;

        Ok((healthy, score))
    }

    pub fn evaluate_step(
        &mut self,
        frame_index: u64,
        primary: LinkTelemetrySample,
        secondary: LinkTelemetrySample,
    ) -> Result<FailoverDecision, MadiSpecError> {
        let (primary_healthy, primary_score) = self.evaluate_link_health(primary)?;
        let (secondary_healthy, secondary_score) = self.evaluate_link_health(secondary)?;
        let phase_diff_ns = (primary.phase_offset_ns - secondary.phase_offset_ns).abs();
        let hitless_possible = phase_diff_ns <= self.policy.hitless_phase_window_ns;
        let dual_link_failed = !primary_healthy && !secondary_healthy;

        if let Some(forced) = self.forced_path {
            self.active_path = forced;
            return Ok(FailoverDecision {
                active_path: self.active_path,
                switched: false,
                hitless: hitless_possible,
                dual_link_failed,
                primary_healthy,
                secondary_healthy,
                primary_score,
                secondary_score,
                reason_zh: format!("已启用人工锁定，保持使用{}", forced.label_zh()),
            });
        }

        if !self.policy.auto_failover_enabled {
            return Ok(FailoverDecision {
                active_path: self.active_path,
                switched: false,
                hitless: hitless_possible,
                dual_link_failed,
                primary_healthy,
                secondary_healthy,
                primary_score,
                secondary_score,
                reason_zh: String::from("自动倒换未开启，维持当前活动链路"),
            });
        }

        let (active_healthy, standby_healthy) = match self.active_path {
            LinkPathId::Primary => (primary_healthy, secondary_healthy),
            LinkPathId::Secondary => (secondary_healthy, primary_healthy),
        };

        if !active_healthy {
            self.active_unhealthy_streak = self.active_unhealthy_streak.saturating_add(1);
            self.primary_stable_streak = 0;
            if standby_healthy
                && self.active_unhealthy_streak >= self.policy.failover_confirm_frames
            {
                let from_path = self.active_path;
                let to_path = from_path.other();
                self.active_path = to_path;
                self.active_unhealthy_streak = 0;
                self.total_switches += 1;
                if hitless_possible {
                    self.hitless_switches += 1;
                }
                let reason = format!(
                    "{}连续异常达到确认门限，已倒换至{}",
                    from_path.label_zh(),
                    to_path.label_zh()
                );
                self.history.push(FailoverEvent {
                    frame_index,
                    from_path,
                    to_path,
                    hitless: hitless_possible,
                    reason_zh: reason.clone(),
                });
                return Ok(FailoverDecision {
                    active_path: self.active_path,
                    switched: true,
                    hitless: hitless_possible,
                    dual_link_failed: false,
                    primary_healthy,
                    secondary_healthy,
                    primary_score,
                    secondary_score,
                    reason_zh: reason,
                });
            }
            let reason = if dual_link_failed {
                String::from("主备链路同时异常，无法执行安全倒换")
            } else {
                String::from("当前活动链路异常，等待故障确认帧数满足门限")
            };
            return Ok(FailoverDecision {
                active_path: self.active_path,
                switched: false,
                hitless: hitless_possible,
                dual_link_failed,
                primary_healthy,
                secondary_healthy,
                primary_score,
                secondary_score,
                reason_zh: reason,
            });
        }

        self.active_unhealthy_streak = 0;
        if self.active_path == LinkPathId::Secondary
            && self.policy.revertive_switchback
            && primary_healthy
        {
            self.primary_stable_streak = self.primary_stable_streak.saturating_add(1);
            if self.primary_stable_streak >= self.policy.switchback_stable_frames {
                let from_path = LinkPathId::Secondary;
                let to_path = LinkPathId::Primary;
                self.active_path = to_path;
                self.primary_stable_streak = 0;
                self.total_switches += 1;
                if hitless_possible {
                    self.hitless_switches += 1;
                }
                let reason = String::from("主链路已持续稳定达到回切门限，恢复至主链路");
                self.history.push(FailoverEvent {
                    frame_index,
                    from_path,
                    to_path,
                    hitless: hitless_possible,
                    reason_zh: reason.clone(),
                });
                return Ok(FailoverDecision {
                    active_path: self.active_path,
                    switched: true,
                    hitless: hitless_possible,
                    dual_link_failed: false,
                    primary_healthy,
                    secondary_healthy,
                    primary_score,
                    secondary_score,
                    reason_zh: reason,
                });
            }
        } else {
            self.primary_stable_streak = 0;
        }

        Ok(FailoverDecision {
            active_path: self.active_path,
            switched: false,
            hitless: hitless_possible,
            dual_link_failed: false,
            primary_healthy,
            secondary_healthy,
            primary_score,
            secondary_score,
            reason_zh: format!("{}状态健康，保持稳定运行", self.active_path.label_zh()),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlipDirection {
    DropFrame,
    DuplicateFrame,
    SyncBoundaryJump,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlipSeverity {
    Normal,
    Warning,
    Critical,
}

impl SlipSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::Warning => "告警",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipAlarmConfig {
    pub window_ns: u64,
    pub warning_threshold_in_window: u32,
    pub critical_threshold_in_window: u32,
    pub max_retained_events: usize,
}

impl SlipAlarmConfig {
    pub fn validate(&self) -> Result<(), MadiSpecError> {
        if self.window_ns == 0 {
            return Err(MadiSpecError::InvalidSlipAlarmConfig {
                reason: String::from("滑移统计时间窗口必须大于 0 ns"),
            });
        }
        if self.warning_threshold_in_window == 0 {
            return Err(MadiSpecError::InvalidSlipAlarmConfig {
                reason: String::from("告警阈值必须大于 0"),
            });
        }
        if self.critical_threshold_in_window < self.warning_threshold_in_window {
            return Err(MadiSpecError::InvalidSlipAlarmConfig {
                reason: String::from("严重告警阈值不能小于普通告警阈值"),
            });
        }
        if self.max_retained_events == 0 {
            return Err(MadiSpecError::InvalidSlipAlarmConfig {
                reason: String::from("事件保留上限必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipEvent {
    pub frame_index: u64,
    pub timestamp_ns: u64,
    pub direction: SlipDirection,
    pub phase_delta_samples: i32,
    pub active_path: LinkPathId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipStatisticsSnapshot {
    pub total_slips: u64,
    pub drop_count: u64,
    pub duplicate_count: u64,
    pub sync_jump_count: u64,
    pub slips_in_window: u32,
    pub max_abs_phase_delta_samples: u32,
    pub severity: SlipSeverity,
    pub per_path_counts: BTreeMap<LinkPathId, u64>,
}

#[derive(Debug, Clone)]
pub struct FrameSlipTracker {
    config: SlipAlarmConfig,
    last_timestamp_ns: Option<u64>,
    total_slips: u64,
    drop_count: u64,
    duplicate_count: u64,
    sync_jump_count: u64,
    max_abs_phase_delta_samples: u32,
    per_path_counts: BTreeMap<LinkPathId, u64>,
    window_timestamps: VecDeque<u64>,
    recent_events: VecDeque<SlipEvent>,
}

impl FrameSlipTracker {
    pub fn new(config: SlipAlarmConfig) -> Result<Self, MadiSpecError> {
        config.validate()?;
        let mut per_path_counts = BTreeMap::new();
        per_path_counts.insert(LinkPathId::Primary, 0);
        per_path_counts.insert(LinkPathId::Secondary, 0);
        Ok(Self {
            config,
            last_timestamp_ns: None,
            total_slips: 0,
            drop_count: 0,
            duplicate_count: 0,
            sync_jump_count: 0,
            max_abs_phase_delta_samples: 0,
            per_path_counts,
            window_timestamps: VecDeque::new(),
            recent_events: VecDeque::new(),
        })
    }

    fn prune_window(&mut self, now_ns: u64) {
        let cutoff = now_ns.saturating_sub(self.config.window_ns);
        while let Some(&front) = self.window_timestamps.front() {
            if front < cutoff {
                self.window_timestamps.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn record_slip(
        &mut self,
        event: SlipEvent,
    ) -> Result<SlipStatisticsSnapshot, MadiSpecError> {
        if let Some(prev) = self.last_timestamp_ns
            && event.timestamp_ns < prev
        {
            return Err(MadiSpecError::NonMonotonicTimestamp {
                previous_ns: prev,
                current_ns: event.timestamp_ns,
            });
        }
        self.last_timestamp_ns = Some(event.timestamp_ns);
        self.total_slips += 1;
        match event.direction {
            SlipDirection::DropFrame => self.drop_count += 1,
            SlipDirection::DuplicateFrame => self.duplicate_count += 1,
            SlipDirection::SyncBoundaryJump => self.sync_jump_count += 1,
        }
        let abs_delta = event.phase_delta_samples.unsigned_abs();
        if abs_delta > self.max_abs_phase_delta_samples {
            self.max_abs_phase_delta_samples = abs_delta;
        }
        if let Some(counter) = self.per_path_counts.get_mut(&event.active_path) {
            *counter += 1;
        }
        self.window_timestamps.push_back(event.timestamp_ns);
        self.prune_window(event.timestamp_ns);

        if self.recent_events.len() == self.config.max_retained_events {
            self.recent_events.pop_front();
        }
        self.recent_events.push_back(event);
        Ok(self.snapshot(event.timestamp_ns))
    }

    pub fn snapshot(&mut self, now_ns: u64) -> SlipStatisticsSnapshot {
        self.prune_window(now_ns);
        let slips_in_window = self.window_timestamps.len() as u32;
        let severity = if slips_in_window >= self.config.critical_threshold_in_window {
            SlipSeverity::Critical
        } else if slips_in_window >= self.config.warning_threshold_in_window {
            SlipSeverity::Warning
        } else {
            SlipSeverity::Normal
        };
        SlipStatisticsSnapshot {
            total_slips: self.total_slips,
            drop_count: self.drop_count,
            duplicate_count: self.duplicate_count,
            sync_jump_count: self.sync_jump_count,
            slips_in_window,
            max_abs_phase_delta_samples: self.max_abs_phase_delta_samples,
            severity,
            per_path_counts: self.per_path_counts.clone(),
        }
    }

    pub fn recent_events(&self) -> &VecDeque<SlipEvent> {
        &self.recent_events
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MadiSessionTickInput {
    pub frame_index: u64,
    pub timestamp_ns: u64,
    pub word_clock: WordClockObservation,
    pub primary_link: LinkTelemetrySample,
    pub secondary_link: LinkTelemetrySample,
    pub detected_slip: Option<(SlipDirection, i32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MadiSessionTickOutcome {
    pub sync: SyncHealthSnapshot,
    pub failover: FailoverDecision,
    pub slips: SlipStatisticsSnapshot,
    pub state_fingerprint: u64,
}

#[derive(Debug, Clone)]
pub struct MadiAes10Session {
    slot_map: MadiSlotMap,
    sync_monitor: WordClockSyncMonitor,
    redundancy: RedundantLinkController,
    slip_tracker: FrameSlipTracker,
    channel_status_accumulators: BTreeMap<u8, ChannelStatusBlockAccumulator>,
    processed_frames: u64,
}

impl MadiAes10Session {
    pub fn new(
        format: MadiLinkFormat,
        sync_config: WordClockSyncConfig,
        redundancy_policy: RedundancyPolicy,
        initial_path: LinkPathId,
        slip_config: SlipAlarmConfig,
    ) -> Result<Self, MadiSpecError> {
        let slot_map = MadiSlotMap::build(format)?;
        let sync_monitor = WordClockSyncMonitor::new(sync_config)?;
        let redundancy = RedundantLinkController::new(redundancy_policy, initial_path)?;
        let slip_tracker = FrameSlipTracker::new(slip_config)?;
        let mut channel_status_accumulators = BTreeMap::new();
        for ch in 0..format.logical_channel_count() {
            channel_status_accumulators.insert(ch, ChannelStatusBlockAccumulator::new());
        }
        Ok(Self {
            slot_map,
            sync_monitor,
            redundancy,
            slip_tracker,
            channel_status_accumulators,
            processed_frames: 0,
        })
    }

    pub fn slot_map(&self) -> &MadiSlotMap {
        &self.slot_map
    }

    pub fn sync_monitor(&self) -> &WordClockSyncMonitor {
        &self.sync_monitor
    }

    pub fn redundancy(&self) -> &RedundantLinkController {
        &self.redundancy
    }

    pub fn redundancy_mut(&mut self) -> &mut RedundantLinkController {
        &mut self.redundancy
    }

    pub fn slip_tracker(&self) -> &FrameSlipTracker {
        &self.slip_tracker
    }

    pub fn ingest_channel_status_bit(
        &mut self,
        logical_channel: u8,
        block_start: bool,
        c_bit: bool,
    ) -> Result<Option<Result<[u8; 24], MadiSpecError>>, MadiSpecError> {
        let acc = self
            .channel_status_accumulators
            .get_mut(&logical_channel)
            .ok_or(MadiSpecError::ChannelOutOfRange {
                channel: logical_channel,
                max_channels: self.slot_map.format().logical_channel_count(),
            })?;
        Ok(acc.push_bit(block_start, c_bit))
    }

    pub fn process_frame_tick(
        &mut self,
        input: MadiSessionTickInput,
    ) -> Result<MadiSessionTickOutcome, MadiSpecError> {
        let sync = self.sync_monitor.observe(input.word_clock)?;
        let failover = self.redundancy.evaluate_step(
            input.frame_index,
            input.primary_link,
            input.secondary_link,
        )?;
        let slips = match input.detected_slip {
            Some((direction, phase_delta_samples)) => self.slip_tracker.record_slip(SlipEvent {
                frame_index: input.frame_index,
                timestamp_ns: input.timestamp_ns,
                direction,
                phase_delta_samples,
                active_path: failover.active_path,
            })?,
            None => self.slip_tracker.snapshot(input.timestamp_ns),
        };
        self.processed_frames += 1;
        let state_fingerprint = self.compute_state_fingerprint(&sync, &failover, &slips);
        Ok(MadiSessionTickOutcome {
            sync,
            failover,
            slips,
            state_fingerprint,
        })
    }

    pub fn processed_frames(&self) -> u64 {
        self.processed_frames
    }

    pub fn diagnostic_report(&mut self, now_ns: u64) -> String {
        let format = self.slot_map.format();
        let sync = self.sync_monitor.snapshot();
        let slips = self.slip_tracker.snapshot(now_ns);
        format!(
            "MADI（AES10）诊断报告：{} | 采样率 {} Hz | 逻辑通道 {} | 物理槽位 {} | 活动链路 {} | 同步状态 {:?} | 累计滑移 {}（窗口内 {}，级别：{}） | 已处理帧 {}",
            format.channel_mode.label_zh(),
            format.audio_sample_rate_hz(),
            format.logical_channel_count(),
            format.wire_slots_per_frame(),
            self.redundancy.active_path().label_zh(),
            sync.state,
            slips.total_slips,
            slips.slips_in_window,
            slips.severity.label_zh(),
            self.processed_frames
        )
    }

    fn compute_state_fingerprint(
        &self,
        sync: &SyncHealthSnapshot,
        failover: &FailoverDecision,
        slips: &SlipStatisticsSnapshot,
    ) -> u64 {
        let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
        let prime: u64 = 0x0000_0100_0000_01B3;
        let mut mix = |value: u64| {
            hash ^= value;
            hash = hash.wrapping_mul(prime);
        };
        let format = self.slot_map.format();
        mix(u64::from(format.channel_mode.base_slot_count()));
        mix(u64::from(format.audio_sample_rate_hz()));
        mix(u64::from(format.logical_channel_count()));
        mix(u64::from(format.wire_slots_per_frame()));
        mix(self.processed_frames);
        mix(sync.state as u64);
        mix(sync.total_lock_acquisitions);
        mix(sync.total_lock_losses);
        mix(failover.active_path as u64);
        mix(self.redundancy.total_switches());
        mix(slips.total_slips);
        mix(u64::from(slips.slips_in_window));
        mix(slips.severity as u64);
        hash
    }
}
