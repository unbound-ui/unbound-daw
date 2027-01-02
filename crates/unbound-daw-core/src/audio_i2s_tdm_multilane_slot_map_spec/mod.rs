use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_LANE_COUNT: u8 = 16;
const MAX_EXPLICIT_DELAY_BCLKS: u8 = 2;
const PICOSECONDS_PER_SECOND: u128 = 1_000_000_000_000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SerialAudioProtocol {
    StandardI2s,
    LeftJustified,
    RightJustified,
    Tdm4,
    Tdm8,
    Tdm16,
    Tdm32,
}

impl SerialAudioProtocol {
    pub fn slots_per_frame(self) -> u16 {
        match self {
            Self::StandardI2s | Self::LeftJustified | Self::RightJustified => 2,
            Self::Tdm4 => 4,
            Self::Tdm8 => 8,
            Self::Tdm16 => 16,
            Self::Tdm32 => 32,
        }
    }

    pub fn is_tdm(self) -> bool {
        matches!(self, Self::Tdm4 | Self::Tdm8 | Self::Tdm16 | Self::Tdm32)
    }

    pub fn default_data_delay_bclks(
        self,
        slot_bits: SlotBitWidth,
        sample_bits: SampleBitWidth,
    ) -> u8 {
        match self {
            Self::StandardI2s => 1,
            Self::LeftJustified => 0,
            Self::RightJustified => slot_bits.bits().saturating_sub(sample_bits.bits()),
            Self::Tdm4 | Self::Tdm8 | Self::Tdm16 | Self::Tdm32 => 1,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StandardI2s => "标准 I2S",
            Self::LeftJustified => "左对齐（Left-Justified）",
            Self::RightJustified => "右对齐（Right-Justified）",
            Self::Tdm4 => "TDM-4",
            Self::Tdm8 => "TDM-8",
            Self::Tdm16 => "TDM-16",
            Self::Tdm32 => "TDM-32",
        }
    }

    fn tag_id(self) -> u8 {
        match self {
            Self::StandardI2s => 1,
            Self::LeftJustified => 2,
            Self::RightJustified => 3,
            Self::Tdm4 => 4,
            Self::Tdm8 => 5,
            Self::Tdm16 => 6,
            Self::Tdm32 => 7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleBitWidth {
    Bits16,
    Bits24,
    Bits32,
}

impl SampleBitWidth {
    pub fn bits(self) -> u8 {
        match self {
            Self::Bits16 => 16,
            Self::Bits24 => 24,
            Self::Bits32 => 32,
        }
    }

    pub fn min_signed(self) -> i32 {
        match self {
            Self::Bits16 => i32::from(i16::MIN),
            Self::Bits24 => -(1_i32 << 23),
            Self::Bits32 => i32::MIN,
        }
    }

    pub fn max_signed(self) -> i32 {
        match self {
            Self::Bits16 => i32::from(i16::MAX),
            Self::Bits24 => (1_i32 << 23) - 1,
            Self::Bits32 => i32::MAX,
        }
    }

    pub fn mask_u32(self) -> u32 {
        match self {
            Self::Bits16 => 0x0000_ffff,
            Self::Bits24 => 0x00ff_ffff,
            Self::Bits32 => 0xffff_ffff,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlotBitWidth {
    Bits16,
    Bits24,
    Bits32,
}

impl SlotBitWidth {
    pub fn bits(self) -> u8 {
        match self {
            Self::Bits16 => 16,
            Self::Bits24 => 24,
            Self::Bits32 => 32,
        }
    }

    pub fn byte_len(self) -> usize {
        usize::from(self.bits() / 8)
    }

    pub fn mask_u32(self) -> u32 {
        match self {
            Self::Bits16 => 0x0000_ffff,
            Self::Bits24 => 0x00ff_ffff,
            Self::Bits32 => 0xffff_ffff,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BitOrder {
    MsbFirst,
    LsbFirst,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockEdge {
    Rising,
    Falling,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FsyncPolarity {
    ActiveLowLeft,
    ActiveHighStart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FsyncPulseSpec {
    HalfFrameDuty,
    SingleBclkPulse,
    SingleSlotPulse,
    CustomBclks(u16),
}

impl FsyncPulseSpec {
    pub fn pulse_width_bclks(self, frame_bits: u16, slot_bits: u8) -> u16 {
        match self {
            Self::HalfFrameDuty => frame_bits / 2,
            Self::SingleBclkPulse => 1,
            Self::SingleSlotPulse => u16::from(slot_bits),
            Self::CustomBclks(width) => width,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DataDelayMode {
    ProtocolDefault,
    ExplicitBclks(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SilenceFillPolicy {
    Zero,
    CustomSample(i32),
}

impl SilenceFillPolicy {
    pub fn sample_value(self) -> i32 {
        match self {
            Self::Zero => 0,
            Self::CustomSample(val) => val,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PackingOverflowPolicy {
    Saturate,
    StrictReject,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MultiLaneInterleaveMode {
    SlotMajor,
    LaneMajor,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioBusConfig {
    pub protocol: SerialAudioProtocol,
    pub sample_rate_hz: u32,
    pub lane_count: u8,
    pub sample_bits: SampleBitWidth,
    pub slot_bits: SlotBitWidth,
    pub bit_order: BitOrder,
    pub data_delay: DataDelayMode,
    pub bclk_sample_edge: ClockEdge,
    pub fsync_polarity: FsyncPolarity,
    pub fsync_pulse: FsyncPulseSpec,
    pub max_bclk_hz: Option<u64>,
    pub mclk_hz: Option<u64>,
    pub silence_fill: SilenceFillPolicy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LaneSlotAddress {
    pub lane: u8,
    pub slot: u16,
}

impl LaneSlotAddress {
    pub fn new(lane: u8, slot: u16) -> Self {
        Self { lane, slot }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotAssignment {
    pub address: LaneSlotAddress,
    pub logical_channel: u16,
    pub muted: bool,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiLaneFrame {
    pub lane_words: BTreeMap<u8, Vec<u32>>,
    pub lane_bytes: BTreeMap<u8, Vec<u8>>,
    pub filled_silence_slots: BTreeSet<LaneSlotAddress>,
    pub muted_slots: BTreeSet<LaneSlotAddress>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockBudgetReport {
    pub sample_rate_hz: u32,
    pub slots_per_frame: u16,
    pub slot_bits: u8,
    pub frame_bits: u16,
    pub bclk_hz: u64,
    pub mclk_hz: Option<u64>,
    pub mclk_to_bclk_ratio: Option<u32>,
    pub frame_period_ns: u64,
    pub frame_period_ps: u128,
    pub slot_period_ps: u128,
    pub bclk_period_ps: u128,
    pub fsync_pulse_bclks: u16,
    pub fsync_pulse_ps: u128,
    pub data_delay_bclks: u8,
    pub lane_count: u8,
    pub active_slots: usize,
    pub total_slot_capacity: usize,
    pub active_payload_bps: u64,
    pub total_wire_bps: u64,
    pub slot_utilization_ppm: u32,
    pub bit_efficiency_ppm: u32,
    pub exceeds_max_bclk: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticCode {
    ConfigValid,
    UnmappedSlotsPresent,
    MutedChannelsPresent,
    MclkNonIntegerRatio,
    PaddingBitsOverhead,
    FsyncNonStandardPolarityForI2s,
    TightBclkHeadroom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticEntry {
    pub severity: DiagnosticSeverity,
    pub code: DiagnosticCode,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticReport {
    pub entries: Vec<DiagnosticEntry>,
    pub has_warnings: bool,
    pub has_errors: bool,
    pub summary_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiLaneSpecSnapshot {
    pub protocol_label_zh: String,
    pub sample_rate_hz: u32,
    pub lane_count: u8,
    pub slots_per_frame: u16,
    pub sample_bits: u8,
    pub slot_bits: u8,
    pub bclk_hz: u64,
    pub frame_bits: u16,
    pub fsync_pulse_bclks: u16,
    pub active_slot_count: usize,
    pub muted_slot_count: usize,
    pub unmapped_slot_count: usize,
    pub slot_table: BTreeMap<LaneSlotAddress, String>,
    pub channel_table: BTreeMap<u16, LaneSlotAddress>,
    pub budget: ClockBudgetReport,
    pub diagnostics: DiagnosticReport,
    pub fingerprint: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlotMapError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidLaneCount {
        lane_count: u8,
    },
    SampleWidthExceedsSlot {
        sample_bits: u8,
        slot_bits: u8,
    },
    InvalidFsyncPulseWidth {
        protocol_zh: &'static str,
        pulse_bclks: u16,
        frame_bits: u16,
    },
    InvalidDataDelay {
        protocol_zh: &'static str,
        delay_bclks: u8,
        max_allowed: u8,
    },
    InvalidMclkFrequency {
        mclk_hz: u64,
        bclk_hz: u64,
    },
    BclkExceedsLimit {
        bclk_hz: u64,
        max_bclk_hz: u64,
    },
    LaneOutOfBounds {
        lane: u8,
        lane_count: u8,
    },
    SlotOutOfBounds {
        slot: u16,
        slots_per_frame: u16,
    },
    SlotAddressConflict {
        address: LaneSlotAddress,
        existing_channel: u16,
        incoming_channel: u16,
    },
    LogicalChannelConflict {
        logical_channel: u16,
        existing_address: LaneSlotAddress,
        incoming_address: LaneSlotAddress,
    },
    ChannelCapacityExceeded {
        requested_channels: u16,
        total_capacity: usize,
    },
    UnknownLogicalChannel {
        logical_channel: u16,
    },
    SampleOutOfRange {
        sample: i32,
        sample_bits: u8,
        min_allowed: i32,
        max_allowed: i32,
    },
    FrameLaneMismatch {
        required_lanes: u8,
        actual_lanes: usize,
    },
    FrameSlotCountMismatch {
        lane: u8,
        required_slots: u16,
        actual_slots: usize,
    },
    EmptySlotLabel {
        address: LaneSlotAddress,
    },
}

impl fmt::Display for SlotMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率 {} Hz 超出允许范围（{} Hz 至 {} Hz）",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidLaneCount { lane_count } => write!(
                f,
                "数据线数量 {} 非法，必须在 1 至 {} 之间",
                lane_count, MAX_LANE_COUNT
            ),
            Self::SampleWidthExceedsSlot {
                sample_bits,
                slot_bits,
            } => write!(
                f,
                "采样位宽 {} 位不能大于时隙位宽 {} 位",
                sample_bits, slot_bits
            ),
            Self::InvalidFsyncPulseWidth {
                protocol_zh,
                pulse_bclks,
                frame_bits,
            } => write!(
                f,
                "协议 {} 的帧同步脉冲宽度 {} BCLK 非法（整帧位宽 {} BCLK）",
                protocol_zh, pulse_bclks, frame_bits
            ),
            Self::InvalidDataDelay {
                protocol_zh,
                delay_bclks,
                max_allowed,
            } => write!(
                f,
                "协议 {} 的数据延迟 {} BCLK 非法（允许上限 {} BCLK）",
                protocol_zh, delay_bclks, max_allowed
            ),
            Self::InvalidMclkFrequency { mclk_hz, bclk_hz } => write!(
                f,
                "主时钟 MCLK（{} Hz）非法，不得低于位时钟 BCLK（{} Hz）",
                mclk_hz, bclk_hz
            ),
            Self::BclkExceedsLimit {
                bclk_hz,
                max_bclk_hz,
            } => write!(
                f,
                "位时钟 BCLK（{} Hz）超出硬件预算上限（{} Hz）",
                bclk_hz, max_bclk_hz
            ),
            Self::LaneOutOfBounds { lane, lane_count } => write!(
                f,
                "数据线索引 {} 越界（可用数据线总数 {}）",
                lane, lane_count
            ),
            Self::SlotOutOfBounds {
                slot,
                slots_per_frame,
            } => write!(
                f,
                "时隙索引 {} 越界（每帧时隙总数 {}）",
                slot, slots_per_frame
            ),
            Self::SlotAddressConflict {
                address,
                existing_channel,
                incoming_channel,
            } => write!(
                f,
                "时隙冲突：数据线 {} 时隙 {} 已绑定逻辑通道 {}，无法重复绑定逻辑通道 {}",
                address.lane, address.slot, existing_channel, incoming_channel
            ),
            Self::LogicalChannelConflict {
                logical_channel,
                existing_address,
                incoming_address,
            } => write!(
                f,
                "逻辑通道冲突：通道 {} 已映射至数据线 {} 时隙 {}，无法重复映射至数据线 {} 时隙 {}",
                logical_channel,
                existing_address.lane,
                existing_address.slot,
                incoming_address.lane,
                incoming_address.slot
            ),
            Self::ChannelCapacityExceeded {
                requested_channels,
                total_capacity,
            } => write!(
                f,
                "请求通道数 {} 超出多数据线总时隙容量 {}",
                requested_channels, total_capacity
            ),
            Self::UnknownLogicalChannel { logical_channel } => {
                write!(f, "未找到逻辑通道 {} 的时隙映射", logical_channel)
            }
            Self::SampleOutOfRange {
                sample,
                sample_bits,
                min_allowed,
                max_allowed,
            } => write!(
                f,
                "采样值 {} 超出 {} 位有符号范围（{} 至 {}）",
                sample, sample_bits, min_allowed, max_allowed
            ),
            Self::FrameLaneMismatch {
                required_lanes,
                actual_lanes,
            } => write!(
                f,
                "帧数据线数量不匹配：期望 {} 条，实际 {} 条",
                required_lanes, actual_lanes
            ),
            Self::FrameSlotCountMismatch {
                lane,
                required_slots,
                actual_slots,
            } => write!(
                f,
                "数据线 {} 的帧时隙数量不匹配：期望 {} 个，实际 {} 个",
                lane, required_slots, actual_slots
            ),
            Self::EmptySlotLabel { address } => write!(
                f,
                "数据线 {} 时隙 {} 的标签不能为空",
                address.lane, address.slot
            ),
        }
    }
}

impl std::error::Error for SlotMapError {}

pub fn compute_frame_bits(protocol: SerialAudioProtocol, slot_bits: SlotBitWidth) -> u16 {
    protocol.slots_per_frame() * u16::from(slot_bits.bits())
}

pub fn compute_bclk_hz(
    sample_rate_hz: u32,
    protocol: SerialAudioProtocol,
    slot_bits: SlotBitWidth,
) -> u64 {
    u64::from(sample_rate_hz) * u64::from(compute_frame_bits(protocol, slot_bits))
}

pub fn resolve_data_delay_bclks(config: &AudioBusConfig) -> Result<u8, SlotMapError> {
    match config.data_delay {
        DataDelayMode::ProtocolDefault => Ok(config
            .protocol
            .default_data_delay_bclks(config.slot_bits, config.sample_bits)),
        DataDelayMode::ExplicitBclks(delay) => {
            if config.protocol == SerialAudioProtocol::RightJustified {
                let required_delay = config
                    .slot_bits
                    .bits()
                    .saturating_sub(config.sample_bits.bits());
                if delay != required_delay {
                    return Err(SlotMapError::InvalidDataDelay {
                        protocol_zh: config.protocol.label_zh(),
                        delay_bclks: delay,
                        max_allowed: required_delay,
                    });
                }
                return Ok(delay);
            }
            if delay > MAX_EXPLICIT_DELAY_BCLKS {
                return Err(SlotMapError::InvalidDataDelay {
                    protocol_zh: config.protocol.label_zh(),
                    delay_bclks: delay,
                    max_allowed: MAX_EXPLICIT_DELAY_BCLKS,
                });
            }
            Ok(delay)
        }
    }
}

pub fn validate_bus_config(config: &AudioBusConfig) -> Result<(), SlotMapError> {
    if config.sample_rate_hz < MIN_SAMPLE_RATE_HZ || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(SlotMapError::InvalidSampleRate {
            sample_rate_hz: config.sample_rate_hz,
        });
    }
    if config.lane_count == 0 || config.lane_count > MAX_LANE_COUNT {
        return Err(SlotMapError::InvalidLaneCount {
            lane_count: config.lane_count,
        });
    }
    if config.sample_bits.bits() > config.slot_bits.bits() {
        return Err(SlotMapError::SampleWidthExceedsSlot {
            sample_bits: config.sample_bits.bits(),
            slot_bits: config.slot_bits.bits(),
        });
    }

    let frame_bits = compute_frame_bits(config.protocol, config.slot_bits);
    let pulse_bclks = config
        .fsync_pulse
        .pulse_width_bclks(frame_bits, config.slot_bits.bits());

    if config.protocol.is_tdm() {
        if pulse_bclks == 0 || pulse_bclks >= frame_bits {
            return Err(SlotMapError::InvalidFsyncPulseWidth {
                protocol_zh: config.protocol.label_zh(),
                pulse_bclks,
                frame_bits,
            });
        }
    } else if pulse_bclks != frame_bits / 2 {
        return Err(SlotMapError::InvalidFsyncPulseWidth {
            protocol_zh: config.protocol.label_zh(),
            pulse_bclks,
            frame_bits,
        });
    }

    let _ = resolve_data_delay_bclks(config)?;

    let bclk_hz = compute_bclk_hz(config.sample_rate_hz, config.protocol, config.slot_bits);
    if let Some(max_bclk_hz) = config.max_bclk_hz
        && bclk_hz > max_bclk_hz
    {
        return Err(SlotMapError::BclkExceedsLimit {
            bclk_hz,
            max_bclk_hz,
        });
    }

    if let Some(mclk_hz) = config.mclk_hz
        && (mclk_hz == 0 || mclk_hz < bclk_hz)
    {
        return Err(SlotMapError::InvalidMclkFrequency { mclk_hz, bclk_hz });
    }

    let silence_sample = config.silence_fill.sample_value();
    let _ = clamp_or_validate_sample(
        silence_sample,
        config.sample_bits,
        PackingOverflowPolicy::StrictReject,
    )?;

    Ok(())
}

pub fn sign_extend_sample(raw: u32, sample_bits: SampleBitWidth) -> i32 {
    match sample_bits {
        SampleBitWidth::Bits16 => i32::from((raw & 0xffff) as u16 as i16),
        SampleBitWidth::Bits24 => {
            let masked = raw & 0x00ff_ffff;
            ((masked << 8) as i32) >> 8
        }
        SampleBitWidth::Bits32 => raw as i32,
    }
}

pub fn clamp_or_validate_sample(
    sample: i32,
    sample_bits: SampleBitWidth,
    policy: PackingOverflowPolicy,
) -> Result<i32, SlotMapError> {
    let min_allowed = sample_bits.min_signed();
    let max_allowed = sample_bits.max_signed();
    if sample >= min_allowed && sample <= max_allowed {
        return Ok(sample);
    }
    match policy {
        PackingOverflowPolicy::Saturate => Ok(sample.clamp(min_allowed, max_allowed)),
        PackingOverflowPolicy::StrictReject => Err(SlotMapError::SampleOutOfRange {
            sample,
            sample_bits: sample_bits.bits(),
            min_allowed,
            max_allowed,
        }),
    }
}

fn reverse_lower_bits(value: u32, bit_width: u8) -> u32 {
    let reversed_all = value.reverse_bits();
    let shift = 32_u32.saturating_sub(u32::from(bit_width));
    reversed_all >> shift
}

pub fn pack_slot_word(
    sample: i32,
    sample_bits: SampleBitWidth,
    slot_bits: SlotBitWidth,
    protocol: SerialAudioProtocol,
    bit_order: BitOrder,
    policy: PackingOverflowPolicy,
) -> Result<u32, SlotMapError> {
    if sample_bits.bits() > slot_bits.bits() {
        return Err(SlotMapError::SampleWidthExceedsSlot {
            sample_bits: sample_bits.bits(),
            slot_bits: slot_bits.bits(),
        });
    }

    let normalized = clamp_or_validate_sample(sample, sample_bits, policy)?;
    let raw_sample = (normalized as u32) & sample_bits.mask_u32();
    let padding_bits = u32::from(slot_bits.bits() - sample_bits.bits());

    let aligned = match protocol {
        SerialAudioProtocol::RightJustified => raw_sample,
        SerialAudioProtocol::StandardI2s
        | SerialAudioProtocol::LeftJustified
        | SerialAudioProtocol::Tdm4
        | SerialAudioProtocol::Tdm8
        | SerialAudioProtocol::Tdm16
        | SerialAudioProtocol::Tdm32 => raw_sample << padding_bits,
    } & slot_bits.mask_u32();

    let ordered = match bit_order {
        BitOrder::MsbFirst => aligned,
        BitOrder::LsbFirst => reverse_lower_bits(aligned, slot_bits.bits()),
    };

    Ok(ordered)
}

pub fn unpack_slot_word(
    word: u32,
    sample_bits: SampleBitWidth,
    slot_bits: SlotBitWidth,
    protocol: SerialAudioProtocol,
    bit_order: BitOrder,
) -> Result<i32, SlotMapError> {
    if sample_bits.bits() > slot_bits.bits() {
        return Err(SlotMapError::SampleWidthExceedsSlot {
            sample_bits: sample_bits.bits(),
            slot_bits: slot_bits.bits(),
        });
    }

    let masked_word = word & slot_bits.mask_u32();
    let msb_aligned_word = match bit_order {
        BitOrder::MsbFirst => masked_word,
        BitOrder::LsbFirst => reverse_lower_bits(masked_word, slot_bits.bits()),
    };

    let padding_bits = u32::from(slot_bits.bits() - sample_bits.bits());
    let raw_sample = match protocol {
        SerialAudioProtocol::RightJustified => msb_aligned_word & sample_bits.mask_u32(),
        SerialAudioProtocol::StandardI2s
        | SerialAudioProtocol::LeftJustified
        | SerialAudioProtocol::Tdm4
        | SerialAudioProtocol::Tdm8
        | SerialAudioProtocol::Tdm16
        | SerialAudioProtocol::Tdm32 => (msb_aligned_word >> padding_bits) & sample_bits.mask_u32(),
    };

    Ok(sign_extend_sample(raw_sample, sample_bits))
}

fn encode_word_bytes(word: u32, slot_bits: SlotBitWidth, out: &mut Vec<u8>) {
    match slot_bits {
        SlotBitWidth::Bits16 => {
            let bytes = (word as u16).to_be_bytes();
            out.extend_from_slice(&bytes);
        }
        SlotBitWidth::Bits24 => {
            out.push(((word >> 16) & 0xff) as u8);
            out.push(((word >> 8) & 0xff) as u8);
            out.push((word & 0xff) as u8);
        }
        SlotBitWidth::Bits32 => {
            let bytes = word.to_be_bytes();
            out.extend_from_slice(&bytes);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiLaneSlotMap {
    config: AudioBusConfig,
    by_address: BTreeMap<LaneSlotAddress, SlotAssignment>,
    by_channel: BTreeMap<u16, LaneSlotAddress>,
}

impl MultiLaneSlotMap {
    pub fn new(config: AudioBusConfig) -> Result<Self, SlotMapError> {
        validate_bus_config(&config)?;
        Ok(Self {
            config,
            by_address: BTreeMap::new(),
            by_channel: BTreeMap::new(),
        })
    }

    pub fn build_interleaved(
        config: AudioBusConfig,
        channel_count: u16,
        mode: MultiLaneInterleaveMode,
    ) -> Result<Self, SlotMapError> {
        let mut map = Self::new(config)?;
        let capacity = map.total_slot_capacity();
        if usize::from(channel_count) > capacity {
            return Err(SlotMapError::ChannelCapacityExceeded {
                requested_channels: channel_count,
                total_capacity: capacity,
            });
        }

        let lanes = u16::from(map.config.lane_count);
        let slots = map.config.protocol.slots_per_frame();

        for ch in 0..channel_count {
            let (lane, slot) = match mode {
                MultiLaneInterleaveMode::SlotMajor => ((ch / slots) as u8, ch % slots),
                MultiLaneInterleaveMode::LaneMajor => ((ch % lanes) as u8, ch / lanes),
            };
            let address = LaneSlotAddress::new(lane, slot);
            map.assign_slot(SlotAssignment {
                address,
                logical_channel: ch,
                muted: false,
                label: format!("通道-{}-线{}-槽{}", ch, lane, slot),
            })?;
        }

        Ok(map)
    }

    pub fn config(&self) -> &AudioBusConfig {
        &self.config
    }

    pub fn total_slot_capacity(&self) -> usize {
        usize::from(self.config.lane_count) * usize::from(self.config.protocol.slots_per_frame())
    }

    pub fn active_slot_count(&self) -> usize {
        self.by_address.len()
    }

    pub fn muted_slot_count(&self) -> usize {
        self.by_address.values().filter(|item| item.muted).count()
    }

    pub fn assignments(&self) -> &BTreeMap<LaneSlotAddress, SlotAssignment> {
        &self.by_address
    }

    pub fn assignment_at(&self, address: LaneSlotAddress) -> Option<&SlotAssignment> {
        self.by_address.get(&address)
    }

    pub fn address_for_channel(&self, logical_channel: u16) -> Option<LaneSlotAddress> {
        self.by_channel.get(&logical_channel).copied()
    }

    pub fn unmapped_addresses(&self) -> BTreeSet<LaneSlotAddress> {
        let mut unmapped = BTreeSet::new();
        let slots = self.config.protocol.slots_per_frame();
        for lane in 0..self.config.lane_count {
            for slot in 0..slots {
                let addr = LaneSlotAddress::new(lane, slot);
                if !self.by_address.contains_key(&addr) {
                    unmapped.insert(addr);
                }
            }
        }
        unmapped
    }

    pub fn assign_slot(&mut self, assignment: SlotAssignment) -> Result<(), SlotMapError> {
        if assignment.address.lane >= self.config.lane_count {
            return Err(SlotMapError::LaneOutOfBounds {
                lane: assignment.address.lane,
                lane_count: self.config.lane_count,
            });
        }
        let slots_per_frame = self.config.protocol.slots_per_frame();
        if assignment.address.slot >= slots_per_frame {
            return Err(SlotMapError::SlotOutOfBounds {
                slot: assignment.address.slot,
                slots_per_frame,
            });
        }
        if assignment.label.trim().is_empty() {
            return Err(SlotMapError::EmptySlotLabel {
                address: assignment.address,
            });
        }
        if let Some(existing) = self.by_address.get(&assignment.address) {
            return Err(SlotMapError::SlotAddressConflict {
                address: assignment.address,
                existing_channel: existing.logical_channel,
                incoming_channel: assignment.logical_channel,
            });
        }
        if let Some(&existing_address) = self.by_channel.get(&assignment.logical_channel) {
            return Err(SlotMapError::LogicalChannelConflict {
                logical_channel: assignment.logical_channel,
                existing_address,
                incoming_address: assignment.address,
            });
        }

        self.by_channel
            .insert(assignment.logical_channel, assignment.address);
        self.by_address.insert(assignment.address, assignment);
        Ok(())
    }

    pub fn unassign_slot(&mut self, address: LaneSlotAddress) -> Option<SlotAssignment> {
        let removed = self.by_address.remove(&address)?;
        self.by_channel.remove(&removed.logical_channel);
        Some(removed)
    }

    pub fn set_channel_muted(
        &mut self,
        logical_channel: u16,
        muted: bool,
    ) -> Result<(), SlotMapError> {
        let Some(&address) = self.by_channel.get(&logical_channel) else {
            return Err(SlotMapError::UnknownLogicalChannel { logical_channel });
        };
        if let Some(entry) = self.by_address.get_mut(&address) {
            entry.muted = muted;
        }
        Ok(())
    }

    pub fn pack_multilane_frame(
        &self,
        channel_samples: &BTreeMap<u16, i32>,
        policy: PackingOverflowPolicy,
    ) -> Result<MultiLaneFrame, SlotMapError> {
        for &ch in channel_samples.keys() {
            if !self.by_channel.contains_key(&ch) {
                return Err(SlotMapError::UnknownLogicalChannel {
                    logical_channel: ch,
                });
            }
        }

        let silence_word = pack_slot_word(
            self.config.silence_fill.sample_value(),
            self.config.sample_bits,
            self.config.slot_bits,
            self.config.protocol,
            self.config.bit_order,
            PackingOverflowPolicy::StrictReject,
        )?;

        let slots_per_frame = self.config.protocol.slots_per_frame();
        let bytes_per_slot = self.config.slot_bits.byte_len();
        let mut lane_words = BTreeMap::new();
        let mut lane_bytes = BTreeMap::new();
        let mut filled_silence_slots = BTreeSet::new();
        let mut muted_slots = BTreeSet::new();

        for lane in 0..self.config.lane_count {
            let mut words = Vec::with_capacity(usize::from(slots_per_frame));
            let mut bytes = Vec::with_capacity(usize::from(slots_per_frame) * bytes_per_slot);

            for slot in 0..slots_per_frame {
                let addr = LaneSlotAddress::new(lane, slot);
                let word = match self.by_address.get(&addr) {
                    None => {
                        filled_silence_slots.insert(addr);
                        silence_word
                    }
                    Some(assignment) if assignment.muted => {
                        muted_slots.insert(addr);
                        filled_silence_slots.insert(addr);
                        silence_word
                    }
                    Some(assignment) => match channel_samples.get(&assignment.logical_channel) {
                        Some(&sample) => pack_slot_word(
                            sample,
                            self.config.sample_bits,
                            self.config.slot_bits,
                            self.config.protocol,
                            self.config.bit_order,
                            policy,
                        )?,
                        None => {
                            filled_silence_slots.insert(addr);
                            silence_word
                        }
                    },
                };
                words.push(word);
                encode_word_bytes(word, self.config.slot_bits, &mut bytes);
            }

            lane_words.insert(lane, words);
            lane_bytes.insert(lane, bytes);
        }

        Ok(MultiLaneFrame {
            lane_words,
            lane_bytes,
            filled_silence_slots,
            muted_slots,
        })
    }

    pub fn unpack_multilane_frame(
        &self,
        frame: &MultiLaneFrame,
    ) -> Result<BTreeMap<u16, i32>, SlotMapError> {
        if frame.lane_words.len() != usize::from(self.config.lane_count) {
            return Err(SlotMapError::FrameLaneMismatch {
                required_lanes: self.config.lane_count,
                actual_lanes: frame.lane_words.len(),
            });
        }

        let slots_per_frame = self.config.protocol.slots_per_frame();
        for lane in 0..self.config.lane_count {
            let Some(words) = frame.lane_words.get(&lane) else {
                return Err(SlotMapError::FrameLaneMismatch {
                    required_lanes: self.config.lane_count,
                    actual_lanes: frame.lane_words.len(),
                });
            };
            if words.len() != usize::from(slots_per_frame) {
                return Err(SlotMapError::FrameSlotCountMismatch {
                    lane,
                    required_slots: slots_per_frame,
                    actual_slots: words.len(),
                });
            }
        }

        let mut unpacked = BTreeMap::new();
        for (&addr, assignment) in &self.by_address {
            if let Some(words) = frame.lane_words.get(&addr.lane)
                && let Some(&word) = words.get(usize::from(addr.slot))
            {
                let sample = unpack_slot_word(
                    word,
                    self.config.sample_bits,
                    self.config.slot_bits,
                    self.config.protocol,
                    self.config.bit_order,
                )?;
                unpacked.insert(assignment.logical_channel, sample);
            }
        }

        Ok(unpacked)
    }

    pub fn clock_budget(&self) -> ClockBudgetReport {
        let slots_per_frame = self.config.protocol.slots_per_frame();
        let slot_bits = self.config.slot_bits.bits();
        let frame_bits = compute_frame_bits(self.config.protocol, self.config.slot_bits);
        let bclk_hz = compute_bclk_hz(
            self.config.sample_rate_hz,
            self.config.protocol,
            self.config.slot_bits,
        );
        let mclk_to_bclk_ratio = self.config.mclk_hz.and_then(|mclk| {
            if bclk_hz > 0 && mclk.is_multiple_of(bclk_hz) {
                u32::try_from(mclk / bclk_hz).ok()
            } else {
                None
            }
        });

        let sample_rate_u128 = u128::from(self.config.sample_rate_hz);
        let frame_period_ps = PICOSECONDS_PER_SECOND / sample_rate_u128;
        let frame_period_ns = (frame_period_ps / 1_000) as u64;
        let slot_period_ps = frame_period_ps / u128::from(slots_per_frame);
        let bclk_period_ps = PICOSECONDS_PER_SECOND / u128::from(bclk_hz);

        let fsync_pulse_bclks = self
            .config
            .fsync_pulse
            .pulse_width_bclks(frame_bits, slot_bits);
        let fsync_pulse_ps = bclk_period_ps * u128::from(fsync_pulse_bclks);
        let data_delay_bclks = match resolve_data_delay_bclks(&self.config) {
            Ok(delay) => delay,
            Err(_) => 0,
        };

        let active_slots = self.active_slot_count();
        let total_slot_capacity = self.total_slot_capacity();
        let unmuted_slots = active_slots.saturating_sub(self.muted_slot_count());
        let active_payload_bps = (unmuted_slots as u64)
            * u64::from(self.config.sample_rate_hz)
            * u64::from(self.config.sample_bits.bits());
        let total_wire_bps = bclk_hz * u64::from(self.config.lane_count);

        let slot_utilization_ppm = if total_slot_capacity == 0 {
            0
        } else {
            ((active_slots as u64 * 1_000_000) / (total_slot_capacity as u64)) as u32
        };
        let bit_efficiency_ppm =
            ((u64::from(self.config.sample_bits.bits()) * 1_000_000) / u64::from(slot_bits)) as u32;
        let exceeds_max_bclk = self.config.max_bclk_hz.is_some_and(|limit| bclk_hz > limit);

        ClockBudgetReport {
            sample_rate_hz: self.config.sample_rate_hz,
            slots_per_frame,
            slot_bits,
            frame_bits,
            bclk_hz,
            mclk_hz: self.config.mclk_hz,
            mclk_to_bclk_ratio,
            frame_period_ns,
            frame_period_ps,
            slot_period_ps,
            bclk_period_ps,
            fsync_pulse_bclks,
            fsync_pulse_ps,
            data_delay_bclks,
            lane_count: self.config.lane_count,
            active_slots,
            total_slot_capacity,
            active_payload_bps,
            total_wire_bps,
            slot_utilization_ppm,
            bit_efficiency_ppm,
            exceeds_max_bclk,
        }
    }

    pub fn diagnose(&self) -> DiagnosticReport {
        let budget = self.clock_budget();
        let mut entries = Vec::new();

        let unmapped_count = self
            .total_slot_capacity()
            .saturating_sub(self.active_slot_count());
        if unmapped_count > 0 {
            entries.push(DiagnosticEntry {
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::UnmappedSlotsPresent,
                message: format!(
                    "存在 {} 个未映射时隙，打包帧时将自动填充静音字",
                    unmapped_count
                ),
            });
        }

        let muted_count = self.muted_slot_count();
        if muted_count > 0 {
            entries.push(DiagnosticEntry {
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::MutedChannelsPresent,
                message: format!(
                    "当前有 {} 个已映射通道处于静音状态，输出将替换为静音字",
                    muted_count
                ),
            });
        }

        if let Some(mclk_hz) = self.config.mclk_hz
            && !mclk_hz.is_multiple_of(budget.bclk_hz)
        {
            entries.push(DiagnosticEntry {
                severity: DiagnosticSeverity::Warning,
                code: DiagnosticCode::MclkNonIntegerRatio,
                message: format!(
                    "主时钟 MCLK（{} Hz）不是位时钟 BCLK（{} Hz）的整数倍，可能引入分频抖动",
                    mclk_hz, budget.bclk_hz
                ),
            });
        }

        if self.config.sample_bits.bits() < self.config.slot_bits.bits() {
            let pad = self.config.slot_bits.bits() - self.config.sample_bits.bits();
            entries.push(DiagnosticEntry {
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::PaddingBitsOverhead,
                message: format!(
                    "每时隙存在 {} 位填充开销（{} 位采样装入 {} 位时隙）",
                    pad,
                    self.config.sample_bits.bits(),
                    self.config.slot_bits.bits()
                ),
            });
        }

        if self.config.protocol == SerialAudioProtocol::StandardI2s
            && self.config.fsync_polarity != FsyncPolarity::ActiveLowLeft
        {
            entries.push(DiagnosticEntry {
                severity: DiagnosticSeverity::Warning,
                code: DiagnosticCode::FsyncNonStandardPolarityForI2s,
                message: String::from(
                    "标准 I2S 协议常规采用低电平表示左声道，当前字选择极性与常规配置相反",
                ),
            });
        }

        if let Some(max_bclk_hz) = self.config.max_bclk_hz
            && budget.bclk_hz * 10 >= max_bclk_hz * 9
        {
            entries.push(DiagnosticEntry {
                severity: DiagnosticSeverity::Warning,
                code: DiagnosticCode::TightBclkHeadroom,
                message: format!(
                    "位时钟 BCLK（{} Hz）已达硬件上限（{} Hz）的 90% 以上，时序裕量偏紧",
                    budget.bclk_hz, max_bclk_hz
                ),
            });
        }

        if entries.is_empty() {
            entries.push(DiagnosticEntry {
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::ConfigValid,
                message: format!(
                    "多数据线 {} 规范校验通过，所有 {} 个时隙均已满载且无告警",
                    self.config.protocol.label_zh(),
                    self.total_slot_capacity()
                ),
            });
        }

        let has_warnings = entries
            .iter()
            .any(|item| item.severity == DiagnosticSeverity::Warning);
        let has_errors = entries
            .iter()
            .any(|item| item.severity == DiagnosticSeverity::Error);

        let summary_zh = if has_errors {
            format!("诊断完成：发现 {} 项记录，存在严重错误", entries.len())
        } else if has_warnings {
            format!(
                "诊断完成：发现 {} 项记录，存在时序或极性告警",
                entries.len()
            )
        } else {
            format!("诊断完成：共 {} 项提示，整体规范状态正常", entries.len())
        };

        DiagnosticReport {
            entries,
            has_warnings,
            has_errors,
            summary_zh,
        }
    }

    pub fn snapshot(&self) -> MultiLaneSpecSnapshot {
        let budget = self.clock_budget();
        let diagnostics = self.diagnose();

        let mut slot_table = BTreeMap::new();
        for (&addr, item) in &self.by_address {
            let mute_tag = if item.muted { "静音" } else { "启用" };
            slot_table.insert(
                addr,
                format!("ch:{}|{}|{}", item.logical_channel, mute_tag, item.label),
            );
        }

        let channel_table = self.by_channel.clone();
        let active_slot_count = self.active_slot_count();
        let muted_slot_count = self.muted_slot_count();
        let unmapped_slot_count = self.total_slot_capacity().saturating_sub(active_slot_count);

        let fingerprint = self.compute_fingerprint(&budget);

        MultiLaneSpecSnapshot {
            protocol_label_zh: String::from(self.config.protocol.label_zh()),
            sample_rate_hz: self.config.sample_rate_hz,
            lane_count: self.config.lane_count,
            slots_per_frame: budget.slots_per_frame,
            sample_bits: self.config.sample_bits.bits(),
            slot_bits: self.config.slot_bits.bits(),
            bclk_hz: budget.bclk_hz,
            frame_bits: budget.frame_bits,
            fsync_pulse_bclks: budget.fsync_pulse_bclks,
            active_slot_count,
            muted_slot_count,
            unmapped_slot_count,
            slot_table,
            channel_table,
            budget,
            diagnostics,
            fingerprint,
        }
    }

    fn compute_fingerprint(&self, budget: &ClockBudgetReport) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        let feed_bytes = |state: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *state ^= u64::from(b);
                *state = state.wrapping_mul(FNV1A_PRIME);
            }
        };

        feed_bytes(&mut hash, &[self.config.protocol.tag_id()]);
        feed_bytes(&mut hash, &self.config.sample_rate_hz.to_le_bytes());
        feed_bytes(&mut hash, &[self.config.lane_count]);
        feed_bytes(&mut hash, &[self.config.sample_bits.bits()]);
        feed_bytes(&mut hash, &[self.config.slot_bits.bits()]);
        feed_bytes(&mut hash, &budget.bclk_hz.to_le_bytes());
        feed_bytes(&mut hash, &budget.fsync_pulse_bclks.to_le_bytes());
        feed_bytes(&mut hash, &[budget.data_delay_bclks]);

        let bit_order_tag: u8 = match self.config.bit_order {
            BitOrder::MsbFirst => 1,
            BitOrder::LsbFirst => 2,
        };
        let edge_tag: u8 = match self.config.bclk_sample_edge {
            ClockEdge::Rising => 1,
            ClockEdge::Falling => 2,
        };
        let polarity_tag: u8 = match self.config.fsync_polarity {
            FsyncPolarity::ActiveLowLeft => 1,
            FsyncPolarity::ActiveHighStart => 2,
        };
        feed_bytes(&mut hash, &[bit_order_tag, edge_tag, polarity_tag]);
        feed_bytes(
            &mut hash,
            &self.config.silence_fill.sample_value().to_le_bytes(),
        );

        for (&addr, item) in &self.by_address {
            feed_bytes(&mut hash, &[addr.lane]);
            feed_bytes(&mut hash, &addr.slot.to_le_bytes());
            feed_bytes(&mut hash, &item.logical_channel.to_le_bytes());
            feed_bytes(&mut hash, &[u8::from(item.muted)]);
            feed_bytes(&mut hash, item.label.as_bytes());
            feed_bytes(&mut hash, &[0xff]);
        }

        hash
    }
}

#[cfg(test)]
mod tests;
