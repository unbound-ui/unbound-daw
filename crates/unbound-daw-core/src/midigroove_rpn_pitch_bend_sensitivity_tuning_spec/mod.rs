use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIDI_CHANNEL_MAX: u8 = 15;
const MIDI_DATA_MAX: u8 = 127;
const MIDI_14BIT_MAX: u16 = 16_383;
const MIDI_14BIT_CENTER: u16 = 8_192;
const MIDI_COARSE_CENTER: u8 = 64;

const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_DATA_INCREMENT: u8 = 96;
const CC_DATA_DECREMENT: u8 = 97;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;

const DEFAULT_PITCH_BEND_SEMITONES: u8 = 2;
const DEFAULT_PITCH_BEND_CENTS: u8 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RpnError {
    InvalidChannel(u8),
    InvalidController(u8),
    InvalidDataValue(u8),
    InvalidPitchBendValue(u16),
    InvalidFourteenBitValue(u16),
    InvalidRpnPair { msb: u8, lsb: u8 },
}

impl fmt::Display for RpnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "非法的通道编号 {ch}，有效范围为 0..=15")
            }
            Self::InvalidController(cc) => {
                write!(f, "非法的控制器编号 {cc}，有效范围为 0..=127")
            }
            Self::InvalidDataValue(val) => {
                write!(f, "非法的数据字节 {val}，有效范围为 0..=127")
            }
            Self::InvalidPitchBendValue(val) => {
                write!(f, "非法的弯音轮 14 位数值 {val}，有效范围为 0..=16383")
            }
            Self::InvalidFourteenBitValue(val) => {
                write!(f, "非法的 14 位参数值 {val}，有效范围为 0..=16383")
            }
            Self::InvalidRpnPair { msb, lsb } => {
                write!(
                    f,
                    "非法的注册参数地址 ({msb}, {lsb})，高位与低位有效范围均为 0..=127"
                )
            }
        }
    }
}

impl std::error::Error for RpnError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RpnAddress {
    msb: u8,
    lsb: u8,
}

impl RpnAddress {
    pub fn new(msb: u8, lsb: u8) -> Result<Self, RpnError> {
        if msb > MIDI_DATA_MAX || lsb > MIDI_DATA_MAX {
            return Err(RpnError::InvalidRpnPair { msb, lsb });
        }
        Ok(Self { msb, lsb })
    }

    pub fn pitch_bend_sensitivity() -> Self {
        Self { msb: 0, lsb: 0 }
    }

    pub fn channel_fine_tuning() -> Self {
        Self { msb: 0, lsb: 1 }
    }

    pub fn channel_coarse_tuning() -> Self {
        Self { msb: 0, lsb: 2 }
    }

    pub fn null() -> Self {
        Self {
            msb: MIDI_DATA_MAX,
            lsb: MIDI_DATA_MAX,
        }
    }

    pub fn msb(self) -> u8 {
        self.msb
    }

    pub fn lsb(self) -> u8 {
        self.lsb
    }

    pub fn pair_code(self) -> u16 {
        (u16::from(self.msb) << 8) | u16::from(self.lsb)
    }

    pub fn packed_14bit(self) -> u16 {
        (u16::from(self.msb) << 7) | u16::from(self.lsb)
    }

    pub fn is_null(self) -> bool {
        self.msb == MIDI_DATA_MAX && self.lsb == MIDI_DATA_MAX
    }

    pub fn kind(self) -> RpnParameterKind {
        match (self.msb, self.lsb) {
            (0, 0) => RpnParameterKind::PitchBendSensitivity,
            (0, 1) => RpnParameterKind::ChannelFineTuning,
            (0, 2) => RpnParameterKind::ChannelCoarseTuning,
            (MIDI_DATA_MAX, MIDI_DATA_MAX) => RpnParameterKind::Null,
            _ => RpnParameterKind::Unknown {
                msb: self.msb,
                lsb: self.lsb,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RpnParameterKind {
    PitchBendSensitivity,
    ChannelFineTuning,
    ChannelCoarseTuning,
    Null,
    Unknown { msb: u8, lsb: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchBendSensitivity {
    pub semitones: u8,
    pub cents: u8,
}

impl Default for PitchBendSensitivity {
    fn default() -> Self {
        Self {
            semitones: DEFAULT_PITCH_BEND_SEMITONES,
            cents: DEFAULT_PITCH_BEND_CENTS,
        }
    }
}

impl PitchBendSensitivity {
    pub fn new(semitones: u8, cents: u8) -> Result<Self, RpnError> {
        if semitones > MIDI_DATA_MAX {
            return Err(RpnError::InvalidDataValue(semitones));
        }
        if cents > MIDI_DATA_MAX {
            return Err(RpnError::InvalidDataValue(cents));
        }
        Ok(Self { semitones, cents })
    }

    pub fn range_semitones(self) -> f64 {
        f64::from(self.semitones) + f64::from(self.cents) / 100.0
    }

    pub fn range_cents(self) -> f64 {
        f64::from(self.semitones) * 100.0 + f64::from(self.cents)
    }

    pub fn pitch_bend_offset_semitones(self, value_14bit: u16) -> Result<f64, RpnError> {
        if value_14bit > MIDI_14BIT_MAX {
            return Err(RpnError::InvalidPitchBendValue(value_14bit));
        }
        let normalized = normalize_14bit_bipolar(value_14bit);
        Ok(normalized * self.range_semitones())
    }

    pub fn pitch_bend_offset_cents(self, value_14bit: u16) -> Result<f64, RpnError> {
        let semitones = self.pitch_bend_offset_semitones(value_14bit)?;
        Ok(semitones * 100.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FineTuning {
    value_14bit: u16,
}

impl Default for FineTuning {
    fn default() -> Self {
        Self {
            value_14bit: MIDI_14BIT_CENTER,
        }
    }
}

impl FineTuning {
    pub fn from_14bit(value_14bit: u16) -> Result<Self, RpnError> {
        if value_14bit > MIDI_14BIT_MAX {
            return Err(RpnError::InvalidFourteenBitValue(value_14bit));
        }
        Ok(Self { value_14bit })
    }

    pub fn from_msb_lsb(msb: u8, lsb: u8) -> Result<Self, RpnError> {
        validate_data(msb)?;
        validate_data(lsb)?;
        let value_14bit = (u16::from(msb) << 7) | u16::from(lsb);
        Ok(Self { value_14bit })
    }

    pub fn value_14bit(self) -> u16 {
        self.value_14bit
    }

    pub fn msb(self) -> u8 {
        ((self.value_14bit >> 7) & 0x7F) as u8
    }

    pub fn lsb(self) -> u8 {
        (self.value_14bit & 0x7F) as u8
    }

    pub fn offset_cents(self) -> f64 {
        normalize_14bit_bipolar(self.value_14bit) * 100.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoarseTuning {
    msb: u8,
}

impl Default for CoarseTuning {
    fn default() -> Self {
        Self {
            msb: MIDI_COARSE_CENTER,
        }
    }
}

impl CoarseTuning {
    pub fn from_msb(msb: u8) -> Result<Self, RpnError> {
        validate_data(msb)?;
        Ok(Self { msb })
    }

    pub fn msb(self) -> u8 {
        self.msb
    }

    pub fn offset_semitones(self) -> i16 {
        i16::from(self.msb) - i16::from(MIDI_COARSE_CENTER)
    }

    pub fn offset_cents(self) -> f64 {
        f64::from(self.offset_semitones()) * 100.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlChangeMessage {
    pub channel: u8,
    pub controller: u8,
    pub value: u8,
}

impl ControlChangeMessage {
    pub fn new(channel: u8, controller: u8, value: u8) -> Result<Self, RpnError> {
        validate_channel(channel)?;
        validate_controller(controller)?;
        validate_data(value)?;
        Ok(Self {
            channel,
            controller,
            value,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RpnPolicy {
    pub reset_fine_lsb_on_msb: bool,
    pub auto_null_on_single_data_write: bool,
    pub treat_zero_inc_dec_as_one: bool,
}

impl Default for RpnPolicy {
    fn default() -> Self {
        Self {
            reset_fine_lsb_on_msb: true,
            auto_null_on_single_data_write: false,
            treat_zero_inc_dec_as_one: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RpnEvent {
    AddressPartial {
        channel: u8,
        msb: Option<u8>,
        lsb: Option<u8>,
    },
    ParameterSelected {
        channel: u8,
        address: RpnAddress,
        kind: RpnParameterKind,
    },
    ParameterClearedNull {
        channel: u8,
    },
    NrpnSelectedClearedRpn {
        channel: u8,
    },
    PitchBendSensitivityUpdated {
        channel: u8,
        sensitivity: PitchBendSensitivity,
    },
    FineTuningUpdated {
        channel: u8,
        tuning: FineTuning,
    },
    CoarseTuningUpdated {
        channel: u8,
        tuning: CoarseTuning,
    },
    IgnoredNoActiveRpn {
        channel: u8,
        controller: u8,
        value: u8,
    },
    IgnoredNrpnActive {
        channel: u8,
        controller: u8,
        value: u8,
    },
    IgnoredUnknownRpn {
        channel: u8,
        address: RpnAddress,
        controller: u8,
        value: u8,
    },
    IgnoredNonRpnController {
        channel: u8,
        controller: u8,
        value: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelRpnState {
    pending_rpn_msb: Option<u8>,
    pending_rpn_lsb: Option<u8>,
    active_rpn: Option<RpnAddress>,
    nrpn_active: bool,
    pitch_bend_sensitivity: PitchBendSensitivity,
    fine_tuning: FineTuning,
    coarse_tuning: CoarseTuning,
    last_pitch_bend_14bit: u16,
    unknown_rpn_values: BTreeMap<RpnAddress, (Option<u8>, Option<u8>)>,
    modified_parameters: BTreeSet<RpnParameterKind>,
}

impl Default for ChannelRpnState {
    fn default() -> Self {
        Self {
            pending_rpn_msb: None,
            pending_rpn_lsb: None,
            active_rpn: None,
            nrpn_active: false,
            pitch_bend_sensitivity: PitchBendSensitivity::default(),
            fine_tuning: FineTuning::default(),
            coarse_tuning: CoarseTuning::default(),
            last_pitch_bend_14bit: MIDI_14BIT_CENTER,
            unknown_rpn_values: BTreeMap::new(),
            modified_parameters: BTreeSet::new(),
        }
    }
}

impl ChannelRpnState {
    pub fn pending_rpn_msb(&self) -> Option<u8> {
        self.pending_rpn_msb
    }

    pub fn pending_rpn_lsb(&self) -> Option<u8> {
        self.pending_rpn_lsb
    }

    pub fn active_rpn(&self) -> Option<RpnAddress> {
        self.active_rpn
    }

    pub fn is_nrpn_active(&self) -> bool {
        self.nrpn_active
    }

    pub fn is_null_selected(&self) -> bool {
        self.active_rpn.is_none() && !self.nrpn_active
    }

    pub fn pitch_bend_sensitivity(&self) -> PitchBendSensitivity {
        self.pitch_bend_sensitivity
    }

    pub fn fine_tuning(&self) -> FineTuning {
        self.fine_tuning
    }

    pub fn coarse_tuning(&self) -> CoarseTuning {
        self.coarse_tuning
    }

    pub fn last_pitch_bend_14bit(&self) -> u16 {
        self.last_pitch_bend_14bit
    }

    pub fn modified_parameters(&self) -> &BTreeSet<RpnParameterKind> {
        &self.modified_parameters
    }

    pub fn unknown_rpn_pair(&self, address: RpnAddress) -> Option<(Option<u8>, Option<u8>)> {
        self.unknown_rpn_values.get(&address).copied()
    }

    pub fn total_tuning_cents(&self) -> f64 {
        self.coarse_tuning.offset_cents() + self.fine_tuning.offset_cents()
    }

    pub fn total_tuning_semitones(&self) -> f64 {
        self.total_tuning_cents() / 100.0
    }

    pub fn current_pitch_bend_offset_semitones(&self) -> f64 {
        normalize_14bit_bipolar(self.last_pitch_bend_14bit)
            * self.pitch_bend_sensitivity.range_semitones()
    }

    pub fn total_pitch_offset_semitones(&self, pitch_bend_14bit: u16) -> Result<f64, RpnError> {
        let bend = self
            .pitch_bend_sensitivity
            .pitch_bend_offset_semitones(pitch_bend_14bit)?;
        Ok(bend + self.total_tuning_semitones())
    }

    pub fn clear_selection_to_null(&mut self) {
        self.pending_rpn_msb = None;
        self.pending_rpn_lsb = None;
        self.active_rpn = None;
        self.nrpn_active = false;
    }

    pub fn reset_parameters(&mut self) {
        self.clear_selection_to_null();
        self.pitch_bend_sensitivity = PitchBendSensitivity::default();
        self.fine_tuning = FineTuning::default();
        self.coarse_tuning = CoarseTuning::default();
        self.last_pitch_bend_14bit = MIDI_14BIT_CENTER;
        self.unknown_rpn_values.clear();
        self.modified_parameters.clear();
    }
}

#[derive(Debug, Clone)]
pub struct RpnStateMachine {
    policy: RpnPolicy,
    channels: BTreeMap<u8, ChannelRpnState>,
}

impl Default for RpnStateMachine {
    fn default() -> Self {
        Self::new(RpnPolicy::default())
    }
}

impl RpnStateMachine {
    pub fn new(policy: RpnPolicy) -> Self {
        Self {
            policy,
            channels: BTreeMap::new(),
        }
    }

    pub fn policy(&self) -> RpnPolicy {
        self.policy
    }

    pub fn channel_state(&self, channel: u8) -> Result<&ChannelRpnState, RpnError> {
        validate_channel(channel)?;
        Ok(match self.channels.get(&channel) {
            Some(state) => state,
            None => default_channel_ref(),
        })
    }

    pub fn channel_state_snapshot(&self, channel: u8) -> Result<ChannelRpnState, RpnError> {
        validate_channel(channel)?;
        Ok(self.channels.get(&channel).cloned().unwrap_or_default())
    }

    pub fn active_channels(&self) -> BTreeSet<u8> {
        self.channels.keys().copied().collect()
    }

    pub fn reset_channel(&mut self, channel: u8) -> Result<(), RpnError> {
        validate_channel(channel)?;
        self.channels.remove(&channel);
        Ok(())
    }

    pub fn reset_all(&mut self) {
        self.channels.clear();
    }

    pub fn apply_pitch_bend(&mut self, channel: u8, value_14bit: u16) -> Result<f64, RpnError> {
        validate_channel(channel)?;
        if value_14bit > MIDI_14BIT_MAX {
            return Err(RpnError::InvalidPitchBendValue(value_14bit));
        }
        let state = self.channels.entry(channel).or_default();
        state.last_pitch_bend_14bit = value_14bit;
        state.total_pitch_offset_semitones(value_14bit)
    }

    pub fn apply_cc_message(&mut self, msg: ControlChangeMessage) -> Result<RpnEvent, RpnError> {
        self.apply_cc(msg.channel, msg.controller, msg.value)
    }

    pub fn apply_cc_batch(
        &mut self,
        messages: &[ControlChangeMessage],
    ) -> Result<Vec<RpnEvent>, RpnError> {
        let mut events = Vec::with_capacity(messages.len());
        for msg in messages {
            events.push(self.apply_cc_message(*msg)?);
        }
        Ok(events)
    }

    pub fn apply_cc(
        &mut self,
        channel: u8,
        controller: u8,
        value: u8,
    ) -> Result<RpnEvent, RpnError> {
        validate_channel(channel)?;
        validate_controller(controller)?;
        validate_data(value)?;

        let state = self.channels.entry(channel).or_default();

        match controller {
            CC_RPN_MSB => {
                state.nrpn_active = false;
                state.pending_rpn_msb = Some(value);
                Ok(resolve_address_selection(channel, state))
            }
            CC_RPN_LSB => {
                state.nrpn_active = false;
                state.pending_rpn_lsb = Some(value);
                Ok(resolve_address_selection(channel, state))
            }
            CC_NRPN_MSB | CC_NRPN_LSB => {
                state.nrpn_active = true;
                state.pending_rpn_msb = None;
                state.pending_rpn_lsb = None;
                state.active_rpn = None;
                Ok(RpnEvent::NrpnSelectedClearedRpn { channel })
            }
            CC_DATA_ENTRY_MSB => Ok(apply_data_entry_msb(channel, state, value, self.policy)),
            CC_DATA_ENTRY_LSB => Ok(apply_data_entry_lsb(channel, state, value, self.policy)),
            CC_DATA_INCREMENT => Ok(apply_data_step(channel, state, value, true, self.policy)),
            CC_DATA_DECREMENT => Ok(apply_data_step(channel, state, value, false, self.policy)),
            _ => Ok(RpnEvent::IgnoredNonRpnController {
                channel,
                controller,
                value,
            }),
        }
    }

    pub fn finish_channel_with_null(&mut self, channel: u8) -> Result<Vec<RpnEvent>, RpnError> {
        validate_channel(channel)?;
        let e1 = self.apply_cc(channel, CC_RPN_MSB, MIDI_DATA_MAX)?;
        let e2 = self.apply_cc(channel, CC_RPN_LSB, MIDI_DATA_MAX)?;
        Ok(vec![e1, e2])
    }
}

pub fn encode_rpn_null_tail(channel: u8) -> Result<Vec<ControlChangeMessage>, RpnError> {
    validate_channel(channel)?;
    Ok(vec![
        ControlChangeMessage::new(channel, CC_RPN_MSB, MIDI_DATA_MAX)?,
        ControlChangeMessage::new(channel, CC_RPN_LSB, MIDI_DATA_MAX)?,
    ])
}

pub fn encode_pitch_bend_sensitivity(
    channel: u8,
    sensitivity: PitchBendSensitivity,
    append_null: bool,
) -> Result<Vec<ControlChangeMessage>, RpnError> {
    validate_channel(channel)?;
    let mut out = vec![
        ControlChangeMessage::new(channel, CC_RPN_MSB, 0)?,
        ControlChangeMessage::new(channel, CC_RPN_LSB, 0)?,
        ControlChangeMessage::new(channel, CC_DATA_ENTRY_MSB, sensitivity.semitones)?,
        ControlChangeMessage::new(channel, CC_DATA_ENTRY_LSB, sensitivity.cents)?,
    ];
    if append_null {
        out.extend(encode_rpn_null_tail(channel)?);
    }
    Ok(out)
}

pub fn encode_fine_tuning(
    channel: u8,
    tuning: FineTuning,
    append_null: bool,
) -> Result<Vec<ControlChangeMessage>, RpnError> {
    validate_channel(channel)?;
    let mut out = vec![
        ControlChangeMessage::new(channel, CC_RPN_MSB, 0)?,
        ControlChangeMessage::new(channel, CC_RPN_LSB, 1)?,
        ControlChangeMessage::new(channel, CC_DATA_ENTRY_MSB, tuning.msb())?,
        ControlChangeMessage::new(channel, CC_DATA_ENTRY_LSB, tuning.lsb())?,
    ];
    if append_null {
        out.extend(encode_rpn_null_tail(channel)?);
    }
    Ok(out)
}

pub fn encode_coarse_tuning(
    channel: u8,
    tuning: CoarseTuning,
    append_null: bool,
) -> Result<Vec<ControlChangeMessage>, RpnError> {
    validate_channel(channel)?;
    let mut out = vec![
        ControlChangeMessage::new(channel, CC_RPN_MSB, 0)?,
        ControlChangeMessage::new(channel, CC_RPN_LSB, 2)?,
        ControlChangeMessage::new(channel, CC_DATA_ENTRY_MSB, tuning.msb())?,
    ];
    if append_null {
        out.extend(encode_rpn_null_tail(channel)?);
    }
    Ok(out)
}

fn default_channel_ref() -> &'static ChannelRpnState {
    static DEFAULT_STATE: std::sync::OnceLock<ChannelRpnState> = std::sync::OnceLock::new();
    DEFAULT_STATE.get_or_init(ChannelRpnState::default)
}

fn validate_channel(channel: u8) -> Result<(), RpnError> {
    if channel > MIDI_CHANNEL_MAX {
        return Err(RpnError::InvalidChannel(channel));
    }
    Ok(())
}

fn validate_controller(controller: u8) -> Result<(), RpnError> {
    if controller > MIDI_DATA_MAX {
        return Err(RpnError::InvalidController(controller));
    }
    Ok(())
}

fn validate_data(value: u8) -> Result<(), RpnError> {
    if value > MIDI_DATA_MAX {
        return Err(RpnError::InvalidDataValue(value));
    }
    Ok(())
}

fn normalize_14bit_bipolar(value_14bit: u16) -> f64 {
    if value_14bit == MIDI_14BIT_CENTER {
        0.0
    } else if value_14bit < MIDI_14BIT_CENTER {
        (f64::from(value_14bit) - f64::from(MIDI_14BIT_CENTER)) / f64::from(MIDI_14BIT_CENTER)
    } else {
        (f64::from(value_14bit) - f64::from(MIDI_14BIT_CENTER))
            / f64::from(MIDI_14BIT_MAX - MIDI_14BIT_CENTER)
    }
}

fn resolve_address_selection(channel: u8, state: &mut ChannelRpnState) -> RpnEvent {
    match (state.pending_rpn_msb, state.pending_rpn_lsb) {
        (Some(msb), Some(lsb)) => {
            let address = RpnAddress { msb, lsb };
            if address.is_null() {
                state.clear_selection_to_null();
                RpnEvent::ParameterClearedNull { channel }
            } else {
                state.active_rpn = Some(address);
                RpnEvent::ParameterSelected {
                    channel,
                    address,
                    kind: address.kind(),
                }
            }
        }
        (msb, lsb) => RpnEvent::AddressPartial { channel, msb, lsb },
    }
}

fn check_active_target(
    channel: u8,
    state: &ChannelRpnState,
    controller: u8,
    value: u8,
) -> Result<RpnAddress, RpnEvent> {
    if state.nrpn_active {
        return Err(RpnEvent::IgnoredNrpnActive {
            channel,
            controller,
            value,
        });
    }
    match state.active_rpn {
        Some(address) => Ok(address),
        None => Err(RpnEvent::IgnoredNoActiveRpn {
            channel,
            controller,
            value,
        }),
    }
}

fn apply_data_entry_msb(
    channel: u8,
    state: &mut ChannelRpnState,
    value: u8,
    policy: RpnPolicy,
) -> RpnEvent {
    let address = match check_active_target(channel, state, CC_DATA_ENTRY_MSB, value) {
        Ok(addr) => addr,
        Err(evt) => return evt,
    };

    let event = match address.kind() {
        RpnParameterKind::PitchBendSensitivity => {
            state.pitch_bend_sensitivity.semitones = value;
            state
                .modified_parameters
                .insert(RpnParameterKind::PitchBendSensitivity);
            RpnEvent::PitchBendSensitivityUpdated {
                channel,
                sensitivity: state.pitch_bend_sensitivity,
            }
        }
        RpnParameterKind::ChannelFineTuning => {
            let lsb = if policy.reset_fine_lsb_on_msb {
                0
            } else {
                state.fine_tuning.lsb()
            };
            let packed = (u16::from(value) << 7) | u16::from(lsb);
            state.fine_tuning = FineTuning {
                value_14bit: packed,
            };
            state
                .modified_parameters
                .insert(RpnParameterKind::ChannelFineTuning);
            RpnEvent::FineTuningUpdated {
                channel,
                tuning: state.fine_tuning,
            }
        }
        RpnParameterKind::ChannelCoarseTuning => {
            state.coarse_tuning = CoarseTuning { msb: value };
            state
                .modified_parameters
                .insert(RpnParameterKind::ChannelCoarseTuning);
            RpnEvent::CoarseTuningUpdated {
                channel,
                tuning: state.coarse_tuning,
            }
        }
        RpnParameterKind::Null => RpnEvent::ParameterClearedNull { channel },
        RpnParameterKind::Unknown { .. } => {
            let slot = state
                .unknown_rpn_values
                .entry(address)
                .or_insert((None, None));
            slot.0 = Some(value);
            RpnEvent::IgnoredUnknownRpn {
                channel,
                address,
                controller: CC_DATA_ENTRY_MSB,
                value,
            }
        }
    };

    if policy.auto_null_on_single_data_write {
        state.clear_selection_to_null();
    }
    event
}

fn apply_data_entry_lsb(
    channel: u8,
    state: &mut ChannelRpnState,
    value: u8,
    policy: RpnPolicy,
) -> RpnEvent {
    let address = match check_active_target(channel, state, CC_DATA_ENTRY_LSB, value) {
        Ok(addr) => addr,
        Err(evt) => return evt,
    };

    let event = match address.kind() {
        RpnParameterKind::PitchBendSensitivity => {
            state.pitch_bend_sensitivity.cents = value;
            state
                .modified_parameters
                .insert(RpnParameterKind::PitchBendSensitivity);
            RpnEvent::PitchBendSensitivityUpdated {
                channel,
                sensitivity: state.pitch_bend_sensitivity,
            }
        }
        RpnParameterKind::ChannelFineTuning => {
            let msb = state.fine_tuning.msb();
            let packed = (u16::from(msb) << 7) | u16::from(value);
            state.fine_tuning = FineTuning {
                value_14bit: packed,
            };
            state
                .modified_parameters
                .insert(RpnParameterKind::ChannelFineTuning);
            RpnEvent::FineTuningUpdated {
                channel,
                tuning: state.fine_tuning,
            }
        }
        RpnParameterKind::ChannelCoarseTuning => {
            state
                .modified_parameters
                .insert(RpnParameterKind::ChannelCoarseTuning);
            RpnEvent::CoarseTuningUpdated {
                channel,
                tuning: state.coarse_tuning,
            }
        }
        RpnParameterKind::Null => RpnEvent::ParameterClearedNull { channel },
        RpnParameterKind::Unknown { .. } => {
            let slot = state
                .unknown_rpn_values
                .entry(address)
                .or_insert((None, None));
            slot.1 = Some(value);
            RpnEvent::IgnoredUnknownRpn {
                channel,
                address,
                controller: CC_DATA_ENTRY_LSB,
                value,
            }
        }
    };

    if policy.auto_null_on_single_data_write {
        state.clear_selection_to_null();
    }
    event
}

fn apply_data_step(
    channel: u8,
    state: &mut ChannelRpnState,
    raw_step: u8,
    is_increment: bool,
    policy: RpnPolicy,
) -> RpnEvent {
    let controller = if is_increment {
        CC_DATA_INCREMENT
    } else {
        CC_DATA_DECREMENT
    };
    let address = match check_active_target(channel, state, controller, raw_step) {
        Ok(addr) => addr,
        Err(evt) => return evt,
    };

    let step = if raw_step == 0 && policy.treat_zero_inc_dec_as_one {
        1_u16
    } else {
        u16::from(raw_step)
    };

    match address.kind() {
        RpnParameterKind::PitchBendSensitivity => {
            let current = u16::from(state.pitch_bend_sensitivity.semitones);
            let next = if is_increment {
                current.saturating_add(step).min(u16::from(MIDI_DATA_MAX))
            } else {
                current.saturating_sub(step)
            };
            state.pitch_bend_sensitivity.semitones = next as u8;
            state
                .modified_parameters
                .insert(RpnParameterKind::PitchBendSensitivity);
            RpnEvent::PitchBendSensitivityUpdated {
                channel,
                sensitivity: state.pitch_bend_sensitivity,
            }
        }
        RpnParameterKind::ChannelFineTuning => {
            let current = state.fine_tuning.value_14bit;
            let next = if is_increment {
                current.saturating_add(step).min(MIDI_14BIT_MAX)
            } else {
                current.saturating_sub(step)
            };
            state.fine_tuning = FineTuning { value_14bit: next };
            state
                .modified_parameters
                .insert(RpnParameterKind::ChannelFineTuning);
            RpnEvent::FineTuningUpdated {
                channel,
                tuning: state.fine_tuning,
            }
        }
        RpnParameterKind::ChannelCoarseTuning => {
            let current = u16::from(state.coarse_tuning.msb);
            let next = if is_increment {
                current.saturating_add(step).min(u16::from(MIDI_DATA_MAX))
            } else {
                current.saturating_sub(step)
            };
            state.coarse_tuning = CoarseTuning { msb: next as u8 };
            state
                .modified_parameters
                .insert(RpnParameterKind::ChannelCoarseTuning);
            RpnEvent::CoarseTuningUpdated {
                channel,
                tuning: state.coarse_tuning,
            }
        }
        RpnParameterKind::Null => RpnEvent::ParameterClearedNull { channel },
        RpnParameterKind::Unknown { .. } => RpnEvent::IgnoredUnknownRpn {
            channel,
            address,
            controller,
            value: raw_step,
        },
    }
}

#[cfg(test)]
mod tests;
