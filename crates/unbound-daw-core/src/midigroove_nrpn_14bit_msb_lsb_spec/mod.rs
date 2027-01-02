use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_DATA_INCREMENT: u8 = 96;
const CC_DATA_DECREMENT: u8 = 97;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const MAX_7BIT: u8 = 127;
const MAX_14BIT: u16 = 16_383;
const MAX_MIDI_CHANNEL: u8 = 15;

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

pub fn max_14bit_value() -> u16 {
    MAX_14BIT
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NrpnError {
    InvalidChannel { channel: u8 },
    InvalidDataByte { cc: u8, value: u8 },
    InvalidAddressValue { value: u16 },
    InvalidParameterValue { value: u16 },
    UnsupportedCc { cc: u8 },
    NoActiveParameter { channel: u8, cc: u8 },
}

impl fmt::Display for NrpnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道超出有效范围 (0..=15): {channel}")
            }
            Self::InvalidDataByte { cc, value } => {
                write!(f, "CC{cc} 数据字节超出 7 位范围 (0..=127): {value}")
            }
            Self::InvalidAddressValue { value } => {
                write!(f, "NRPN 参数编号超出 14 位范围 (0..=16383): {value}")
            }
            Self::InvalidParameterValue { value } => {
                write!(f, "NRPN 参数值超出 14 位范围 (0..=16383): {value}")
            }
            Self::UnsupportedCc { cc } => {
                write!(f, "不支持的 NRPN 控制变化号: CC{cc}")
            }
            Self::NoActiveParameter { channel, cc } => {
                write!(f, "通道 {channel} 当前无有效 NRPN 参数，无法处理 CC{cc}")
            }
        }
    }
}

impl std::error::Error for NrpnError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NrpnAddress {
    msb: u8,
    lsb: u8,
}

impl NrpnAddress {
    pub fn new(msb: u8, lsb: u8) -> Result<Self, NrpnError> {
        if msb > MAX_7BIT {
            return Err(NrpnError::InvalidDataByte {
                cc: CC_NRPN_MSB,
                value: msb,
            });
        }
        if lsb > MAX_7BIT {
            return Err(NrpnError::InvalidDataByte {
                cc: CC_NRPN_LSB,
                value: lsb,
            });
        }
        Ok(Self { msb, lsb })
    }

    pub fn from_combined(value: u16) -> Result<Self, NrpnError> {
        if value > MAX_14BIT {
            return Err(NrpnError::InvalidAddressValue { value });
        }
        let msb = ((value >> 7) & u16::from(MAX_7BIT)) as u8;
        let lsb = (value & u16::from(MAX_7BIT)) as u8;
        Ok(Self { msb, lsb })
    }

    pub fn null() -> Self {
        Self {
            msb: MAX_7BIT,
            lsb: MAX_7BIT,
        }
    }

    pub fn msb(self) -> u8 {
        self.msb
    }

    pub fn lsb(self) -> u8 {
        self.lsb
    }

    pub fn combined(self) -> u16 {
        (u16::from(self.msb) << 7) | u16::from(self.lsb)
    }

    pub fn is_null(self) -> bool {
        self.msb == MAX_7BIT && self.lsb == MAX_7BIT
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NrpnValue {
    raw: u16,
}

impl NrpnValue {
    pub fn from_msb_lsb(msb: u8, lsb: u8) -> Result<Self, NrpnError> {
        if msb > MAX_7BIT {
            return Err(NrpnError::InvalidDataByte {
                cc: CC_DATA_ENTRY_MSB,
                value: msb,
            });
        }
        if lsb > MAX_7BIT {
            return Err(NrpnError::InvalidDataByte {
                cc: CC_DATA_ENTRY_LSB,
                value: lsb,
            });
        }
        let raw = (u16::from(msb) << 7) | u16::from(lsb);
        Ok(Self { raw })
    }

    pub fn from_raw(value: u16) -> Result<Self, NrpnError> {
        if value > MAX_14BIT {
            return Err(NrpnError::InvalidParameterValue { value });
        }
        Ok(Self { raw: value })
    }

    pub fn msb(self) -> u8 {
        ((self.raw >> 7) & u16::from(MAX_7BIT)) as u8
    }

    pub fn lsb(self) -> u8 {
        (self.raw & u16::from(MAX_7BIT)) as u8
    }

    pub fn raw(self) -> u16 {
        self.raw
    }

    pub fn normalized(self) -> f64 {
        f64::from(self.raw) / f64::from(MAX_14BIT)
    }

    pub fn saturating_add(self, delta: u16) -> Self {
        let next = self.raw.saturating_add(delta).min(MAX_14BIT);
        Self { raw: next }
    }

    pub fn saturating_sub(self, delta: u16) -> Self {
        let next = self.raw.saturating_sub(delta);
        Self { raw: next }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NrpnControlMessage {
    channel: u8,
    cc: u8,
    value: u8,
}

impl NrpnControlMessage {
    pub fn new(channel: u8, cc: u8, value: u8) -> Result<Self, NrpnError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(NrpnError::InvalidChannel { channel });
        }
        if value > MAX_7BIT {
            return Err(NrpnError::InvalidDataByte { cc, value });
        }
        if !is_nrpn_related_cc(cc) {
            return Err(NrpnError::UnsupportedCc { cc });
        }
        Ok(Self { channel, cc, value })
    }

    pub fn channel(self) -> u8 {
        self.channel
    }

    pub fn cc(self) -> u8 {
        self.cc
    }

    pub fn value(self) -> u8 {
        self.value
    }
}

fn is_nrpn_related_cc(cc: u8) -> bool {
    matches!(
        cc,
        CC_DATA_ENTRY_MSB
            | CC_DATA_ENTRY_LSB
            | CC_DATA_INCREMENT
            | CC_DATA_DECREMENT
            | CC_NRPN_LSB
            | CC_NRPN_MSB
            | CC_RPN_LSB
            | CC_RPN_MSB
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NrpnEmitPolicy {
    RequireCompletePair,
    EmitOnMsbAndLsb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NrpnStepMode {
    SingleLsb,
    SingleMsb,
    Custom(u16),
}

impl NrpnStepMode {
    pub fn step_size(self) -> u16 {
        match self {
            Self::SingleLsb => 1,
            Self::SingleMsb => 128,
            Self::Custom(step) => step,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct PendingPair {
    msb: Option<u8>,
    lsb: Option<u8>,
}

impl PendingPair {
    fn clear(&mut self) {
        self.msb = None;
        self.lsb = None;
    }

    fn complete(self) -> Option<(u8, u8)> {
        match (self.msb, self.lsb) {
            (Some(msb), Some(lsb)) => Some((msb, lsb)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NrpnEvent {
    ParameterSelected {
        channel: u8,
        address: NrpnAddress,
    },
    ParameterSelectionPending {
        channel: u8,
        msb: Option<u8>,
        lsb: Option<u8>,
    },
    ParameterCommitted {
        channel: u8,
        address: NrpnAddress,
        value: NrpnValue,
        from_step: bool,
    },
    DataAssemblyPending {
        channel: u8,
        address: NrpnAddress,
        msb: Option<u8>,
        lsb: Option<u8>,
    },
    NullParameterReset {
        channel: u8,
        previous: Option<NrpnAddress>,
    },
    RpnPreempted {
        channel: u8,
        previous: Option<NrpnAddress>,
        rpn_cc: u8,
    },
    IgnoredNoActiveParameter {
        channel: u8,
        cc: u8,
        value: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NrpnCounters {
    pub commit_count: u64,
    pub reset_count: u64,
    pub preempt_count: u64,
    pub ignored_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NrpnChannelSnapshot {
    pub channel: u8,
    pub active_address: Option<NrpnAddress>,
    pub pending_address_msb: Option<u8>,
    pub pending_address_lsb: Option<u8>,
    pub pending_value_msb: Option<u8>,
    pub pending_value_lsb: Option<u8>,
    pub known_values: BTreeMap<NrpnAddress, NrpnValue>,
    pub seen_parameters: BTreeSet<NrpnAddress>,
    pub counters: NrpnCounters,
}

#[derive(Debug, Clone, Default)]
pub struct NrpnChannelState {
    pending_addr: PendingPair,
    active_addr: Option<NrpnAddress>,
    pending_val: PendingPair,
    last_values: BTreeMap<NrpnAddress, NrpnValue>,
    seen_params: BTreeSet<NrpnAddress>,
    commit_count: u64,
    reset_count: u64,
    preempt_count: u64,
    ignored_count: u64,
}

impl NrpnChannelState {
    pub fn active_address(&self) -> Option<NrpnAddress> {
        self.active_addr
    }

    pub fn last_value(&self, address: NrpnAddress) -> Option<NrpnValue> {
        self.last_values.get(&address).copied()
    }

    pub fn known_values(&self) -> &BTreeMap<NrpnAddress, NrpnValue> {
        &self.last_values
    }

    pub fn seen_parameters(&self) -> &BTreeSet<NrpnAddress> {
        &self.seen_params
    }

    pub fn counters(&self) -> NrpnCounters {
        NrpnCounters {
            commit_count: self.commit_count,
            reset_count: self.reset_count,
            preempt_count: self.preempt_count,
            ignored_count: self.ignored_count,
        }
    }

    pub fn snapshot(&self, channel: u8) -> NrpnChannelSnapshot {
        NrpnChannelSnapshot {
            channel,
            active_address: self.active_addr,
            pending_address_msb: self.pending_addr.msb,
            pending_address_lsb: self.pending_addr.lsb,
            pending_value_msb: self.pending_val.msb,
            pending_value_lsb: self.pending_val.lsb,
            known_values: self.last_values.clone(),
            seen_parameters: self.seen_params.clone(),
            counters: self.counters(),
        }
    }

    fn apply_null_reset(&mut self, channel: u8) -> NrpnEvent {
        let previous = self.active_addr.take();
        self.pending_addr.clear();
        self.pending_val.clear();
        self.reset_count = self.reset_count.saturating_add(1);
        NrpnEvent::NullParameterReset { channel, previous }
    }

    fn clear_for_rpn(&mut self, channel: u8, rpn_cc: u8) -> NrpnEvent {
        let previous = self.active_addr.take();
        self.pending_addr.clear();
        self.pending_val.clear();
        self.preempt_count = self.preempt_count.saturating_add(1);
        NrpnEvent::RpnPreempted {
            channel,
            previous,
            rpn_cc,
        }
    }

    fn commit_value(
        &mut self,
        channel: u8,
        address: NrpnAddress,
        value: NrpnValue,
        from_step: bool,
    ) -> NrpnEvent {
        self.last_values.insert(address, value);
        self.seen_params.insert(address);
        self.commit_count = self.commit_count.saturating_add(1);
        NrpnEvent::ParameterCommitted {
            channel,
            address,
            value,
            from_step,
        }
    }
}

#[derive(Debug, Clone)]
pub struct NrpnDecoder {
    channels: BTreeMap<u8, NrpnChannelState>,
    emit_policy: NrpnEmitPolicy,
    step_mode: NrpnStepMode,
    strict_missing_param: bool,
}

impl NrpnDecoder {
    pub fn new(emit_policy: NrpnEmitPolicy, step_mode: NrpnStepMode) -> Self {
        Self {
            channels: BTreeMap::new(),
            emit_policy,
            step_mode,
            strict_missing_param: false,
        }
    }

    pub fn with_strict_missing_param(mut self, strict: bool) -> Self {
        self.strict_missing_param = strict;
        self
    }

    pub fn emit_policy(&self) -> NrpnEmitPolicy {
        self.emit_policy
    }

    pub fn step_mode(&self) -> NrpnStepMode {
        self.step_mode
    }

    pub fn active_channel_count(&self) -> usize {
        self.channels
            .values()
            .filter(|state| state.active_addr.is_some())
            .count()
    }

    pub fn channel_state(&self, channel: u8) -> Result<Option<&NrpnChannelState>, NrpnError> {
        validate_channel(channel)?;
        Ok(self.channels.get(&channel))
    }

    pub fn reset_channel(&mut self, channel: u8) -> Result<NrpnEvent, NrpnError> {
        validate_channel(channel)?;
        let state = self.channels.entry(channel).or_default();
        Ok(state.apply_null_reset(channel))
    }

    pub fn reset_all(&mut self) {
        for (&channel, state) in &mut self.channels {
            let _ = state.apply_null_reset(channel);
        }
    }

    pub fn process_batch(
        &mut self,
        messages: &[NrpnControlMessage],
    ) -> Result<Vec<NrpnEvent>, NrpnError> {
        let mut events = Vec::with_capacity(messages.len());
        for &msg in messages {
            events.push(self.process(msg)?);
        }
        Ok(events)
    }

    pub fn process(&mut self, msg: NrpnControlMessage) -> Result<NrpnEvent, NrpnError> {
        let channel = msg.channel;
        let cc = msg.cc;
        let value = msg.value;
        validate_channel(channel)?;
        if value > MAX_7BIT {
            return Err(NrpnError::InvalidDataByte { cc, value });
        }

        let state = self.channels.entry(channel).or_default();

        match cc {
            CC_NRPN_MSB => {
                state.pending_addr.msb = Some(value);
                state.pending_val.clear();
                self.finalize_address_selection(channel)
            }
            CC_NRPN_LSB => {
                state.pending_addr.lsb = Some(value);
                state.pending_val.clear();
                self.finalize_address_selection(channel)
            }
            CC_RPN_MSB | CC_RPN_LSB => Ok(state.clear_for_rpn(channel, cc)),
            CC_DATA_ENTRY_MSB => self.handle_data_msb(channel, value),
            CC_DATA_ENTRY_LSB => self.handle_data_lsb(channel, value),
            CC_DATA_INCREMENT => self.handle_step(channel, cc, value, true),
            CC_DATA_DECREMENT => self.handle_step(channel, cc, value, false),
            _ => Err(NrpnError::UnsupportedCc { cc }),
        }
    }

    fn finalize_address_selection(&mut self, channel: u8) -> Result<NrpnEvent, NrpnError> {
        let state = self.channels.entry(channel).or_default();
        if let Some((msb, lsb)) = state.pending_addr.complete() {
            let address = NrpnAddress::new(msb, lsb)?;
            state.pending_addr.clear();
            state.pending_val.clear();
            if address.is_null() {
                return Ok(state.apply_null_reset(channel));
            }
            state.active_addr = Some(address);
            Ok(NrpnEvent::ParameterSelected { channel, address })
        } else {
            Ok(NrpnEvent::ParameterSelectionPending {
                channel,
                msb: state.pending_addr.msb,
                lsb: state.pending_addr.lsb,
            })
        }
    }

    fn handle_data_msb(&mut self, channel: u8, value: u8) -> Result<NrpnEvent, NrpnError> {
        let state = self.channels.entry(channel).or_default();
        let Some(address) = state.active_addr else {
            return self.handle_missing_active_parameter(channel, CC_DATA_ENTRY_MSB, value);
        };
        state.pending_val.msb = Some(value);
        match self.emit_policy {
            NrpnEmitPolicy::RequireCompletePair => {
                if let Some((msb, lsb)) = state.pending_val.complete() {
                    let assembled = NrpnValue::from_msb_lsb(msb, lsb)?;
                    state.pending_val.clear();
                    Ok(state.commit_value(channel, address, assembled, false))
                } else {
                    Ok(NrpnEvent::DataAssemblyPending {
                        channel,
                        address,
                        msb: state.pending_val.msb,
                        lsb: state.pending_val.lsb,
                    })
                }
            }
            NrpnEmitPolicy::EmitOnMsbAndLsb => {
                let lsb = state.pending_val.lsb.unwrap_or(0);
                let assembled = NrpnValue::from_msb_lsb(value, lsb)?;
                Ok(state.commit_value(channel, address, assembled, false))
            }
        }
    }

    fn handle_data_lsb(&mut self, channel: u8, value: u8) -> Result<NrpnEvent, NrpnError> {
        let state = self.channels.entry(channel).or_default();
        let Some(address) = state.active_addr else {
            return self.handle_missing_active_parameter(channel, CC_DATA_ENTRY_LSB, value);
        };
        state.pending_val.lsb = Some(value);
        match self.emit_policy {
            NrpnEmitPolicy::RequireCompletePair => {
                if let Some((msb, lsb)) = state.pending_val.complete() {
                    let assembled = NrpnValue::from_msb_lsb(msb, lsb)?;
                    state.pending_val.clear();
                    Ok(state.commit_value(channel, address, assembled, false))
                } else {
                    Ok(NrpnEvent::DataAssemblyPending {
                        channel,
                        address,
                        msb: state.pending_val.msb,
                        lsb: state.pending_val.lsb,
                    })
                }
            }
            NrpnEmitPolicy::EmitOnMsbAndLsb => {
                let msb = state
                    .pending_val
                    .msb
                    .or_else(|| state.last_values.get(&address).map(|v| v.msb()))
                    .unwrap_or(0);
                let assembled = NrpnValue::from_msb_lsb(msb, value)?;
                Ok(state.commit_value(channel, address, assembled, false))
            }
        }
    }

    fn handle_step(
        &mut self,
        channel: u8,
        cc: u8,
        value: u8,
        is_increment: bool,
    ) -> Result<NrpnEvent, NrpnError> {
        let state = self.channels.entry(channel).or_default();
        let Some(address) = state.active_addr else {
            return self.handle_missing_active_parameter(channel, cc, value);
        };
        let current = state
            .last_values
            .get(&address)
            .copied()
            .unwrap_or(NrpnValue { raw: 0 });
        let delta = self.step_mode.step_size();
        let next = if is_increment {
            current.saturating_add(delta)
        } else {
            current.saturating_sub(delta)
        };
        state.pending_val.msb = Some(next.msb());
        state.pending_val.lsb = Some(next.lsb());
        Ok(state.commit_value(channel, address, next, true))
    }

    fn handle_missing_active_parameter(
        &mut self,
        channel: u8,
        cc: u8,
        value: u8,
    ) -> Result<NrpnEvent, NrpnError> {
        if let Some(state) = self.channels.get_mut(&channel) {
            state.ignored_count = state.ignored_count.saturating_add(1);
        }
        if self.strict_missing_param {
            Err(NrpnError::NoActiveParameter { channel, cc })
        } else {
            Ok(NrpnEvent::IgnoredNoActiveParameter { channel, cc, value })
        }
    }
}

pub struct NrpnEncoder;

impl NrpnEncoder {
    pub fn encode_parameter_value(
        channel: u8,
        address: NrpnAddress,
        value: NrpnValue,
        append_null_reset: bool,
    ) -> Result<Vec<NrpnControlMessage>, NrpnError> {
        validate_channel(channel)?;
        let mut out = Vec::with_capacity(if append_null_reset { 6 } else { 4 });
        out.push(NrpnControlMessage::new(
            channel,
            CC_NRPN_MSB,
            address.msb(),
        )?);
        out.push(NrpnControlMessage::new(
            channel,
            CC_NRPN_LSB,
            address.lsb(),
        )?);
        out.push(NrpnControlMessage::new(
            channel,
            CC_DATA_ENTRY_MSB,
            value.msb(),
        )?);
        out.push(NrpnControlMessage::new(
            channel,
            CC_DATA_ENTRY_LSB,
            value.lsb(),
        )?);
        if append_null_reset {
            let [msb_reset, lsb_reset] = Self::encode_null_reset(channel)?;
            out.push(msb_reset);
            out.push(lsb_reset);
        }
        Ok(out)
    }

    pub fn encode_increment(
        channel: u8,
        address: NrpnAddress,
        value: u8,
        append_null_reset: bool,
    ) -> Result<Vec<NrpnControlMessage>, NrpnError> {
        Self::encode_step(
            channel,
            address,
            CC_DATA_INCREMENT,
            value,
            append_null_reset,
        )
    }

    pub fn encode_decrement(
        channel: u8,
        address: NrpnAddress,
        value: u8,
        append_null_reset: bool,
    ) -> Result<Vec<NrpnControlMessage>, NrpnError> {
        Self::encode_step(
            channel,
            address,
            CC_DATA_DECREMENT,
            value,
            append_null_reset,
        )
    }

    pub fn encode_null_reset(channel: u8) -> Result<[NrpnControlMessage; 2], NrpnError> {
        let null_addr = NrpnAddress::null();
        let msb = NrpnControlMessage::new(channel, CC_NRPN_MSB, null_addr.msb())?;
        let lsb = NrpnControlMessage::new(channel, CC_NRPN_LSB, null_addr.lsb())?;
        Ok([msb, lsb])
    }

    fn encode_step(
        channel: u8,
        address: NrpnAddress,
        cc: u8,
        value: u8,
        append_null_reset: bool,
    ) -> Result<Vec<NrpnControlMessage>, NrpnError> {
        validate_channel(channel)?;
        let mut out = Vec::with_capacity(if append_null_reset { 5 } else { 3 });
        out.push(NrpnControlMessage::new(
            channel,
            CC_NRPN_MSB,
            address.msb(),
        )?);
        out.push(NrpnControlMessage::new(
            channel,
            CC_NRPN_LSB,
            address.lsb(),
        )?);
        out.push(NrpnControlMessage::new(channel, cc, value)?);
        if append_null_reset {
            let [msb_reset, lsb_reset] = Self::encode_null_reset(channel)?;
            out.push(msb_reset);
            out.push(lsb_reset);
        }
        Ok(out)
    }
}

fn validate_channel(channel: u8) -> Result<(), NrpnError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(NrpnError::InvalidChannel { channel });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
