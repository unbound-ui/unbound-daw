use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const RPN_MSB_CC: u8 = 101;
const RPN_LSB_CC: u8 = 100;
const DATA_ENTRY_MSB_CC: u8 = 6;
const DATA_ENTRY_LSB_CC: u8 = 38;
const RPN_TUNING_MSB: u8 = 0x00;
const RPN_FINE_TUNING_LSB: u8 = 0x01;
const RPN_COARSE_TUNING_LSB: u8 = 0x02;
const RPN_NULL_BYTE: u8 = 0x7F;
const MAX_DATA_7BIT: u8 = 0x7F;
const MAX_DATA_14BIT: u16 = 0x3FFF;
const ZERO_CENTER_14BIT: u16 = 0x2000;
const ZERO_CENTER_7BIT: u8 = 0x40;
const MIN_COARSE_SEMITONES: i8 = -64;
const MAX_COARSE_SEMITONES: i8 = 63;
const MAX_CHANNEL: u8 = 15;
const CENTS_PER_SEMITONE: f64 = 100.0;
const FINE_RANGE_HALF_STEPS: f64 = 8192.0;

#[derive(Debug, Clone, PartialEq)]
pub enum RpnTuningError {
    InvalidChannel {
        channel: u8,
    },
    InvalidDataByte {
        field: &'static str,
        value: u8,
    },
    InvalidData14Bit {
        value: u16,
    },
    InvalidCoarseSemitones {
        semitones: i8,
    },
    InvalidFineCents {
        cents_bits: u64,
    },
    InvalidController {
        controller: u8,
    },
    UnsupportedRpnAddress {
        msb: u8,
        lsb: u8,
    },
    OrphanDataEntry {
        channel: u8,
        controller: u8,
    },
    IncompleteRpnSelection {
        channel: u8,
    },
    CoarseNonZeroLsb {
        channel: u8,
        lsb: u8,
    },
    UnclosedRpnSelection {
        channel: u8,
        msb: u8,
        lsb: u8,
    },
    IncompleteZeroReset {
        channel: u8,
        reason: &'static str,
    },
    NonMonotonicTick {
        channel: u8,
        previous_tick: u64,
        current_tick: u64,
    },
}

impl fmt::Display for RpnTuningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道号越界：{}，允许范围为 0..=15", channel)
            }
            Self::InvalidDataByte { field, value } => {
                write!(
                    f,
                    "MIDI 7 位数据字节越界（{}）：{}，允许范围为 0..=127",
                    field, value
                )
            }
            Self::InvalidData14Bit { value } => {
                write!(f, "MIDI 14 位数据越界：{}，允许范围为 0..=16383", value)
            }
            Self::InvalidCoarseSemitones { semitones } => {
                write!(f, "粗调半音偏移越界：{}，允许范围为 -64..=63", semitones)
            }
            Self::InvalidFineCents { cents_bits } => {
                write!(
                    f,
                    "细调音分值无效或越界（位模式 0x{:016x}），允许范围为 -100.0..=+100.0",
                    cents_bits
                )
            }
            Self::InvalidController { controller } => {
                write!(
                    f,
                    "不支持的控制器编号：CC{}，仅允许 CC101/CC100/CC6/CC38",
                    controller
                )
            }
            Self::UnsupportedRpnAddress { msb, lsb } => {
                write!(
                    f,
                    "不支持的 RPN 调音地址：{}/{}，仅允许 0/1（细调）、0/2（粗调）或 127/127（空复位）",
                    msb, lsb
                )
            }
            Self::OrphanDataEntry {
                channel,
                controller,
            } => {
                write!(
                    f,
                    "通道 {} 收到孤立数据输入 CC{}，当前未选中有效 RPN 调音参数",
                    channel, controller
                )
            }
            Self::IncompleteRpnSelection { channel } => {
                write!(f, "通道 {} 的 RPN 选择不完整，缺少 CC101 或 CC100", channel)
            }
            Self::CoarseNonZeroLsb { channel, lsb } => {
                write!(
                    f,
                    "通道 {} 粗调 RPN 0/2 收到非零 CC38 低位字节：{}，严格零位规范要求为 0",
                    channel, lsb
                )
            }
            Self::UnclosedRpnSelection { channel, msb, lsb } => {
                write!(
                    f,
                    "通道 {} 结束时未关闭 RPN {}/{}，缺少 RPN Null（127/127）收尾",
                    channel, msb, lsb
                )
            }
            Self::IncompleteZeroReset { channel, reason } => {
                write!(f, "通道 {} 的 14 位零位复位校验失败：{}", channel, reason)
            }
            Self::NonMonotonicTick {
                channel,
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "通道 {} 事件 tick 非单调：前一 tick={}，当前 tick={}",
                    channel, previous_tick, current_tick
                )
            }
        }
    }
}

impl Error for RpnTuningError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RpnTuningTarget {
    FineTuning,
    CoarseTuning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RpnAddress {
    msb: u8,
    lsb: u8,
}

impl RpnAddress {
    pub fn new(msb: u8, lsb: u8) -> Result<Self, RpnTuningError> {
        validate_7bit("RPN MSB", msb)?;
        validate_7bit("RPN LSB", lsb)?;
        Ok(Self { msb, lsb })
    }

    pub fn fine_tuning() -> Self {
        Self {
            msb: RPN_TUNING_MSB,
            lsb: RPN_FINE_TUNING_LSB,
        }
    }

    pub fn coarse_tuning() -> Self {
        Self {
            msb: RPN_TUNING_MSB,
            lsb: RPN_COARSE_TUNING_LSB,
        }
    }

    pub fn null() -> Self {
        Self {
            msb: RPN_NULL_BYTE,
            lsb: RPN_NULL_BYTE,
        }
    }

    pub fn msb(&self) -> u8 {
        self.msb
    }

    pub fn lsb(&self) -> u8 {
        self.lsb
    }

    pub fn is_null(&self) -> bool {
        self.msb == RPN_NULL_BYTE && self.lsb == RPN_NULL_BYTE
    }

    pub fn target(&self) -> Result<Option<RpnTuningTarget>, RpnTuningError> {
        if self.is_null() {
            return Ok(None);
        }
        if self.msb == RPN_TUNING_MSB && self.lsb == RPN_FINE_TUNING_LSB {
            return Ok(Some(RpnTuningTarget::FineTuning));
        }
        if self.msb == RPN_TUNING_MSB && self.lsb == RPN_COARSE_TUNING_LSB {
            return Ok(Some(RpnTuningTarget::CoarseTuning));
        }
        Err(RpnTuningError::UnsupportedRpnAddress {
            msb: self.msb,
            lsb: self.lsb,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RpnDataEntry14Bit {
    msb: u8,
    lsb: u8,
}

impl RpnDataEntry14Bit {
    pub fn new(msb: u8, lsb: u8) -> Result<Self, RpnTuningError> {
        validate_7bit("Data Entry MSB", msb)?;
        validate_7bit("Data Entry LSB", lsb)?;
        Ok(Self { msb, lsb })
    }

    pub fn from_u14(value: u16) -> Result<Self, RpnTuningError> {
        if value > MAX_DATA_14BIT {
            return Err(RpnTuningError::InvalidData14Bit { value });
        }
        let msb = ((value >> 7) & u16::from(MAX_DATA_7BIT)) as u8;
        let lsb = (value & u16::from(MAX_DATA_7BIT)) as u8;
        Ok(Self { msb, lsb })
    }

    pub fn zero_center() -> Self {
        Self {
            msb: ZERO_CENTER_7BIT,
            lsb: 0,
        }
    }

    pub fn msb(&self) -> u8 {
        self.msb
    }

    pub fn lsb(&self) -> u8 {
        self.lsb
    }

    pub fn to_u14(&self) -> u16 {
        (u16::from(self.msb) << 7) | u16::from(self.lsb)
    }

    pub fn is_zero_center(&self) -> bool {
        self.to_u14() == ZERO_CENTER_14BIT
    }

    pub fn has_zero_lsb(&self) -> bool {
        self.lsb == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CoarseTuningValue {
    raw_msb: u8,
    raw_lsb: u8,
}

impl CoarseTuningValue {
    pub fn zero() -> Self {
        Self {
            raw_msb: ZERO_CENTER_7BIT,
            raw_lsb: 0,
        }
    }

    pub fn from_semitones(semitones: i8) -> Result<Self, RpnTuningError> {
        if !(MIN_COARSE_SEMITONES..=MAX_COARSE_SEMITONES).contains(&semitones) {
            return Err(RpnTuningError::InvalidCoarseSemitones { semitones });
        }
        let raw_msb = (i16::from(semitones) + i16::from(ZERO_CENTER_7BIT)) as u8;
        Ok(Self {
            raw_msb,
            raw_lsb: 0,
        })
    }

    pub fn from_data_entry(entry: RpnDataEntry14Bit) -> Self {
        Self {
            raw_msb: entry.msb(),
            raw_lsb: entry.lsb(),
        }
    }

    pub fn raw_msb(&self) -> u8 {
        self.raw_msb
    }

    pub fn raw_lsb(&self) -> u8 {
        self.raw_lsb
    }

    pub fn semitones(&self) -> i8 {
        (i16::from(self.raw_msb) - i16::from(ZERO_CENTER_7BIT)) as i8
    }

    pub fn total_cents(&self) -> f64 {
        f64::from(self.semitones()) * CENTS_PER_SEMITONE
    }

    pub fn to_data_entry(&self) -> RpnDataEntry14Bit {
        RpnDataEntry14Bit {
            msb: self.raw_msb,
            lsb: self.raw_lsb,
        }
    }

    pub fn is_zero_position(&self) -> bool {
        self.raw_msb == ZERO_CENTER_7BIT && self.raw_lsb == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FineTuningValue {
    raw: u16,
}

impl FineTuningValue {
    pub fn zero() -> Self {
        Self {
            raw: ZERO_CENTER_14BIT,
        }
    }

    pub fn from_u14(value: u16) -> Result<Self, RpnTuningError> {
        if value > MAX_DATA_14BIT {
            return Err(RpnTuningError::InvalidData14Bit { value });
        }
        Ok(Self { raw: value })
    }

    pub fn from_data_entry(entry: RpnDataEntry14Bit) -> Self {
        Self {
            raw: entry.to_u14(),
        }
    }

    pub fn from_cents_rounded(cents: f64) -> Result<Self, RpnTuningError> {
        if !cents.is_finite() || !(-CENTS_PER_SEMITONE..=CENTS_PER_SEMITONE).contains(&cents) {
            return Err(RpnTuningError::InvalidFineCents {
                cents_bits: cents.to_bits(),
            });
        }
        let scaled = (cents / CENTS_PER_SEMITONE) * FINE_RANGE_HALF_STEPS;
        let offset = scaled.round() as i32;
        let clamped = (i32::from(ZERO_CENTER_14BIT) + offset).clamp(0, i32::from(MAX_DATA_14BIT));
        Ok(Self {
            raw: clamped as u16,
        })
    }

    pub fn raw(&self) -> u16 {
        self.raw
    }

    pub fn cents(&self) -> f64 {
        let delta = i32::from(self.raw) - i32::from(ZERO_CENTER_14BIT);
        (f64::from(delta) / FINE_RANGE_HALF_STEPS) * CENTS_PER_SEMITONE
    }

    pub fn semitones(&self) -> f64 {
        self.cents() / CENTS_PER_SEMITONE
    }

    pub fn to_data_entry(&self) -> RpnDataEntry14Bit {
        let msb = ((self.raw >> 7) & u16::from(MAX_DATA_7BIT)) as u8;
        let lsb = (self.raw & u16::from(MAX_DATA_7BIT)) as u8;
        RpnDataEntry14Bit { msb, lsb }
    }

    pub fn is_zero_position(&self) -> bool {
        self.raw == ZERO_CENTER_14BIT
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompositeRpnTuning {
    coarse: CoarseTuningValue,
    fine: FineTuningValue,
}

impl CompositeRpnTuning {
    pub fn new(coarse: CoarseTuningValue, fine: FineTuningValue) -> Self {
        Self { coarse, fine }
    }

    pub fn zero() -> Self {
        Self {
            coarse: CoarseTuningValue::zero(),
            fine: FineTuningValue::zero(),
        }
    }

    pub fn coarse(&self) -> CoarseTuningValue {
        self.coarse
    }

    pub fn fine(&self) -> FineTuningValue {
        self.fine
    }

    pub fn total_cents(&self) -> f64 {
        self.coarse.total_cents() + self.fine.cents()
    }

    pub fn total_semitones(&self) -> f64 {
        f64::from(self.coarse.semitones()) + self.fine.semitones()
    }

    pub fn is_zero_position(&self) -> bool {
        self.coarse.is_zero_position() && self.fine.is_zero_position()
    }

    pub fn validate_zero_reset(&self, channel: u8) -> Result<(), RpnTuningError> {
        validate_channel(channel)?;
        if self.coarse.raw_msb() != ZERO_CENTER_7BIT {
            return Err(RpnTuningError::IncompleteZeroReset {
                channel,
                reason: "粗调 MSB 未回到 64（0 半音中心）",
            });
        }
        if self.coarse.raw_lsb() != 0 {
            return Err(RpnTuningError::IncompleteZeroReset {
                channel,
                reason: "粗调 LSB 未清零",
            });
        }
        if !self.fine.is_zero_position() {
            return Err(RpnTuningError::IncompleteZeroReset {
                channel,
                reason: "细调 14 位值未回到 8192（0 音分中心）",
            });
        }
        Ok(())
    }

    pub fn to_cc_events(
        &self,
        channel: u8,
        start_tick: u64,
    ) -> Result<Vec<RpnCcEvent>, RpnTuningError> {
        validate_channel(channel)?;
        let coarse_entry = self.coarse.to_data_entry();
        let fine_entry = self.fine.to_data_entry();
        Ok(vec![
            RpnCcEvent::new(channel, RPN_MSB_CC, RPN_TUNING_MSB, start_tick)?,
            RpnCcEvent::new(channel, RPN_LSB_CC, RPN_COARSE_TUNING_LSB, start_tick)?,
            RpnCcEvent::new(channel, DATA_ENTRY_MSB_CC, coarse_entry.msb(), start_tick)?,
            RpnCcEvent::new(channel, DATA_ENTRY_LSB_CC, coarse_entry.lsb(), start_tick)?,
            RpnCcEvent::new(channel, RPN_MSB_CC, RPN_TUNING_MSB, start_tick)?,
            RpnCcEvent::new(channel, RPN_LSB_CC, RPN_FINE_TUNING_LSB, start_tick)?,
            RpnCcEvent::new(channel, DATA_ENTRY_MSB_CC, fine_entry.msb(), start_tick)?,
            RpnCcEvent::new(channel, DATA_ENTRY_LSB_CC, fine_entry.lsb(), start_tick)?,
            RpnCcEvent::new(channel, RPN_MSB_CC, RPN_NULL_BYTE, start_tick)?,
            RpnCcEvent::new(channel, RPN_LSB_CC, RPN_NULL_BYTE, start_tick)?,
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RpnCcEvent {
    channel: u8,
    controller: u8,
    value: u8,
    tick: u64,
}

impl RpnCcEvent {
    pub fn new(channel: u8, controller: u8, value: u8, tick: u64) -> Result<Self, RpnTuningError> {
        validate_channel(channel)?;
        validate_controller(controller)?;
        validate_7bit("CC 数值", value)?;
        Ok(Self {
            channel,
            controller,
            value,
            tick,
        })
    }

    pub fn channel(&self) -> u8 {
        self.channel
    }

    pub fn controller(&self) -> u8 {
        self.controller
    }

    pub fn value(&self) -> u8 {
        self.value
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelRpnState {
    selected_msb: Option<u8>,
    selected_lsb: Option<u8>,
    coarse: CoarseTuningValue,
    fine: FineTuningValue,
    coarse_msb_written: bool,
    coarse_lsb_written: bool,
    fine_msb_written: bool,
    fine_lsb_written: bool,
    null_terminated: bool,
    last_tick: Option<u64>,
}

impl ChannelRpnState {
    fn new() -> Self {
        Self {
            selected_msb: None,
            selected_lsb: None,
            coarse: CoarseTuningValue::zero(),
            fine: FineTuningValue::zero(),
            coarse_msb_written: false,
            coarse_lsb_written: false,
            fine_msb_written: false,
            fine_lsb_written: false,
            null_terminated: true,
            last_tick: None,
        }
    }

    pub fn composite(&self) -> CompositeRpnTuning {
        CompositeRpnTuning::new(self.coarse, self.fine)
    }

    pub fn active_address(&self) -> Option<RpnAddress> {
        match (self.selected_msb, self.selected_lsb) {
            (Some(msb), Some(lsb)) if !(msb == RPN_NULL_BYTE && lsb == RPN_NULL_BYTE) => {
                Some(RpnAddress { msb, lsb })
            }
            _ => None,
        }
    }

    pub fn is_null_terminated(&self) -> bool {
        self.null_terminated
    }

    pub fn is_zero_reset_complete(&self) -> bool {
        self.coarse_msb_written
            && self.coarse_lsb_written
            && self.fine_msb_written
            && self.fine_lsb_written
            && self.null_terminated
            && self.composite().is_zero_position()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpnTuningReport {
    channels_seen: BTreeSet<u8>,
    final_tunings: BTreeMap<u8, CompositeRpnTuning>,
    zero_reset_channels: BTreeSet<u8>,
    null_terminated_channels: BTreeSet<u8>,
    event_count: usize,
}

impl RpnTuningReport {
    pub fn channels_seen(&self) -> &BTreeSet<u8> {
        &self.channels_seen
    }

    pub fn final_tunings(&self) -> &BTreeMap<u8, CompositeRpnTuning> {
        &self.final_tunings
    }

    pub fn zero_reset_channels(&self) -> &BTreeSet<u8> {
        &self.zero_reset_channels
    }

    pub fn null_terminated_channels(&self) -> &BTreeSet<u8> {
        &self.null_terminated_channels
    }

    pub fn event_count(&self) -> usize {
        self.event_count
    }

    pub fn all_channels_closed(&self) -> bool {
        self.channels_seen == self.null_terminated_channels
    }
}

#[derive(Debug, Clone)]
pub struct RpnTuningSequenceValidator {
    strict_coarse_zero_lsb: bool,
    require_null_termination: bool,
    channels: BTreeMap<u8, ChannelRpnState>,
    event_count: usize,
}

impl RpnTuningSequenceValidator {
    pub fn new(strict_coarse_zero_lsb: bool, require_null_termination: bool) -> Self {
        Self {
            strict_coarse_zero_lsb,
            require_null_termination,
            channels: BTreeMap::new(),
            event_count: 0,
        }
    }

    pub fn strict() -> Self {
        Self::new(true, true)
    }

    pub fn apply(&mut self, event: RpnCcEvent) -> Result<(), RpnTuningError> {
        validate_channel(event.channel())?;
        validate_controller(event.controller())?;
        validate_7bit("CC 数值", event.value())?;

        let state = self
            .channels
            .entry(event.channel())
            .or_insert_with(ChannelRpnState::new);

        if let Some(prev) = state.last_tick {
            if event.tick() < prev {
                return Err(RpnTuningError::NonMonotonicTick {
                    channel: event.channel(),
                    previous_tick: prev,
                    current_tick: event.tick(),
                });
            }
        }
        state.last_tick = Some(event.tick());

        match event.controller() {
            RPN_MSB_CC => {
                state.selected_msb = Some(event.value());
                state.null_terminated = false;
            }
            RPN_LSB_CC => {
                state.selected_lsb = Some(event.value());
                if let (Some(msb), Some(lsb)) = (state.selected_msb, state.selected_lsb) {
                    let addr = RpnAddress::new(msb, lsb)?;
                    if addr.target()?.is_none() {
                        state.null_terminated = true;
                    } else {
                        state.null_terminated = false;
                    }
                }
            }
            DATA_ENTRY_MSB_CC | DATA_ENTRY_LSB_CC => {
                let target = match (state.selected_msb, state.selected_lsb) {
                    (Some(msb), Some(lsb)) => {
                        let addr = RpnAddress::new(msb, lsb)?;
                        match addr.target()? {
                            Some(t) => t,
                            None => {
                                return Err(RpnTuningError::OrphanDataEntry {
                                    channel: event.channel(),
                                    controller: event.controller(),
                                });
                            }
                        }
                    }
                    (None, None) => {
                        return Err(RpnTuningError::OrphanDataEntry {
                            channel: event.channel(),
                            controller: event.controller(),
                        });
                    }
                    _ => {
                        return Err(RpnTuningError::IncompleteRpnSelection {
                            channel: event.channel(),
                        });
                    }
                };

                match (target, event.controller()) {
                    (RpnTuningTarget::CoarseTuning, DATA_ENTRY_MSB_CC) => {
                        state.coarse = CoarseTuningValue {
                            raw_msb: event.value(),
                            raw_lsb: state.coarse.raw_lsb(),
                        };
                        state.coarse_msb_written = true;
                    }
                    (RpnTuningTarget::CoarseTuning, DATA_ENTRY_LSB_CC) => {
                        if self.strict_coarse_zero_lsb && event.value() != 0 {
                            return Err(RpnTuningError::CoarseNonZeroLsb {
                                channel: event.channel(),
                                lsb: event.value(),
                            });
                        }
                        state.coarse = CoarseTuningValue {
                            raw_msb: state.coarse.raw_msb(),
                            raw_lsb: event.value(),
                        };
                        state.coarse_lsb_written = true;
                    }
                    (RpnTuningTarget::FineTuning, DATA_ENTRY_MSB_CC) => {
                        let lsb = state.fine.to_data_entry().lsb();
                        let entry = RpnDataEntry14Bit::new(event.value(), lsb)?;
                        state.fine = FineTuningValue::from_data_entry(entry);
                        state.fine_msb_written = true;
                    }
                    (RpnTuningTarget::FineTuning, DATA_ENTRY_LSB_CC) => {
                        let msb = state.fine.to_data_entry().msb();
                        let entry = RpnDataEntry14Bit::new(msb, event.value())?;
                        state.fine = FineTuningValue::from_data_entry(entry);
                        state.fine_lsb_written = true;
                    }
                    _ => {
                        return Err(RpnTuningError::InvalidController {
                            controller: event.controller(),
                        });
                    }
                }
            }
            _ => {
                return Err(RpnTuningError::InvalidController {
                    controller: event.controller(),
                });
            }
        }

        self.event_count += 1;
        Ok(())
    }

    pub fn finalize(&self) -> Result<RpnTuningReport, RpnTuningError> {
        let mut channels_seen = BTreeSet::new();
        let mut final_tunings = BTreeMap::new();
        let mut zero_reset_channels = BTreeSet::new();
        let mut null_terminated_channels = BTreeSet::new();

        for (&channel, state) in &self.channels {
            channels_seen.insert(channel);
            if self.require_null_termination {
                if let Some(addr) = state.active_address() {
                    return Err(RpnTuningError::UnclosedRpnSelection {
                        channel,
                        msb: addr.msb(),
                        lsb: addr.lsb(),
                    });
                }
                if !state.is_null_terminated() {
                    return Err(RpnTuningError::IncompleteRpnSelection { channel });
                }
            }
            if state.is_null_terminated() {
                null_terminated_channels.insert(channel);
            }
            if state.is_zero_reset_complete() {
                zero_reset_channels.insert(channel);
            }
            final_tunings.insert(channel, state.composite());
        }

        Ok(RpnTuningReport {
            channels_seen,
            final_tunings,
            zero_reset_channels,
            null_terminated_channels,
            event_count: self.event_count,
        })
    }

    pub fn validate_channel_zero_reset(&self, channel: u8) -> Result<(), RpnTuningError> {
        validate_channel(channel)?;
        let Some(state) = self.channels.get(&channel) else {
            return Err(RpnTuningError::IncompleteZeroReset {
                channel,
                reason: "该通道没有任何调音复位事件",
            });
        };
        state.composite().validate_zero_reset(channel)?;
        if !(state.coarse_msb_written && state.coarse_lsb_written) {
            return Err(RpnTuningError::IncompleteZeroReset {
                channel,
                reason: "粗调 RPN 0/2 未完整写入 MSB 与 LSB",
            });
        }
        if !(state.fine_msb_written && state.fine_lsb_written) {
            return Err(RpnTuningError::IncompleteZeroReset {
                channel,
                reason: "细调 RPN 0/1 未完整写入 MSB 与 LSB",
            });
        }
        if !state.is_null_terminated() {
            return Err(RpnTuningError::IncompleteZeroReset {
                channel,
                reason: "缺少 RPN Null（127/127）收尾复位",
            });
        }
        Ok(())
    }

    pub fn channel_state(&self, channel: u8) -> Option<&ChannelRpnState> {
        self.channels.get(&channel)
    }
}

fn validate_channel(channel: u8) -> Result<(), RpnTuningError> {
    if channel > MAX_CHANNEL {
        return Err(RpnTuningError::InvalidChannel { channel });
    }
    Ok(())
}

fn validate_7bit(field: &'static str, value: u8) -> Result<(), RpnTuningError> {
    if value > MAX_DATA_7BIT {
        return Err(RpnTuningError::InvalidDataByte { field, value });
    }
    Ok(())
}

fn validate_controller(controller: u8) -> Result<(), RpnTuningError> {
    match controller {
        RPN_MSB_CC | RPN_LSB_CC | DATA_ENTRY_MSB_CC | DATA_ENTRY_LSB_CC => Ok(()),
        _ => Err(RpnTuningError::InvalidController { controller }),
    }
}

#[cfg(test)]
mod tests;
