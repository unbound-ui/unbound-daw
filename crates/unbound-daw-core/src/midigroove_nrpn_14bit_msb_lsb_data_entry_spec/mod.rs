use std::collections::{BTreeMap, BTreeSet};

const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_DATA_INCREMENT: u8 = 96;
const CC_DATA_DECREMENT: u8 = 97;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const MAX_CHANNEL: u8 = 15;
const MAX_7BIT: u8 = 127;
const MAX_14BIT: u16 = 16_383;
const NULL_PARAM_BYTE: u8 = 127;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ParameterKind {
    Nrpn,
    Rpn,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Default)]
pub struct ParamAddress {
    pub msb: u8,
    pub lsb: u8,
}

impl ParamAddress {
    pub fn new(msb: u8, lsb: u8) -> Result<Self, NrpnSpecError> {
        if msb > MAX_7BIT || lsb > MAX_7BIT {
            return Err(NrpnSpecError::InvalidAddressByte { msb, lsb });
        }
        Ok(Self { msb, lsb })
    }

    pub fn null_address() -> Self {
        Self {
            msb: NULL_PARAM_BYTE,
            lsb: NULL_PARAM_BYTE,
        }
    }

    pub fn is_null(self) -> bool {
        self.msb == NULL_PARAM_BYTE && self.lsb == NULL_PARAM_BYTE
    }

    pub fn to_u14(self) -> u16 {
        (u16::from(self.msb) << 7) | u16::from(self.lsb)
    }

    pub fn from_u14(value: u16) -> Result<Self, NrpnSpecError> {
        if value > MAX_14BIT {
            return Err(NrpnSpecError::Invalid14BitValue { value });
        }
        Ok(Self {
            msb: ((value >> 7) & 0x7f) as u8,
            lsb: (value & 0x7f) as u8,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Default)]
pub struct Data14Bit {
    pub msb: u8,
    pub lsb: u8,
}

impl Data14Bit {
    pub fn new(msb: u8, lsb: u8) -> Result<Self, NrpnSpecError> {
        if msb > MAX_7BIT {
            return Err(NrpnSpecError::InvalidDataByte {
                cc: CC_DATA_ENTRY_MSB,
                value: msb,
            });
        }
        if lsb > MAX_7BIT {
            return Err(NrpnSpecError::InvalidDataByte {
                cc: CC_DATA_ENTRY_LSB,
                value: lsb,
            });
        }
        Ok(Self { msb, lsb })
    }

    pub fn from_u14(value: u16) -> Result<Self, NrpnSpecError> {
        if value > MAX_14BIT {
            return Err(NrpnSpecError::Invalid14BitValue { value });
        }
        Ok(Self {
            msb: ((value >> 7) & 0x7f) as u8,
            lsb: (value & 0x7f) as u8,
        })
    }

    pub fn to_u14(self) -> u16 {
        (u16::from(self.msb) << 7) | u16::from(self.lsb)
    }

    pub fn to_normalized_f64(self) -> f64 {
        f64::from(self.to_u14()) / f64::from(MAX_14BIT)
    }

    pub fn from_normalized_f64(norm: f64) -> Result<Self, NrpnSpecError> {
        if !norm.is_finite() || !(0.0..=1.0).contains(&norm) {
            return Err(NrpnSpecError::InvalidNormalizedValue);
        }
        let scaled = (norm * f64::from(MAX_14BIT)).round();
        let bounded = scaled.clamp(0.0, f64::from(MAX_14BIT)) as u16;
        Self::from_u14(bounded)
    }

    pub fn checked_add_delta(self, delta: i32) -> (Self, bool) {
        let base = i32::from(self.to_u14());
        let max_val = i32::from(MAX_14BIT);
        let raw = base.saturating_add(delta);
        let clamped = raw.clamp(0, max_val);
        let saturated = raw != clamped;
        let val = clamped as u16;
        (
            Self {
                msb: ((val >> 7) & 0x7f) as u8,
                lsb: (val & 0x7f) as u8,
            },
            saturated,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum NrpnCommitMode {
    #[default]
    RequireMsbAndLsb,
    AllowMsbOnly,
    ImmediatePerByte,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NrpnCcInput {
    pub channel: u8,
    pub cc: u8,
    pub value: u8,
    pub tick: u64,
}

impl NrpnCcInput {
    pub fn new(channel: u8, cc: u8, value: u8, tick: u64) -> Result<Self, NrpnSpecError> {
        validate_channel(channel)?;
        if cc > MAX_7BIT {
            return Err(NrpnSpecError::InvalidDataByte { cc, value: cc });
        }
        if value > MAX_7BIT {
            return Err(NrpnSpecError::InvalidDataByte { cc, value });
        }
        Ok(Self {
            channel,
            cc,
            value,
            tick,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NrpnSpecEvent {
    IgnoredNonParamCc {
        channel: u8,
        cc: u8,
    },
    AddressSelecting {
        channel: u8,
        kind: ParameterKind,
        msb: Option<u8>,
        lsb: Option<u8>,
        tick: u64,
    },
    AddressSelected {
        channel: u8,
        kind: ParameterKind,
        address: ParamAddress,
        tick: u64,
    },
    DataStaged {
        channel: u8,
        kind: ParameterKind,
        address: ParamAddress,
        msb: Option<u8>,
        lsb: Option<u8>,
        tick: u64,
    },
    Committed {
        channel: u8,
        kind: ParameterKind,
        address: ParamAddress,
        value: Data14Bit,
        saturated: bool,
        tick: u64,
    },
    ResetToNull {
        channel: u8,
        previous_kind: Option<ParameterKind>,
        previous_address: Option<ParamAddress>,
        via_kind: ParameterKind,
        tick: u64,
    },
    StrayDataIgnored {
        channel: u8,
        cc: u8,
        tick: u64,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NrpnSpecError {
    InvalidChannel { channel: u8 },
    InvalidDataByte { cc: u8, value: u8 },
    InvalidAddressByte { msb: u8, lsb: u8 },
    Invalid14BitValue { value: u16 },
    InvalidNormalizedValue,
    InvalidStepSize { step: u16 },
    InvalidTimeoutTicks { ticks: u64 },
    EmptyStream,
}

impl core::fmt::Display for NrpnSpecError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道超出范围：{}（有效范围 0..=15）", channel)
            }
            Self::InvalidDataByte { cc, value } => {
                write!(
                    f,
                    "MIDI CC{} 字节值超出 7 位范围：{}（有效范围 0..=127）",
                    cc, value
                )
            }
            Self::InvalidAddressByte { msb, lsb } => {
                write!(
                    f,
                    "参数地址字节超出 7 位范围：MSB={} LSB={}（有效范围 0..=127）",
                    msb, lsb
                )
            }
            Self::Invalid14BitValue { value } => {
                write!(f, "14 位参数值超出范围：{}（有效范围 0..=16383）", value)
            }
            Self::InvalidNormalizedValue => {
                write!(f, "归一化数值必须是 0.0..=1.0 范围内的有限浮点数")
            }
            Self::InvalidStepSize { step } => {
                write!(f, "增减步长超出范围：{}（有效范围 1..=16383）", step)
            }
            Self::InvalidTimeoutTicks { ticks } => {
                write!(f, "状态超时阈值无效：{}（必须大于 0）", ticks)
            }
            Self::EmptyStream => write!(f, "MIDI CC 输入流不能为空"),
        }
    }
}

impl std::error::Error for NrpnSpecError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NrpnSpecConfig {
    pub commit_mode: NrpnCommitMode,
    pub increment_step: u16,
    pub reset_staging_on_address_change: bool,
    pub stale_timeout_ticks: Option<u64>,
}

impl Default for NrpnSpecConfig {
    fn default() -> Self {
        Self {
            commit_mode: NrpnCommitMode::RequireMsbAndLsb,
            increment_step: 1,
            reset_staging_on_address_change: true,
            stale_timeout_ticks: None,
        }
    }
}

impl NrpnSpecConfig {
    pub fn validate(&self) -> Result<(), NrpnSpecError> {
        if self.increment_step == 0 || self.increment_step > MAX_14BIT {
            return Err(NrpnSpecError::InvalidStepSize {
                step: self.increment_step,
            });
        }
        if let Some(ticks) = self.stale_timeout_ticks
            && ticks == 0
        {
            return Err(NrpnSpecError::InvalidTimeoutTicks { ticks });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub struct ChannelParamState {
    pub active_kind: Option<ParameterKind>,
    pub pending_msb: Option<u8>,
    pub pending_lsb: Option<u8>,
    pub selected_address: Option<ParamAddress>,
    pub staged_data_msb: Option<u8>,
    pub staged_data_lsb: Option<u8>,
    pub last_committed: BTreeMap<(ParameterKind, ParamAddress), Data14Bit>,
    pub last_event_tick: Option<u64>,
    pub committed_count: u64,
    pub stray_data_count: u64,
    pub null_reset_count: u64,
    switched_from_kind: Option<ParameterKind>,
    switched_from_address: Option<ParamAddress>,
}

impl ChannelParamState {
    pub fn has_incomplete_staging(&self) -> bool {
        let pending_incomplete = self.pending_msb.is_some() != self.pending_lsb.is_some();
        let data_incomplete = self.staged_data_msb.is_some() || self.staged_data_lsb.is_some();
        pending_incomplete || data_incomplete
    }

    pub fn clear_selection(&mut self) {
        self.active_kind = None;
        self.pending_msb = None;
        self.pending_lsb = None;
        self.selected_address = None;
        self.staged_data_msb = None;
        self.staged_data_lsb = None;
        self.switched_from_kind = None;
        self.switched_from_address = None;
    }

    fn clear_incomplete(&mut self) {
        if self.pending_msb.is_some() != self.pending_lsb.is_some() {
            self.pending_msb = None;
            self.pending_lsb = None;
            self.switched_from_kind = None;
            self.switched_from_address = None;
        }
        self.staged_data_msb = None;
        self.staged_data_lsb = None;
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NrpnDecoder {
    config: NrpnSpecConfig,
    channels: BTreeMap<u8, ChannelParamState>,
}

impl NrpnDecoder {
    pub fn new(config: NrpnSpecConfig) -> Result<Self, NrpnSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            channels: BTreeMap::new(),
        })
    }

    pub fn with_defaults() -> Self {
        Self {
            config: NrpnSpecConfig::default(),
            channels: BTreeMap::new(),
        }
    }

    pub fn config(&self) -> NrpnSpecConfig {
        self.config
    }

    pub fn process_cc(&mut self, input: NrpnCcInput) -> Result<NrpnSpecEvent, NrpnSpecError> {
        validate_channel(input.channel)?;
        if input.cc > MAX_7BIT {
            return Err(NrpnSpecError::InvalidDataByte {
                cc: input.cc,
                value: input.cc,
            });
        }
        if input.value > MAX_7BIT {
            return Err(NrpnSpecError::InvalidDataByte {
                cc: input.cc,
                value: input.value,
            });
        }

        let state = self.channels.entry(input.channel).or_default();

        if let (Some(limit), Some(prev_tick)) =
            (self.config.stale_timeout_ticks, state.last_event_tick)
            && input.tick.saturating_sub(prev_tick) > limit
        {
            state.clear_incomplete();
        }

        state.last_event_tick = Some(input.tick);

        match input.cc {
            CC_NRPN_MSB => handle_address_byte(
                state,
                input.channel,
                ParameterKind::Nrpn,
                true,
                input.value,
                input.tick,
                self.config.reset_staging_on_address_change,
            ),
            CC_NRPN_LSB => handle_address_byte(
                state,
                input.channel,
                ParameterKind::Nrpn,
                false,
                input.value,
                input.tick,
                self.config.reset_staging_on_address_change,
            ),
            CC_RPN_MSB => handle_address_byte(
                state,
                input.channel,
                ParameterKind::Rpn,
                true,
                input.value,
                input.tick,
                self.config.reset_staging_on_address_change,
            ),
            CC_RPN_LSB => handle_address_byte(
                state,
                input.channel,
                ParameterKind::Rpn,
                false,
                input.value,
                input.tick,
                self.config.reset_staging_on_address_change,
            ),
            CC_DATA_ENTRY_MSB => handle_data_byte(
                state,
                input.channel,
                CC_DATA_ENTRY_MSB,
                true,
                input.value,
                input.tick,
                self.config.commit_mode,
            ),
            CC_DATA_ENTRY_LSB => handle_data_byte(
                state,
                input.channel,
                CC_DATA_ENTRY_LSB,
                false,
                input.value,
                input.tick,
                self.config.commit_mode,
            ),
            CC_DATA_INCREMENT => handle_step(
                state,
                input.channel,
                CC_DATA_INCREMENT,
                i32::from(self.config.increment_step),
                input.tick,
            ),
            CC_DATA_DECREMENT => handle_step(
                state,
                input.channel,
                CC_DATA_DECREMENT,
                -i32::from(self.config.increment_step),
                input.tick,
            ),
            _ => Ok(NrpnSpecEvent::IgnoredNonParamCc {
                channel: input.channel,
                cc: input.cc,
            }),
        }
    }

    pub fn process_batch(
        &mut self,
        inputs: &[NrpnCcInput],
    ) -> Result<Vec<NrpnSpecEvent>, NrpnSpecError> {
        let mut events = Vec::with_capacity(inputs.len());
        for item in inputs {
            events.push(self.process_cc(*item)?);
        }
        Ok(events)
    }

    pub fn active_selection(
        &self,
        channel: u8,
    ) -> Result<Option<(ParameterKind, ParamAddress)>, NrpnSpecError> {
        validate_channel(channel)?;
        let Some(state) = self.channels.get(&channel) else {
            return Ok(None);
        };
        match (state.active_kind, state.selected_address) {
            (Some(kind), Some(address)) => Ok(Some((kind, address))),
            _ => Ok(None),
        }
    }

    pub fn last_value(
        &self,
        channel: u8,
        kind: ParameterKind,
        address: ParamAddress,
    ) -> Result<Option<Data14Bit>, NrpnSpecError> {
        validate_channel(channel)?;
        let Some(state) = self.channels.get(&channel) else {
            return Ok(None);
        };
        Ok(state.last_committed.get(&(kind, address)).copied())
    }

    pub fn channel_state(&self, channel: u8) -> Result<Option<&ChannelParamState>, NrpnSpecError> {
        validate_channel(channel)?;
        Ok(self.channels.get(&channel))
    }

    pub fn tracked_channels(&self) -> BTreeSet<u8> {
        self.channels.keys().copied().collect()
    }

    pub fn reset_channel(&mut self, channel: u8) -> Result<(), NrpnSpecError> {
        validate_channel(channel)?;
        self.channels.remove(&channel);
        Ok(())
    }

    pub fn reset_all(&mut self) {
        self.channels.clear();
    }
}

fn validate_channel(channel: u8) -> Result<(), NrpnSpecError> {
    if channel > MAX_CHANNEL {
        return Err(NrpnSpecError::InvalidChannel { channel });
    }
    Ok(())
}

fn handle_address_byte(
    state: &mut ChannelParamState,
    channel: u8,
    kind: ParameterKind,
    is_msb: bool,
    value: u8,
    tick: u64,
    reset_staging_on_change: bool,
) -> Result<NrpnSpecEvent, NrpnSpecError> {
    let kind_switched = match state.active_kind {
        Some(prev) => prev != kind,
        None => false,
    };
    if kind_switched {
        state.switched_from_kind = state.active_kind;
        state.switched_from_address = state.selected_address;
        state.pending_msb = None;
        state.pending_lsb = None;
        state.selected_address = None;
        state.staged_data_msb = None;
        state.staged_data_lsb = None;
    }

    state.active_kind = Some(kind);
    if is_msb {
        state.pending_msb = Some(value);
    } else {
        state.pending_lsb = Some(value);
    }

    match (state.pending_msb, state.pending_lsb) {
        (Some(msb), Some(lsb)) => {
            let address = ParamAddress::new(msb, lsb)?;
            if address.is_null() {
                let previous_kind = match state.switched_from_kind {
                    Some(k) => Some(k),
                    None => Some(kind),
                };
                let previous_address = match state.switched_from_address {
                    Some(a) => Some(a),
                    None => state.selected_address,
                };
                state.clear_selection();
                state.null_reset_count = state.null_reset_count.saturating_add(1);
                Ok(NrpnSpecEvent::ResetToNull {
                    channel,
                    previous_kind,
                    previous_address,
                    via_kind: kind,
                    tick,
                })
            } else {
                let address_changed = match state.selected_address {
                    Some(prev) => prev != address,
                    None => true,
                };
                state.switched_from_kind = None;
                state.switched_from_address = None;
                state.selected_address = Some(address);
                if reset_staging_on_change || address_changed {
                    state.staged_data_msb = None;
                    state.staged_data_lsb = None;
                }
                Ok(NrpnSpecEvent::AddressSelected {
                    channel,
                    kind,
                    address,
                    tick,
                })
            }
        }
        (msb, lsb) => Ok(NrpnSpecEvent::AddressSelecting {
            channel,
            kind,
            msb,
            lsb,
            tick,
        }),
    }
}

fn handle_data_byte(
    state: &mut ChannelParamState,
    channel: u8,
    cc: u8,
    is_msb: bool,
    value: u8,
    tick: u64,
    commit_mode: NrpnCommitMode,
) -> Result<NrpnSpecEvent, NrpnSpecError> {
    let (kind, address) = match (state.active_kind, state.selected_address) {
        (Some(k), Some(addr)) => (k, addr),
        _ => {
            state.stray_data_count = state.stray_data_count.saturating_add(1);
            return Ok(NrpnSpecEvent::StrayDataIgnored { channel, cc, tick });
        }
    };

    if is_msb {
        state.staged_data_msb = Some(value);
    } else {
        state.staged_data_lsb = Some(value);
    }

    let maybe_commit = match commit_mode {
        NrpnCommitMode::RequireMsbAndLsb => match (state.staged_data_msb, state.staged_data_lsb) {
            (Some(msb), Some(lsb)) => Some((msb, lsb, true)),
            _ => None,
        },
        NrpnCommitMode::AllowMsbOnly => match (state.staged_data_msb, state.staged_data_lsb) {
            (Some(msb), Some(lsb)) => Some((msb, lsb, true)),
            (Some(msb), None) if is_msb => Some((msb, 0, false)),
            _ => None,
        },
        NrpnCommitMode::ImmediatePerByte => {
            let prev = match state.last_committed.get(&(kind, address)) {
                Some(v) => *v,
                None => Data14Bit::default(),
            };
            let msb = match state.staged_data_msb {
                Some(m) => m,
                None => prev.msb,
            };
            let lsb = match state.staged_data_lsb {
                Some(l) => l,
                None => prev.lsb,
            };
            Some((msb, lsb, false))
        }
    };

    match maybe_commit {
        Some((msb, lsb, clear_staging)) => {
            let data = Data14Bit::new(msb, lsb)?;
            state.last_committed.insert((kind, address), data);
            state.committed_count = state.committed_count.saturating_add(1);
            if clear_staging {
                state.staged_data_msb = None;
                state.staged_data_lsb = None;
            }
            Ok(NrpnSpecEvent::Committed {
                channel,
                kind,
                address,
                value: data,
                saturated: false,
                tick,
            })
        }
        None => Ok(NrpnSpecEvent::DataStaged {
            channel,
            kind,
            address,
            msb: state.staged_data_msb,
            lsb: state.staged_data_lsb,
            tick,
        }),
    }
}

fn handle_step(
    state: &mut ChannelParamState,
    channel: u8,
    cc: u8,
    delta: i32,
    tick: u64,
) -> Result<NrpnSpecEvent, NrpnSpecError> {
    let (kind, address) = match (state.active_kind, state.selected_address) {
        (Some(k), Some(addr)) => (k, addr),
        _ => {
            state.stray_data_count = state.stray_data_count.saturating_add(1);
            return Ok(NrpnSpecEvent::StrayDataIgnored { channel, cc, tick });
        }
    };

    let base = match (state.staged_data_msb, state.staged_data_lsb) {
        (Some(msb), Some(lsb)) => Data14Bit::new(msb, lsb)?,
        _ => match state.last_committed.get(&(kind, address)) {
            Some(v) => *v,
            None => Data14Bit::default(),
        },
    };

    let (next, saturated) = base.checked_add_delta(delta);
    state.last_committed.insert((kind, address), next);
    state.committed_count = state.committed_count.saturating_add(1);
    state.staged_data_msb = None;
    state.staged_data_lsb = None;

    Ok(NrpnSpecEvent::Committed {
        channel,
        kind,
        address,
        value: next,
        saturated,
        tick,
    })
}

pub fn encode_rpn_null_reset(
    channel: u8,
    base_tick: u64,
    tick_step: u64,
) -> Result<[NrpnCcInput; 2], NrpnSpecError> {
    validate_channel(channel)?;
    Ok([
        NrpnCcInput {
            channel,
            cc: CC_RPN_MSB,
            value: NULL_PARAM_BYTE,
            tick: base_tick,
        },
        NrpnCcInput {
            channel,
            cc: CC_RPN_LSB,
            value: NULL_PARAM_BYTE,
            tick: base_tick.saturating_add(tick_step),
        },
    ])
}

pub fn encode_param_write(
    channel: u8,
    kind: ParameterKind,
    address: ParamAddress,
    value: Data14Bit,
    base_tick: u64,
    tick_step: u64,
    append_rpn_null: bool,
) -> Result<Vec<NrpnCcInput>, NrpnSpecError> {
    validate_channel(channel)?;
    let (msb_cc, lsb_cc) = match kind {
        ParameterKind::Nrpn => (CC_NRPN_MSB, CC_NRPN_LSB),
        ParameterKind::Rpn => (CC_RPN_MSB, CC_RPN_LSB),
    };
    let mut out = Vec::with_capacity(if append_rpn_null { 6 } else { 4 });
    let mut t = base_tick;
    out.push(NrpnCcInput {
        channel,
        cc: msb_cc,
        value: address.msb,
        tick: t,
    });
    t = t.saturating_add(tick_step);
    out.push(NrpnCcInput {
        channel,
        cc: lsb_cc,
        value: address.lsb,
        tick: t,
    });
    t = t.saturating_add(tick_step);
    out.push(NrpnCcInput {
        channel,
        cc: CC_DATA_ENTRY_MSB,
        value: value.msb,
        tick: t,
    });
    t = t.saturating_add(tick_step);
    out.push(NrpnCcInput {
        channel,
        cc: CC_DATA_ENTRY_LSB,
        value: value.lsb,
        tick: t,
    });
    if append_rpn_null {
        t = t.saturating_add(tick_step);
        let pair = encode_rpn_null_reset(channel, t, tick_step)?;
        out.push(pair[0]);
        out.push(pair[1]);
    }
    Ok(out)
}

pub fn encode_param_step(
    channel: u8,
    kind: ParameterKind,
    address: ParamAddress,
    increment: bool,
    count: usize,
    base_tick: u64,
    tick_step: u64,
    append_rpn_null: bool,
) -> Result<Vec<NrpnCcInput>, NrpnSpecError> {
    validate_channel(channel)?;
    let (msb_cc, lsb_cc) = match kind {
        ParameterKind::Nrpn => (CC_NRPN_MSB, CC_NRPN_LSB),
        ParameterKind::Rpn => (CC_RPN_MSB, CC_RPN_LSB),
    };
    let step_cc = if increment {
        CC_DATA_INCREMENT
    } else {
        CC_DATA_DECREMENT
    };
    let mut out = Vec::with_capacity(count.saturating_add(if append_rpn_null { 4 } else { 2 }));
    let mut t = base_tick;
    out.push(NrpnCcInput {
        channel,
        cc: msb_cc,
        value: address.msb,
        tick: t,
    });
    t = t.saturating_add(tick_step);
    out.push(NrpnCcInput {
        channel,
        cc: lsb_cc,
        value: address.lsb,
        tick: t,
    });
    for _ in 0..count {
        t = t.saturating_add(tick_step);
        out.push(NrpnCcInput {
            channel,
            cc: step_cc,
            value: 0,
            tick: t,
        });
    }
    if append_rpn_null {
        t = t.saturating_add(tick_step);
        let pair = encode_rpn_null_reset(channel, t, tick_step)?;
        out.push(pair[0]);
        out.push(pair[1]);
    }
    Ok(out)
}

pub fn is_rpn_null_pair(first: NrpnCcInput, second: NrpnCcInput) -> bool {
    first.channel == second.channel
        && first.value == NULL_PARAM_BYTE
        && second.value == NULL_PARAM_BYTE
        && ((first.cc == CC_RPN_MSB && second.cc == CC_RPN_LSB)
            || (first.cc == CC_RPN_LSB && second.cc == CC_RPN_MSB))
}

pub fn is_nrpn_cc(cc: u8) -> bool {
    cc == CC_NRPN_MSB || cc == CC_NRPN_LSB
}

pub fn is_rpn_cc(cc: u8) -> bool {
    cc == CC_RPN_MSB || cc == CC_RPN_LSB
}

pub fn is_data_cc(cc: u8) -> bool {
    cc == CC_DATA_ENTRY_MSB
        || cc == CC_DATA_ENTRY_LSB
        || cc == CC_DATA_INCREMENT
        || cc == CC_DATA_DECREMENT
}

#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub struct NrpnStreamAudit {
    pub total_inputs: usize,
    pub committed_count: usize,
    pub null_reset_count: usize,
    pub stray_data_count: usize,
    pub ignored_non_param_count: usize,
    pub pending_incomplete_channels: BTreeSet<u8>,
    pub final_values: BTreeMap<(u8, ParameterKind, ParamAddress), Data14Bit>,
}

pub fn audit_cc_stream(
    config: NrpnSpecConfig,
    inputs: &[NrpnCcInput],
) -> Result<NrpnStreamAudit, NrpnSpecError> {
    if inputs.is_empty() {
        return Err(NrpnSpecError::EmptyStream);
    }
    let mut decoder = NrpnDecoder::new(config)?;
    let events = decoder.process_batch(inputs)?;
    let mut audit = NrpnStreamAudit {
        total_inputs: inputs.len(),
        committed_count: 0,
        null_reset_count: 0,
        stray_data_count: 0,
        ignored_non_param_count: 0,
        pending_incomplete_channels: BTreeSet::new(),
        final_values: BTreeMap::new(),
    };

    for event in events {
        match event {
            NrpnSpecEvent::Committed {
                channel,
                kind,
                address,
                value,
                ..
            } => {
                audit.committed_count = audit.committed_count.saturating_add(1);
                audit.final_values.insert((channel, kind, address), value);
            }
            NrpnSpecEvent::ResetToNull { .. } => {
                audit.null_reset_count = audit.null_reset_count.saturating_add(1);
            }
            NrpnSpecEvent::StrayDataIgnored { .. } => {
                audit.stray_data_count = audit.stray_data_count.saturating_add(1);
            }
            NrpnSpecEvent::IgnoredNonParamCc { .. } => {
                audit.ignored_non_param_count = audit.ignored_non_param_count.saturating_add(1);
            }
            NrpnSpecEvent::AddressSelecting { .. }
            | NrpnSpecEvent::AddressSelected { .. }
            | NrpnSpecEvent::DataStaged { .. } => {}
        }
    }

    for ch in decoder.tracked_channels() {
        if let Some(st) = decoder.channel_state(ch)?
            && st.has_incomplete_staging()
        {
            audit.pending_incomplete_channels.insert(ch);
        }
    }

    Ok(audit)
}

#[cfg(test)]
mod tests;
