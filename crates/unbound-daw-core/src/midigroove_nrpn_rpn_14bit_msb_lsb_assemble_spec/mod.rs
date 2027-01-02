use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_DATA_INCREMENT: u8 = 96;
const CC_DATA_DECREMENT: u8 = 97;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const MAX_DATA_BYTE: u8 = 127;
const MAX_CHANNEL: u8 = 15;
const MAX_VALUE_14BIT: u16 = 16_383;
const NULL_PARAM_BYTE: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ParamKind {
    Rpn,
    Nrpn,
}

impl ParamKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Rpn => "RPN",
            Self::Nrpn => "NRPN",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KnownRpn {
    PitchBendSensitivity,
    ChannelFineTuning,
    ChannelCoarseTuning,
    TuningProgramChange,
    TuningBankSelect,
    ModulationDepthRange,
    NullFunction,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterKey {
    pub kind: ParamKind,
    pub msb: u8,
    pub lsb: u8,
}

impl ParameterKey {
    pub fn new(kind: ParamKind, msb: u8, lsb: u8) -> Result<Self, ParamAssembleError> {
        if msb > MAX_DATA_BYTE {
            return Err(ParamAssembleError::DataByteOutOfRange {
                cc: match kind {
                    ParamKind::Rpn => CC_RPN_MSB,
                    ParamKind::Nrpn => CC_NRPN_MSB,
                },
                value: msb,
            });
        }
        if lsb > MAX_DATA_BYTE {
            return Err(ParamAssembleError::DataByteOutOfRange {
                cc: match kind {
                    ParamKind::Rpn => CC_RPN_LSB,
                    ParamKind::Nrpn => CC_NRPN_LSB,
                },
                value: lsb,
            });
        }
        Ok(Self { kind, msb, lsb })
    }

    pub fn address_14bit(self) -> u16 {
        pack_14bit_unchecked(self.msb, self.lsb)
    }

    pub fn is_null(self) -> bool {
        is_null_pair(self.msb, self.lsb)
    }

    pub fn classify_rpn(self) -> Option<KnownRpn> {
        if self.kind != ParamKind::Rpn {
            return None;
        }
        let classified = match (self.msb, self.lsb) {
            (0, 0) => KnownRpn::PitchBendSensitivity,
            (0, 1) => KnownRpn::ChannelFineTuning,
            (0, 2) => KnownRpn::ChannelCoarseTuning,
            (0, 3) => KnownRpn::TuningProgramChange,
            (0, 4) => KnownRpn::TuningBankSelect,
            (0, 5) => KnownRpn::ModulationDepthRange,
            (NULL_PARAM_BYTE, NULL_PARAM_BYTE) => KnownRpn::NullFunction,
            _ => KnownRpn::Other,
        };
        Some(classified)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataEntryPolicy {
    EmitOnMsbAndLsb,
    ResetLsbOnMsb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetPolicy {
    RequireFullNullPair,
    ClearOnAnyNullByte,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssemblerConfig {
    pub data_entry_policy: DataEntryPolicy,
    pub reset_policy: ResetPolicy,
    pub reject_missing_active_parameter: bool,
    pub require_complete_address_for_data: bool,
}

impl Default for AssemblerConfig {
    fn default() -> Self {
        Self {
            data_entry_policy: DataEntryPolicy::ResetLsbOnMsb,
            reset_policy: ResetPolicy::RequireFullNullPair,
            reject_missing_active_parameter: true,
            require_complete_address_for_data: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlChangeInput {
    pub channel: u8,
    pub tick: u64,
    pub cc: u8,
    pub value: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssembledParamEvent {
    pub channel: u8,
    pub tick: u64,
    pub key: ParameterKey,
    pub value_14bit: u16,
    pub msb: u8,
    pub lsb: u8,
    pub source_cc: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResetReport {
    pub channel: u8,
    pub tick: u64,
    pub kind: ParamKind,
    pub previous_key: Option<ParameterKey>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssembleOutcome {
    PendingAddress {
        channel: u8,
        kind: ParamKind,
        has_msb: bool,
        has_lsb: bool,
    },
    Assembled(AssembledParamEvent),
    Reset(ResetReport),
    IgnoredNoActiveParam {
        channel: u8,
        cc: u8,
    },
    IgnoredNonParamCc {
        channel: u8,
        cc: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamAssembleError {
    InvalidChannel {
        channel: u8,
    },
    DataByteOutOfRange {
        cc: u8,
        value: u8,
    },
    MissingActiveParameter {
        channel: u8,
        cc: u8,
    },
    IncompleteParameterAddress {
        channel: u8,
        kind: ParamKind,
        cc: u8,
    },
    ValueOutOf14BitRange {
        value: u16,
    },
    InvalidStepAmount {
        cc: u8,
        value: u8,
    },
    ChannelOrderViolation {
        previous_tick: u64,
        current_tick: u64,
    },
    EmptyBatch,
}

impl fmt::Display for ParamAssembleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(
                    f,
                    "MIDI 通道编号越界：实际为 {}，合法范围为 0..=15",
                    channel
                )
            }
            Self::DataByteOutOfRange { cc, value } => {
                write!(
                    f,
                    "CC {} 数据字节越界：实际为 {}，合法范围为 0..=127",
                    cc, value
                )
            }
            Self::MissingActiveParameter { channel, cc } => {
                write!(
                    f,
                    "通道 {} 收到数据控制码 CC {}，但当前无已激活的 RPN/NRPN 参数",
                    channel, cc
                )
            }
            Self::IncompleteParameterAddress { channel, kind, cc } => {
                write!(
                    f,
                    "通道 {} 的 {} 参数地址不完整，拒绝处理数据控制码 CC {}",
                    channel,
                    kind.label_zh(),
                    cc
                )
            }
            Self::ValueOutOf14BitRange { value } => {
                write!(f, "14 位参数值越界：实际为 {}，合法范围为 0..=16383", value)
            }
            Self::InvalidStepAmount { cc, value } => {
                write!(
                    f,
                    "CC {} 步进增量参数无效：实际为 {}，合法范围为 0..=127",
                    cc, value
                )
            }
            Self::ChannelOrderViolation {
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "批量消息时间戳倒退：上一条为 {}，当前条为 {}",
                    previous_tick, current_tick
                )
            }
            Self::EmptyBatch => write!(f, "待重组的控制变化消息批次为空"),
        }
    }
}

impl Error for ParamAssembleError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ChannelParamState {
    active_kind: Option<ParamKind>,
    param_msb: Option<u8>,
    param_lsb: Option<u8>,
    last_complete_key: Option<ParameterKey>,
    data_msb: u8,
    data_lsb: u8,
    has_data_msb: bool,
    has_data_lsb: bool,
}

impl ChannelParamState {
    fn empty() -> Self {
        Self {
            active_kind: None,
            param_msb: None,
            param_lsb: None,
            last_complete_key: None,
            data_msb: 0,
            data_lsb: 0,
            has_data_msb: false,
            has_data_lsb: false,
        }
    }

    fn current_key(&self) -> Option<ParameterKey> {
        let kind = self.active_kind?;
        let msb = self.param_msb?;
        let lsb = self.param_lsb?;
        if is_null_pair(msb, lsb) {
            None
        } else {
            Some(ParameterKey { kind, msb, lsb })
        }
    }

    fn reset_all(&mut self) {
        self.active_kind = None;
        self.param_msb = None;
        self.param_lsb = None;
        self.last_complete_key = None;
        self.data_msb = 0;
        self.data_lsb = 0;
        self.has_data_msb = false;
        self.has_data_lsb = false;
    }

    fn switch_kind(&mut self, kind: ParamKind) {
        if self.active_kind != Some(kind) {
            self.active_kind = Some(kind);
            self.param_msb = None;
            self.param_lsb = None;
            self.data_msb = 0;
            self.data_lsb = 0;
            self.has_data_msb = false;
            self.has_data_lsb = false;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchAuditSummary {
    pub total_inputs: usize,
    pub assembled_events: Vec<AssembledParamEvent>,
    pub reset_reports: Vec<ResetReport>,
    pub pending_count: usize,
    pub ignored_count: usize,
    pub active_channels_after: BTreeSet<u8>,
    pub event_count_by_channel: BTreeMap<u8, usize>,
    pub unique_addresses_14bit: BTreeSet<u16>,
}

#[derive(Debug, Clone)]
pub struct ParamAssembler {
    config: AssemblerConfig,
    channels: BTreeMap<u8, ChannelParamState>,
}

impl ParamAssembler {
    pub fn new(config: AssemblerConfig) -> Self {
        Self {
            config,
            channels: BTreeMap::new(),
        }
    }

    pub fn config(&self) -> AssemblerConfig {
        self.config
    }

    pub fn active_parameter(
        &self,
        channel: u8,
    ) -> Result<Option<ParameterKey>, ParamAssembleError> {
        validate_channel(channel)?;
        Ok(self
            .channels
            .get(&channel)
            .and_then(ChannelParamState::current_key))
    }

    pub fn reset_channel(
        &mut self,
        channel: u8,
    ) -> Result<Option<ParameterKey>, ParamAssembleError> {
        validate_channel(channel)?;
        let previous = self
            .channels
            .get(&channel)
            .and_then(ChannelParamState::current_key);
        self.channels.remove(&channel);
        Ok(previous)
    }

    pub fn active_channels(&self) -> BTreeSet<u8> {
        self.channels
            .iter()
            .filter_map(|(ch, state)| state.current_key().map(|_| *ch))
            .collect()
    }

    pub fn process(
        &mut self,
        input: ControlChangeInput,
    ) -> Result<AssembleOutcome, ParamAssembleError> {
        validate_channel(input.channel)?;
        validate_data_byte(input.cc, input.value)?;

        match input.cc {
            CC_RPN_MSB => self.handle_param_byte(input, ParamKind::Rpn, true),
            CC_RPN_LSB => self.handle_param_byte(input, ParamKind::Rpn, false),
            CC_NRPN_MSB => self.handle_param_byte(input, ParamKind::Nrpn, true),
            CC_NRPN_LSB => self.handle_param_byte(input, ParamKind::Nrpn, false),
            CC_DATA_ENTRY_MSB => self.handle_data_entry(input, true),
            CC_DATA_ENTRY_LSB => self.handle_data_entry(input, false),
            CC_DATA_INCREMENT => self.handle_step(input, true),
            CC_DATA_DECREMENT => self.handle_step(input, false),
            _ => Ok(AssembleOutcome::IgnoredNonParamCc {
                channel: input.channel,
                cc: input.cc,
            }),
        }
    }

    pub fn process_batch(
        &mut self,
        inputs: &[ControlChangeInput],
    ) -> Result<BatchAuditSummary, ParamAssembleError> {
        if inputs.is_empty() {
            return Err(ParamAssembleError::EmptyBatch);
        }

        let mut previous_tick: Option<u64> = None;
        let mut assembled_events = Vec::new();
        let mut reset_reports = Vec::new();
        let mut pending_count = 0usize;
        let mut ignored_count = 0usize;
        let mut event_count_by_channel: BTreeMap<u8, usize> = BTreeMap::new();
        let mut unique_addresses_14bit = BTreeSet::new();

        for input in inputs {
            if let Some(prev) = previous_tick {
                if input.tick < prev {
                    return Err(ParamAssembleError::ChannelOrderViolation {
                        previous_tick: prev,
                        current_tick: input.tick,
                    });
                }
            }
            previous_tick = Some(input.tick);

            match self.process(*input)? {
                AssembleOutcome::PendingAddress { .. } => {
                    pending_count = pending_count.saturating_add(1);
                }
                AssembleOutcome::Assembled(ev) => {
                    let count = event_count_by_channel.entry(ev.channel).or_insert(0);
                    *count = count.saturating_add(1);
                    unique_addresses_14bit.insert(ev.key.address_14bit());
                    assembled_events.push(ev);
                }
                AssembleOutcome::Reset(report) => {
                    reset_reports.push(report);
                }
                AssembleOutcome::IgnoredNoActiveParam { .. }
                | AssembleOutcome::IgnoredNonParamCc { .. } => {
                    ignored_count = ignored_count.saturating_add(1);
                }
            }
        }

        Ok(BatchAuditSummary {
            total_inputs: inputs.len(),
            assembled_events,
            reset_reports,
            pending_count,
            ignored_count,
            active_channels_after: self.active_channels(),
            event_count_by_channel,
            unique_addresses_14bit,
        })
    }

    fn handle_param_byte(
        &mut self,
        input: ControlChangeInput,
        kind: ParamKind,
        is_msb: bool,
    ) -> Result<AssembleOutcome, ParamAssembleError> {
        let state = self
            .channels
            .entry(input.channel)
            .or_insert_with(ChannelParamState::empty);
        let previous_key = state.last_complete_key.or_else(|| state.current_key());

        if self.config.reset_policy == ResetPolicy::ClearOnAnyNullByte
            && input.value == NULL_PARAM_BYTE
        {
            state.reset_all();
            return Ok(AssembleOutcome::Reset(ResetReport {
                channel: input.channel,
                tick: input.tick,
                kind,
                previous_key,
            }));
        }

        state.switch_kind(kind);
        if is_msb {
            state.param_msb = Some(input.value);
        } else {
            state.param_lsb = Some(input.value);
        }

        if let (Some(msb), Some(lsb)) = (state.param_msb, state.param_lsb) {
            if is_null_pair(msb, lsb) {
                state.reset_all();
                return Ok(AssembleOutcome::Reset(ResetReport {
                    channel: input.channel,
                    tick: input.tick,
                    kind,
                    previous_key,
                }));
            }
            if msb != NULL_PARAM_BYTE && lsb != NULL_PARAM_BYTE {
                state.last_complete_key = Some(ParameterKey { kind, msb, lsb });
            }
        }

        Ok(AssembleOutcome::PendingAddress {
            channel: input.channel,
            kind,
            has_msb: state.param_msb.is_some(),
            has_lsb: state.param_lsb.is_some(),
        })
    }

    fn handle_data_entry(
        &mut self,
        input: ControlChangeInput,
        is_msb: bool,
    ) -> Result<AssembleOutcome, ParamAssembleError> {
        let key = self.resolve_active_key(input.channel, input.cc)?;
        let Some(key) = key else {
            return Ok(AssembleOutcome::IgnoredNoActiveParam {
                channel: input.channel,
                cc: input.cc,
            });
        };

        let state = self
            .channels
            .entry(input.channel)
            .or_insert_with(ChannelParamState::empty);

        if is_msb {
            state.data_msb = input.value;
            state.has_data_msb = true;
            if self.config.data_entry_policy == DataEntryPolicy::ResetLsbOnMsb {
                state.data_lsb = 0;
                state.has_data_lsb = false;
            }
        } else {
            state.data_lsb = input.value;
            state.has_data_lsb = true;
        }

        let value_14bit = pack_14bit_unchecked(state.data_msb, state.data_lsb);
        Ok(AssembleOutcome::Assembled(AssembledParamEvent {
            channel: input.channel,
            tick: input.tick,
            key,
            value_14bit,
            msb: state.data_msb,
            lsb: state.data_lsb,
            source_cc: input.cc,
        }))
    }

    fn handle_step(
        &mut self,
        input: ControlChangeInput,
        increment: bool,
    ) -> Result<AssembleOutcome, ParamAssembleError> {
        if input.value > MAX_DATA_BYTE {
            return Err(ParamAssembleError::InvalidStepAmount {
                cc: input.cc,
                value: input.value,
            });
        }

        let key = self.resolve_active_key(input.channel, input.cc)?;
        let Some(key) = key else {
            return Ok(AssembleOutcome::IgnoredNoActiveParam {
                channel: input.channel,
                cc: input.cc,
            });
        };

        let state = self
            .channels
            .entry(input.channel)
            .or_insert_with(ChannelParamState::empty);
        let current = pack_14bit_unchecked(state.data_msb, state.data_lsb);
        let step = if input.value == 0 {
            1u16
        } else {
            u16::from(input.value)
        };
        let next = if increment {
            current.saturating_add(step).min(MAX_VALUE_14BIT)
        } else {
            current.saturating_sub(step)
        };
        let (msb, lsb) = unpack_14bit_unchecked(next);
        state.data_msb = msb;
        state.data_lsb = lsb;
        state.has_data_msb = true;
        state.has_data_lsb = true;

        Ok(AssembleOutcome::Assembled(AssembledParamEvent {
            channel: input.channel,
            tick: input.tick,
            key,
            value_14bit: next,
            msb,
            lsb,
            source_cc: input.cc,
        }))
    }

    fn resolve_active_key(
        &self,
        channel: u8,
        cc: u8,
    ) -> Result<Option<ParameterKey>, ParamAssembleError> {
        let Some(state) = self.channels.get(&channel) else {
            if self.config.reject_missing_active_parameter {
                return Err(ParamAssembleError::MissingActiveParameter { channel, cc });
            }
            return Ok(None);
        };

        let Some(kind) = state.active_kind else {
            if self.config.reject_missing_active_parameter {
                return Err(ParamAssembleError::MissingActiveParameter { channel, cc });
            }
            return Ok(None);
        };

        match (state.param_msb, state.param_lsb) {
            (Some(msb), Some(lsb)) if !is_null_pair(msb, lsb) => {
                Ok(Some(ParameterKey { kind, msb, lsb }))
            }
            _ => {
                if self.config.require_complete_address_for_data {
                    Err(ParamAssembleError::IncompleteParameterAddress { channel, kind, cc })
                } else {
                    Ok(None)
                }
            }
        }
    }
}

pub fn validate_channel(channel: u8) -> Result<(), ParamAssembleError> {
    if channel > MAX_CHANNEL {
        return Err(ParamAssembleError::InvalidChannel { channel });
    }
    Ok(())
}

pub fn validate_data_byte(cc: u8, value: u8) -> Result<(), ParamAssembleError> {
    if value > MAX_DATA_BYTE {
        return Err(ParamAssembleError::DataByteOutOfRange { cc, value });
    }
    Ok(())
}

pub fn is_null_pair(msb: u8, lsb: u8) -> bool {
    msb == NULL_PARAM_BYTE && lsb == NULL_PARAM_BYTE
}

pub fn pack_14bit(msb: u8, lsb: u8) -> Result<u16, ParamAssembleError> {
    if msb > MAX_DATA_BYTE {
        return Err(ParamAssembleError::DataByteOutOfRange {
            cc: CC_DATA_ENTRY_MSB,
            value: msb,
        });
    }
    if lsb > MAX_DATA_BYTE {
        return Err(ParamAssembleError::DataByteOutOfRange {
            cc: CC_DATA_ENTRY_LSB,
            value: lsb,
        });
    }
    Ok(pack_14bit_unchecked(msb, lsb))
}

pub fn unpack_14bit(value: u16) -> Result<(u8, u8), ParamAssembleError> {
    if value > MAX_VALUE_14BIT {
        return Err(ParamAssembleError::ValueOutOf14BitRange { value });
    }
    Ok(unpack_14bit_unchecked(value))
}

fn pack_14bit_unchecked(msb: u8, lsb: u8) -> u16 {
    (u16::from(msb) << 7) | u16::from(lsb)
}

fn unpack_14bit_unchecked(value: u16) -> (u8, u8) {
    let msb = ((value >> 7) & 0x7F) as u8;
    let lsb = (value & 0x7F) as u8;
    (msb, lsb)
}

pub fn cc_data_entry_msb() -> u8 {
    CC_DATA_ENTRY_MSB
}

pub fn cc_data_entry_lsb() -> u8 {
    CC_DATA_ENTRY_LSB
}

pub fn cc_data_increment() -> u8 {
    CC_DATA_INCREMENT
}

pub fn cc_data_decrement() -> u8 {
    CC_DATA_DECREMENT
}

pub fn cc_nrpn_lsb() -> u8 {
    CC_NRPN_LSB
}

pub fn cc_nrpn_msb() -> u8 {
    CC_NRPN_MSB
}

pub fn cc_rpn_lsb() -> u8 {
    CC_RPN_LSB
}

pub fn cc_rpn_msb() -> u8 {
    CC_RPN_MSB
}

#[cfg(test)]
mod tests;
