use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_DATA_INCREMENT: u8 = 96;
const CC_DATA_DECREMENT: u8 = 97;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_DATA: u8 = 127;
const MAX_14BIT_VALUE: u16 = 16383;
const NULL_PARAM_BYTE: u8 = 127;
const SEVEN_BIT_SHIFT: u16 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ParamKind {
    Rpn,
    Nrpn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DataResolution {
    SevenBit,
    FourteenBit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecError {
    InvalidChannel {
        channel: u8,
    },
    InvalidController {
        controller: u8,
    },
    InvalidDataByte {
        value: u8,
    },
    InvalidParamNumber {
        param: u16,
    },
    InvalidValue14 {
        value: u16,
    },
    NoActiveParameter {
        channel: u8,
    },
    NullParameterSelected {
        channel: u8,
    },
    ValueOutOfRange {
        value: u16,
        min: u16,
        max: u16,
    },
    InvalidDescriptorRange {
        min: u16,
        max: u16,
        default_value: u16,
    },
    DuplicateParameterRegistration {
        kind: ParamKind,
        param: u16,
    },
    InvalidNormalizedValue,
    InvalidStep {
        step: u8,
    },
    ChannelMismatch {
        expected: u8,
        actual: u8,
    },
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道超出范围（需 0..=15）：{channel}")
            }
            Self::InvalidController { controller } => {
                write!(f, "MIDI 控制器编号超出范围（需 0..=127）：{controller}")
            }
            Self::InvalidDataByte { value } => {
                write!(f, "MIDI 数据字节超出 7 位范围（需 0..=127）：{value}")
            }
            Self::InvalidParamNumber { param } => {
                write!(f, "参数编号超出 14 位范围（需 0..=16383）：{param}")
            }
            Self::InvalidValue14 { value } => {
                write!(f, "参数值超出 14 位范围（需 0..=16383）：{value}")
            }
            Self::NoActiveParameter { channel } => {
                write!(f, "通道 {channel} 当前未选中任何 RPN 或 NRPN 参数")
            }
            Self::NullParameterSelected { channel } => {
                write!(f, "通道 {channel} 当前处于空参数（Null）状态，拒绝写入数据")
            }
            Self::ValueOutOfRange { value, min, max } => {
                write!(f, "参数值 {value} 超出注册范围 {min}..={max}")
            }
            Self::InvalidDescriptorRange {
                min,
                max,
                default_value,
            } => {
                write!(
                    f,
                    "参数描述范围非法：最小值 {min}、最大值 {max}、默认值 {default_value}"
                )
            }
            Self::DuplicateParameterRegistration { kind, param } => {
                let label = match kind {
                    ParamKind::Rpn => "RPN",
                    ParamKind::Nrpn => "NRPN",
                };
                write!(f, "{label} 参数编号 {param} 已存在重复注册")
            }
            Self::InvalidNormalizedValue => {
                write!(f, "归一化参数值必须为有限浮点数")
            }
            Self::InvalidStep { step } => {
                write!(f, "增减步长超出范围（需 1..=127）：{step}")
            }
            Self::ChannelMismatch { expected, actual } => {
                write!(f, "消息通道不匹配：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl std::error::Error for CodecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiCcMessage {
    channel: u8,
    controller: u8,
    value: u8,
}

impl MidiCcMessage {
    pub fn new(channel: u8, controller: u8, value: u8) -> Result<Self, CodecError> {
        validate_channel(channel)?;
        if controller > MAX_MIDI_DATA {
            return Err(CodecError::InvalidController { controller });
        }
        validate_data_byte(value)?;
        Ok(Self {
            channel,
            controller,
            value,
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

    pub fn to_status_bytes(&self) -> [u8; 3] {
        [0xB0 | self.channel, self.controller, self.value]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParamAddress {
    kind: ParamKind,
    msb: u8,
    lsb: u8,
}

impl ParamAddress {
    pub fn new(kind: ParamKind, msb: u8, lsb: u8) -> Result<Self, CodecError> {
        validate_data_byte(msb)?;
        validate_data_byte(lsb)?;
        Ok(Self { kind, msb, lsb })
    }

    pub fn from_u14(kind: ParamKind, param: u16) -> Result<Self, CodecError> {
        let (msb, lsb) = split_u14(param)?;
        Ok(Self { kind, msb, lsb })
    }

    pub fn null_rpn() -> Self {
        Self {
            kind: ParamKind::Rpn,
            msb: NULL_PARAM_BYTE,
            lsb: NULL_PARAM_BYTE,
        }
    }

    pub fn null_nrpn() -> Self {
        Self {
            kind: ParamKind::Nrpn,
            msb: NULL_PARAM_BYTE,
            lsb: NULL_PARAM_BYTE,
        }
    }

    pub fn kind(&self) -> ParamKind {
        self.kind
    }

    pub fn msb(&self) -> u8 {
        self.msb
    }

    pub fn lsb(&self) -> u8 {
        self.lsb
    }

    pub fn to_u14(&self) -> u16 {
        ((u16::from(self.msb)) << SEVEN_BIT_SHIFT) | u16::from(self.lsb)
    }

    pub fn is_null(&self) -> bool {
        self.msb == NULL_PARAM_BYTE && self.lsb == NULL_PARAM_BYTE
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RpnStandardId {
    PitchBendSensitivity,
    ChannelFineTuning,
    ChannelCoarseTuning,
    TuningProgramChange,
    TuningBankSelect,
    ModulationDepthRange,
    MpeConfiguration,
    Null,
}

impl RpnStandardId {
    pub fn to_address(&self) -> ParamAddress {
        let (msb, lsb) = match self {
            Self::PitchBendSensitivity => (0, 0),
            Self::ChannelFineTuning => (0, 1),
            Self::ChannelCoarseTuning => (0, 2),
            Self::TuningProgramChange => (0, 3),
            Self::TuningBankSelect => (0, 4),
            Self::ModulationDepthRange => (0, 5),
            Self::MpeConfiguration => (0, 6),
            Self::Null => (NULL_PARAM_BYTE, NULL_PARAM_BYTE),
        };
        ParamAddress {
            kind: ParamKind::Rpn,
            msb,
            lsb,
        }
    }

    pub fn from_address(address: ParamAddress) -> Option<Self> {
        if address.kind != ParamKind::Rpn {
            return None;
        }
        match (address.msb, address.lsb) {
            (0, 0) => Some(Self::PitchBendSensitivity),
            (0, 1) => Some(Self::ChannelFineTuning),
            (0, 2) => Some(Self::ChannelCoarseTuning),
            (0, 3) => Some(Self::TuningProgramChange),
            (0, 4) => Some(Self::TuningBankSelect),
            (0, 5) => Some(Self::ModulationDepthRange),
            (0, 6) => Some(Self::MpeConfiguration),
            (NULL_PARAM_BYTE, NULL_PARAM_BYTE) => Some(Self::Null),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodedParamEvent {
    ValueSet {
        channel: u8,
        address: ParamAddress,
        value: u16,
        resolution: DataResolution,
    },
    Increment {
        channel: u8,
        address: ParamAddress,
        step: u8,
    },
    Decrement {
        channel: u8,
        address: ParamAddress,
        step: u8,
    },
    NullSelected {
        channel: u8,
        kind: ParamKind,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamDescriptor {
    pub kind: ParamKind,
    pub param: u16,
    pub name: String,
    pub min_value: u16,
    pub max_value: u16,
    pub default_value: u16,
    pub resolution: DataResolution,
}

impl ParamDescriptor {
    pub fn new(
        kind: ParamKind,
        param: u16,
        name: &str,
        min_value: u16,
        max_value: u16,
        default_value: u16,
        resolution: DataResolution,
    ) -> Result<Self, CodecError> {
        if param > MAX_14BIT_VALUE {
            return Err(CodecError::InvalidParamNumber { param });
        }
        let max_allowed = match resolution {
            DataResolution::SevenBit => u16::from(MAX_MIDI_DATA),
            DataResolution::FourteenBit => MAX_14BIT_VALUE,
        };
        if min_value > max_value
            || max_value > max_allowed
            || default_value < min_value
            || default_value > max_value
        {
            return Err(CodecError::InvalidDescriptorRange {
                min: min_value,
                max: max_value,
                default_value,
            });
        }
        Ok(Self {
            kind,
            param,
            name: name.to_string(),
            min_value,
            max_value,
            default_value,
            resolution,
        })
    }

    pub fn validate_value(&self, value: u16) -> Result<(), CodecError> {
        if value < self.min_value || value > self.max_value {
            return Err(CodecError::ValueOutOfRange {
                value,
                min: self.min_value,
                max: self.max_value,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncodeOptions {
    pub resolution: DataResolution,
    pub include_null_reset: bool,
    pub reuse_active_parameter: bool,
    pub omit_unchanged_lsb: bool,
}

impl Default for EncodeOptions {
    fn default() -> Self {
        Self {
            resolution: DataResolution::FourteenBit,
            include_null_reset: false,
            reuse_active_parameter: false,
            omit_unchanged_lsb: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodecSpec {
    pub emit_on_msb_only: bool,
    pub allow_running_parameter: bool,
    pub enforce_registry_range: bool,
    pub ignore_null_data_entry: bool,
}

impl Default for CodecSpec {
    fn default() -> Self {
        Self {
            emit_on_msb_only: false,
            allow_running_parameter: true,
            enforce_registry_range: true,
            ignore_null_data_entry: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CodecStats {
    pub encoded_messages: u64,
    pub decoded_events: u64,
    pub ignored_cc_messages: u64,
    pub null_resets: u64,
    pub inc_dec_events: u64,
    pub running_parameter_hits: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ChannelParamState {
    kind: Option<ParamKind>,
    param_msb: Option<u8>,
    param_lsb: Option<u8>,
    data_msb: Option<u8>,
    data_lsb: Option<u8>,
    last_encoded_address: Option<ParamAddress>,
    last_encoded_lsb: Option<u8>,
}

impl ChannelParamState {
    fn active_address(&self) -> Option<ParamAddress> {
        let kind = self.kind?;
        let msb = self.param_msb?;
        let lsb = self.param_lsb?;
        Some(ParamAddress { kind, msb, lsb })
    }

    fn clear_data(&mut self) {
        self.data_msb = None;
        self.data_lsb = None;
    }

    fn select_null(&mut self, kind: ParamKind) {
        self.kind = Some(kind);
        self.param_msb = Some(NULL_PARAM_BYTE);
        self.param_lsb = Some(NULL_PARAM_BYTE);
        self.clear_data();
        self.last_encoded_address = None;
        self.last_encoded_lsb = None;
    }
}

#[derive(Debug, Clone)]
pub struct NrpnRpnCodec {
    spec: CodecSpec,
    channels: BTreeMap<u8, ChannelParamState>,
    registry: BTreeMap<(ParamKind, u16), ParamDescriptor>,
    stats: CodecStats,
}

impl Default for NrpnRpnCodec {
    fn default() -> Self {
        Self::new(CodecSpec::default())
    }
}

impl NrpnRpnCodec {
    pub fn new(spec: CodecSpec) -> Self {
        Self {
            spec,
            channels: BTreeMap::new(),
            registry: BTreeMap::new(),
            stats: CodecStats::default(),
        }
    }

    pub fn spec(&self) -> CodecSpec {
        self.spec
    }

    pub fn stats(&self) -> &CodecStats {
        &self.stats
    }

    pub fn registered_params(&self) -> &BTreeMap<(ParamKind, u16), ParamDescriptor> {
        &self.registry
    }

    pub fn active_channels(&self) -> BTreeSet<u8> {
        let mut result = BTreeSet::new();
        for (&channel, state) in &self.channels {
            if let Some(addr) = state.active_address()
                && !addr.is_null()
            {
                result.insert(channel);
            }
        }
        result
    }

    pub fn register_param(&mut self, descriptor: ParamDescriptor) -> Result<(), CodecError> {
        let key = (descriptor.kind, descriptor.param);
        if self.registry.contains_key(&key) {
            return Err(CodecError::DuplicateParameterRegistration {
                kind: descriptor.kind,
                param: descriptor.param,
            });
        }
        self.registry.insert(key, descriptor);
        Ok(())
    }

    pub fn register_standard_rpns(&mut self) -> Result<(), CodecError> {
        let standards = [
            ParamDescriptor::new(
                ParamKind::Rpn,
                RpnStandardId::PitchBendSensitivity.to_address().to_u14(),
                "弯音灵敏度",
                0,
                MAX_14BIT_VALUE,
                2 << SEVEN_BIT_SHIFT,
                DataResolution::FourteenBit,
            )?,
            ParamDescriptor::new(
                ParamKind::Rpn,
                RpnStandardId::ChannelFineTuning.to_address().to_u14(),
                "通道微调音准",
                0,
                MAX_14BIT_VALUE,
                8192,
                DataResolution::FourteenBit,
            )?,
            ParamDescriptor::new(
                ParamKind::Rpn,
                RpnStandardId::ChannelCoarseTuning.to_address().to_u14(),
                "通道粗调音准",
                0,
                u16::from(MAX_MIDI_DATA),
                64,
                DataResolution::SevenBit,
            )?,
            ParamDescriptor::new(
                ParamKind::Rpn,
                RpnStandardId::ModulationDepthRange.to_address().to_u14(),
                "调制深度范围",
                0,
                MAX_14BIT_VALUE,
                0,
                DataResolution::FourteenBit,
            )?,
            ParamDescriptor::new(
                ParamKind::Rpn,
                RpnStandardId::MpeConfiguration.to_address().to_u14(),
                "MPE 配置消息",
                0,
                u16::from(MAX_MIDI_DATA),
                0,
                DataResolution::SevenBit,
            )?,
        ];
        for desc in standards {
            self.register_param(desc)?;
        }
        Ok(())
    }

    pub fn reset_channel(&mut self, channel: u8) -> Result<(), CodecError> {
        validate_channel(channel)?;
        self.channels.remove(&channel);
        Ok(())
    }

    pub fn reset_all(&mut self) {
        self.channels.clear();
    }

    pub fn active_address(&self, channel: u8) -> Result<Option<ParamAddress>, CodecError> {
        validate_channel(channel)?;
        Ok(self
            .channels
            .get(&channel)
            .and_then(ChannelParamState::active_address))
    }

    pub fn encode_value(
        &mut self,
        channel: u8,
        address: ParamAddress,
        value: u16,
        options: EncodeOptions,
    ) -> Result<Vec<MidiCcMessage>, CodecError> {
        validate_channel(channel)?;
        if address.is_null() {
            return Err(CodecError::NullParameterSelected { channel });
        }

        if let Some(desc) = self.registry.get(&(address.kind, address.to_u14()))
            && self.spec.enforce_registry_range
        {
            desc.validate_value(value)?;
        }

        let (msb_value, lsb_value) = match options.resolution {
            DataResolution::SevenBit => {
                if value > u16::from(MAX_MIDI_DATA) {
                    return Err(CodecError::InvalidDataByte {
                        value: (value.min(u16::from(u8::MAX))) as u8,
                    });
                }
                (value as u8, 0)
            }
            DataResolution::FourteenBit => split_u14(value)?,
        };

        let mut messages = Vec::new();
        let reuse = {
            let state = self.channels.entry(channel).or_default();
            options.reuse_active_parameter && state.last_encoded_address == Some(address)
        };

        if !reuse {
            let (cc_msb, cc_lsb) = param_select_ccs(address.kind);
            messages.push(MidiCcMessage::new(channel, cc_msb, address.msb)?);
            messages.push(MidiCcMessage::new(channel, cc_lsb, address.lsb)?);
        } else {
            self.stats.running_parameter_hits += 1;
        }

        messages.push(MidiCcMessage::new(channel, CC_DATA_ENTRY_MSB, msb_value)?);

        if options.resolution == DataResolution::FourteenBit {
            let should_skip_lsb = {
                let state = self.channels.entry(channel).or_default();
                options.omit_unchanged_lsb && reuse && state.last_encoded_lsb == Some(lsb_value)
            };
            if !should_skip_lsb {
                messages.push(MidiCcMessage::new(channel, CC_DATA_ENTRY_LSB, lsb_value)?);
            }
        }

        {
            let state = self.channels.entry(channel).or_default();
            state.kind = Some(address.kind);
            state.param_msb = Some(address.msb);
            state.param_lsb = Some(address.lsb);
            state.data_msb = Some(msb_value);
            state.data_lsb = match options.resolution {
                DataResolution::SevenBit => None,
                DataResolution::FourteenBit => Some(lsb_value),
            };
            state.last_encoded_address = Some(address);
            state.last_encoded_lsb = match options.resolution {
                DataResolution::SevenBit => None,
                DataResolution::FourteenBit => Some(lsb_value),
            };
        }

        if options.include_null_reset {
            messages.extend(self.encode_null_reset(channel, address.kind)?);
        }

        self.stats.encoded_messages += messages.len() as u64;
        Ok(messages)
    }

    pub fn encode_normalized(
        &mut self,
        channel: u8,
        address: ParamAddress,
        normalized: f64,
        options: EncodeOptions,
    ) -> Result<Vec<MidiCcMessage>, CodecError> {
        let value = normalized_to_value(normalized, options.resolution)?;
        self.encode_value(channel, address, value, options)
    }

    pub fn encode_increment(
        &mut self,
        channel: u8,
        address: ParamAddress,
        step: u8,
        include_null_reset: bool,
    ) -> Result<Vec<MidiCcMessage>, CodecError> {
        self.encode_inc_dec(channel, address, step, true, include_null_reset)
    }

    pub fn encode_decrement(
        &mut self,
        channel: u8,
        address: ParamAddress,
        step: u8,
        include_null_reset: bool,
    ) -> Result<Vec<MidiCcMessage>, CodecError> {
        self.encode_inc_dec(channel, address, step, false, include_null_reset)
    }

    fn encode_inc_dec(
        &mut self,
        channel: u8,
        address: ParamAddress,
        step: u8,
        is_increment: bool,
        include_null_reset: bool,
    ) -> Result<Vec<MidiCcMessage>, CodecError> {
        validate_channel(channel)?;
        if address.is_null() {
            return Err(CodecError::NullParameterSelected { channel });
        }
        if step == 0 || step > MAX_MIDI_DATA {
            return Err(CodecError::InvalidStep { step });
        }

        let (cc_msb, cc_lsb) = param_select_ccs(address.kind);
        let op_cc = if is_increment {
            CC_DATA_INCREMENT
        } else {
            CC_DATA_DECREMENT
        };

        let mut messages = vec![
            MidiCcMessage::new(channel, cc_msb, address.msb)?,
            MidiCcMessage::new(channel, cc_lsb, address.lsb)?,
            MidiCcMessage::new(channel, op_cc, step)?,
        ];

        {
            let state = self.channels.entry(channel).or_default();
            state.kind = Some(address.kind);
            state.param_msb = Some(address.msb);
            state.param_lsb = Some(address.lsb);
            state.last_encoded_address = Some(address);
        }

        if include_null_reset {
            messages.extend(self.encode_null_reset(channel, address.kind)?);
        }

        self.stats.encoded_messages += messages.len() as u64;
        Ok(messages)
    }

    pub fn encode_null_reset(
        &mut self,
        channel: u8,
        kind: ParamKind,
    ) -> Result<Vec<MidiCcMessage>, CodecError> {
        validate_channel(channel)?;
        let (cc_msb, cc_lsb) = param_select_ccs(kind);
        let state = self.channels.entry(channel).or_default();
        state.select_null(kind);
        self.stats.null_resets += 1;
        Ok(vec![
            MidiCcMessage::new(channel, cc_msb, NULL_PARAM_BYTE)?,
            MidiCcMessage::new(channel, cc_lsb, NULL_PARAM_BYTE)?,
        ])
    }

    pub fn decode_cc(
        &mut self,
        msg: MidiCcMessage,
    ) -> Result<Option<DecodedParamEvent>, CodecError> {
        validate_channel(msg.channel)?;
        validate_data_byte(msg.value)?;

        match msg.controller {
            CC_RPN_MSB => self.handle_param_select(msg.channel, ParamKind::Rpn, true, msg.value),
            CC_RPN_LSB => self.handle_param_select(msg.channel, ParamKind::Rpn, false, msg.value),
            CC_NRPN_MSB => self.handle_param_select(msg.channel, ParamKind::Nrpn, true, msg.value),
            CC_NRPN_LSB => self.handle_param_select(msg.channel, ParamKind::Nrpn, false, msg.value),
            CC_DATA_ENTRY_MSB => self.handle_data_entry(msg.channel, true, msg.value),
            CC_DATA_ENTRY_LSB => self.handle_data_entry(msg.channel, false, msg.value),
            CC_DATA_INCREMENT => self.handle_inc_dec(msg.channel, true, msg.value),
            CC_DATA_DECREMENT => self.handle_inc_dec(msg.channel, false, msg.value),
            _ => {
                self.stats.ignored_cc_messages += 1;
                Ok(None)
            }
        }
    }

    pub fn decode_stream(
        &mut self,
        messages: &[MidiCcMessage],
    ) -> Result<Vec<DecodedParamEvent>, CodecError> {
        let mut events = Vec::new();
        for &msg in messages {
            if let Some(event) = self.decode_cc(msg)? {
                events.push(event);
            }
        }
        Ok(events)
    }

    pub fn decode_channel_stream(
        &mut self,
        expected_channel: u8,
        messages: &[MidiCcMessage],
    ) -> Result<Vec<DecodedParamEvent>, CodecError> {
        validate_channel(expected_channel)?;
        let mut events = Vec::new();
        for &msg in messages {
            if msg.channel != expected_channel {
                return Err(CodecError::ChannelMismatch {
                    expected: expected_channel,
                    actual: msg.channel,
                });
            }
            if let Some(event) = self.decode_cc(msg)? {
                events.push(event);
            }
        }
        Ok(events)
    }

    pub fn verify_roundtrip(
        &self,
        channel: u8,
        address: ParamAddress,
        value: u16,
        options: EncodeOptions,
    ) -> Result<bool, CodecError> {
        let mut encoder = Self::new(self.spec);
        let mut decoder = Self::new(self.spec);
        for desc in self.registry.values() {
            encoder.register_param(desc.clone())?;
            decoder.register_param(desc.clone())?;
        }

        let messages = encoder.encode_value(channel, address, value, options)?;
        let events = decoder.decode_stream(&messages)?;
        let matched = events.iter().any(|event| match event {
            DecodedParamEvent::ValueSet {
                channel: ev_ch,
                address: ev_addr,
                value: ev_val,
                resolution: ev_res,
            } => {
                *ev_ch == channel
                    && *ev_addr == address
                    && *ev_val == value
                    && *ev_res == options.resolution
            }
            _ => false,
        });
        Ok(matched)
    }

    fn handle_param_select(
        &mut self,
        channel: u8,
        kind: ParamKind,
        is_msb: bool,
        value: u8,
    ) -> Result<Option<DecodedParamEvent>, CodecError> {
        let state = self.channels.entry(channel).or_default();
        if state.kind != Some(kind) {
            state.kind = Some(kind);
            state.param_msb = None;
            state.param_lsb = None;
            state.clear_data();
        }

        if is_msb {
            state.param_msb = Some(value);
        } else {
            state.param_lsb = Some(value);
        }
        state.clear_data();

        if let Some(addr) = state.active_address()
            && addr.is_null()
        {
            self.stats.null_resets += 1;
            self.stats.decoded_events += 1;
            return Ok(Some(DecodedParamEvent::NullSelected { channel, kind }));
        }
        Ok(None)
    }

    fn handle_data_entry(
        &mut self,
        channel: u8,
        is_msb: bool,
        value: u8,
    ) -> Result<Option<DecodedParamEvent>, CodecError> {
        let (address, data_msb, data_lsb) = {
            let state = self.channels.entry(channel).or_default();
            let address = match state.active_address() {
                Some(addr) => addr,
                None => return Err(CodecError::NoActiveParameter { channel }),
            };
            if address.is_null() {
                if self.spec.ignore_null_data_entry {
                    self.stats.ignored_cc_messages += 1;
                    return Ok(None);
                }
                return Err(CodecError::NullParameterSelected { channel });
            }
            if is_msb {
                state.data_msb = Some(value);
            } else {
                state.data_lsb = Some(value);
            }
            (address, state.data_msb, state.data_lsb)
        };

        let descriptor = self.registry.get(&(address.kind, address.to_u14()));
        let expected_res = descriptor.map(|d| d.resolution);

        let emit = if is_msb {
            if expected_res == Some(DataResolution::SevenBit) {
                Some((u16::from(value), DataResolution::SevenBit))
            } else if self.spec.emit_on_msb_only {
                let lsb = data_lsb.unwrap_or(0);
                Some((combine_u14(value, lsb)?, DataResolution::FourteenBit))
            } else {
                None
            }
        } else {
            match data_msb {
                Some(msb) => Some((combine_u14(msb, value)?, DataResolution::FourteenBit)),
                None => None,
            }
        };

        let Some((decoded_val, resolution)) = emit else {
            return Ok(None);
        };

        if let Some(desc) = descriptor
            && self.spec.enforce_registry_range
        {
            desc.validate_value(decoded_val)?;
        }

        if !self.spec.allow_running_parameter {
            let state = self.channels.entry(channel).or_default();
            state.kind = None;
            state.param_msb = None;
            state.param_lsb = None;
            state.clear_data();
        }

        self.stats.decoded_events += 1;
        Ok(Some(DecodedParamEvent::ValueSet {
            channel,
            address,
            value: decoded_val,
            resolution,
        }))
    }

    fn handle_inc_dec(
        &mut self,
        channel: u8,
        is_increment: bool,
        step: u8,
    ) -> Result<Option<DecodedParamEvent>, CodecError> {
        let state = self.channels.entry(channel).or_default();
        let address = match state.active_address() {
            Some(addr) => addr,
            None => return Err(CodecError::NoActiveParameter { channel }),
        };
        if address.is_null() {
            if self.spec.ignore_null_data_entry {
                self.stats.ignored_cc_messages += 1;
                return Ok(None);
            }
            return Err(CodecError::NullParameterSelected { channel });
        }

        self.stats.inc_dec_events += 1;
        self.stats.decoded_events += 1;
        let event = if is_increment {
            DecodedParamEvent::Increment {
                channel,
                address,
                step,
            }
        } else {
            DecodedParamEvent::Decrement {
                channel,
                address,
                step,
            }
        };
        Ok(Some(event))
    }
}

pub fn split_u14(value: u16) -> Result<(u8, u8), CodecError> {
    if value > MAX_14BIT_VALUE {
        return Err(CodecError::InvalidValue14 { value });
    }
    let msb = ((value >> SEVEN_BIT_SHIFT) & u16::from(MAX_MIDI_DATA)) as u8;
    let lsb = (value & u16::from(MAX_MIDI_DATA)) as u8;
    Ok((msb, lsb))
}

pub fn combine_u14(msb: u8, lsb: u8) -> Result<u16, CodecError> {
    validate_data_byte(msb)?;
    validate_data_byte(lsb)?;
    Ok((u16::from(msb) << SEVEN_BIT_SHIFT) | u16::from(lsb))
}

pub fn value_to_normalized(value: u16, resolution: DataResolution) -> Result<f64, CodecError> {
    match resolution {
        DataResolution::SevenBit => {
            if value > u16::from(MAX_MIDI_DATA) {
                return Err(CodecError::InvalidDataByte {
                    value: value.min(u16::from(u8::MAX)) as u8,
                });
            }
            Ok(f64::from(value) / f64::from(MAX_MIDI_DATA))
        }
        DataResolution::FourteenBit => {
            if value > MAX_14BIT_VALUE {
                return Err(CodecError::InvalidValue14 { value });
            }
            Ok(f64::from(value) / f64::from(MAX_14BIT_VALUE))
        }
    }
}

pub fn normalized_to_value(normalized: f64, resolution: DataResolution) -> Result<u16, CodecError> {
    if !normalized.is_finite() {
        return Err(CodecError::InvalidNormalizedValue);
    }
    let clamped = normalized.clamp(0.0, 1.0);
    let max_val = match resolution {
        DataResolution::SevenBit => f64::from(MAX_MIDI_DATA),
        DataResolution::FourteenBit => f64::from(MAX_14BIT_VALUE),
    };
    Ok((clamped * max_val).round() as u16)
}

fn validate_channel(channel: u8) -> Result<(), CodecError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(CodecError::InvalidChannel { channel });
    }
    Ok(())
}

fn validate_data_byte(value: u8) -> Result<(), CodecError> {
    if value > MAX_MIDI_DATA {
        return Err(CodecError::InvalidDataByte { value });
    }
    Ok(())
}

fn param_select_ccs(kind: ParamKind) -> (u8, u8) {
    match kind {
        ParamKind::Rpn => (CC_RPN_MSB, CC_RPN_LSB),
        ParamKind::Nrpn => (CC_NRPN_MSB, CC_NRPN_LSB),
    }
}

#[cfg(test)]
mod tests;
