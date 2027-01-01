use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_DATA_BYTE: u8 = 127;
const MAX_MIDI_14BIT_VALUE: u16 = 16383;
const MAX_CC14_MSB: u8 = 31;
const CC14_LSB_OFFSET: u8 = 32;
const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const MAX_HYSTERESIS_DEADZONE: f64 = 0.25;

#[derive(Debug, Clone, PartialEq)]
pub enum MidiLearnSpecError {
    InvalidChannel(u8),
    InvalidController(u8),
    InvalidDataByte(u8),
    InvalidCc14Pair { msb: u8, lsb: u8 },
    InvalidNrpnParameter(u16),
    EmptyParameterId,
    DuplicateMappingId(u64),
    InvalidParameterRange { min_value: f64, max_value: f64 },
    InvalidSteppedCount(u16),
    InvalidHysteresisDeadzone(f64),
    InvalidNormalizedValue(f64),
    InvalidCoverageThreshold(f64),
    LearnSessionNotArmed,
    MappingNotFound(u64),
}

impl fmt::Display for MidiLearnSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "无效的 MIDI 通道号 {}，合法范围为 0..=15", ch)
            }
            Self::InvalidController(cc) => {
                write!(f, "无效的 MIDI 控制器编号 {}，合法范围为 0..=127", cc)
            }
            Self::InvalidDataByte(val) => {
                write!(f, "无效的 MIDI 数据字节 {}，合法范围为 0..=127", val)
            }
            Self::InvalidCc14Pair { msb, lsb } => {
                write!(
                    f,
                    "无效的 14-bit CC 控制器对 (MSB={}, LSB={})，MSB 须为 0..=31 且 LSB 须等于 MSB+32",
                    msb, lsb
                )
            }
            Self::InvalidNrpnParameter(param) => {
                write!(f, "无效的 NRPN 参数编号 {}，合法范围为 0..=16383", param)
            }
            Self::EmptyParameterId => {
                write!(f, "目标参数标识符不能为空")
            }
            Self::DuplicateMappingId(id) => {
                write!(f, "映射编号 {} 已存在，不允许重复注册", id)
            }
            Self::InvalidParameterRange {
                min_value,
                max_value,
            } => {
                write!(
                    f,
                    "无效的参数范围 [{}, {}]，端点必须为有限数值且最小值小于最大值",
                    min_value, max_value
                )
            }
            Self::InvalidSteppedCount(steps) => {
                write!(f, "步进响应曲线的步数 {} 无效，必须大于等于 2", steps)
            }
            Self::InvalidHysteresisDeadzone(dz) => {
                write!(
                    f,
                    "无效的滞回死区 {}，必须为有限数值且位于 0.0..=0.25 之间",
                    dz
                )
            }
            Self::InvalidNormalizedValue(val) => {
                write!(
                    f,
                    "无效的归一化数值 {}，必须为有限数值且位于 0.0..=1.0 之间",
                    val
                )
            }
            Self::InvalidCoverageThreshold(th) => {
                write!(
                    f,
                    "无效的覆盖率审计阈值 {}，必须为有限数值且位于 0.0..=1.0 之间",
                    th
                )
            }
            Self::LearnSessionNotArmed => {
                write!(f, "MIDI Learn 会话尚未进入武装监听状态，无法捕获映射")
            }
            Self::MappingNotFound(id) => {
                write!(f, "未找到编号为 {} 的 MIDI 映射条目", id)
            }
        }
    }
}

impl std::error::Error for MidiLearnSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControlResolution {
    Bit7,
    Bit14,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiControlKind {
    Cc7Bit { controller: u8 },
    Cc14Bit { msb_cc: u8, lsb_cc: u8 },
    Nrpn { parameter: u16 },
}

impl MidiControlKind {
    pub fn resolution(self) -> ControlResolution {
        match self {
            Self::Cc7Bit { .. } => ControlResolution::Bit7,
            Self::Cc14Bit { .. } | Self::Nrpn { .. } => ControlResolution::Bit14,
        }
    }

    pub fn max_raw_value(self) -> u16 {
        match self.resolution() {
            ControlResolution::Bit7 => u16::from(MAX_MIDI_DATA_BYTE),
            ControlResolution::Bit14 => MAX_MIDI_14BIT_VALUE,
        }
    }

    pub fn validate(self) -> Result<(), MidiLearnSpecError> {
        match self {
            Self::Cc7Bit { controller } => {
                if controller > MAX_MIDI_DATA_BYTE {
                    return Err(MidiLearnSpecError::InvalidController(controller));
                }
                Ok(())
            }
            Self::Cc14Bit { msb_cc, lsb_cc } => {
                if msb_cc > MAX_CC14_MSB || lsb_cc != msb_cc + CC14_LSB_OFFSET {
                    return Err(MidiLearnSpecError::InvalidCc14Pair {
                        msb: msb_cc,
                        lsb: lsb_cc,
                    });
                }
                Ok(())
            }
            Self::Nrpn { parameter } => {
                if parameter > MAX_MIDI_14BIT_VALUE {
                    return Err(MidiLearnSpecError::InvalidNrpnParameter(parameter));
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiControlAddress {
    pub channel: u8,
    pub kind: MidiControlKind,
}

impl MidiControlAddress {
    pub fn validate(self) -> Result<(), MidiLearnSpecError> {
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(MidiLearnSpecError::InvalidChannel(self.channel));
        }
        self.kind.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiCcMessage {
    pub channel: u8,
    pub controller: u8,
    pub value: u8,
    pub timestamp_ms: u64,
}

impl MidiCcMessage {
    pub fn validate(self) -> Result<(), MidiLearnSpecError> {
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(MidiLearnSpecError::InvalidChannel(self.channel));
        }
        if self.controller > MAX_MIDI_DATA_BYTE {
            return Err(MidiLearnSpecError::InvalidController(self.controller));
        }
        if self.value > MAX_MIDI_DATA_BYTE {
            return Err(MidiLearnSpecError::InvalidDataByte(self.value));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NrpnParserConfig {
    pub cc14_msb_set: BTreeSet<u8>,
    pub partial_timeout_ms: u64,
    pub emit_on_msb_only: bool,
    pub require_rpn_null_reset: bool,
}

impl Default for NrpnParserConfig {
    fn default() -> Self {
        Self {
            cc14_msb_set: BTreeSet::new(),
            partial_timeout_ms: 500,
            emit_on_msb_only: false,
            require_rpn_null_reset: true,
        }
    }
}

impl NrpnParserConfig {
    pub fn validate(&self) -> Result<(), MidiLearnSpecError> {
        for &msb in &self.cc14_msb_set {
            if msb > MAX_CC14_MSB {
                return Err(MidiLearnSpecError::InvalidCc14Pair {
                    msb,
                    lsb: msb.saturating_add(CC14_LSB_OFFSET),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParsedMidiControlEvent {
    pub address: MidiControlAddress,
    pub raw_value: u16,
    pub max_raw: u16,
    pub normalized: f64,
    pub resolution: ControlResolution,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MidiParseOutcome {
    Emitted(ParsedMidiControlEvent),
    Pending,
    RpnNullReset {
        channel: u8,
        timestamp_ms: u64,
    },
    IgnoredStrayDataEntry {
        channel: u8,
        controller: u8,
        value: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RpnNullAuditState {
    pub channel: u8,
    pub has_open_nrpn: bool,
    pub last_rpn_null_ms: Option<u64>,
    pub rpn_null_reset_count: u32,
    pub stray_data_entry_count: u32,
}

#[derive(Debug, Clone, Default)]
struct ChannelParserState {
    cc14_msb_latches: BTreeMap<u8, (u8, u64)>,
    nrpn_param_msb: Option<(u8, u64)>,
    nrpn_param_lsb: Option<(u8, u64)>,
    active_nrpn_param: Option<(u16, u64)>,
    nrpn_data_msb: Option<(u8, u64)>,
    rpn_param_msb: Option<(u8, u64)>,
    rpn_param_lsb: Option<(u8, u64)>,
    last_rpn_null_ms: Option<u64>,
    rpn_null_reset_count: u32,
    stray_data_entry_count: u32,
}

#[derive(Debug, Clone)]
pub struct MidiControlParser {
    config: NrpnParserConfig,
    channels: BTreeMap<u8, ChannelParserState>,
}

impl MidiControlParser {
    pub fn new(config: NrpnParserConfig) -> Result<Self, MidiLearnSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            channels: BTreeMap::new(),
        })
    }

    pub fn feed(&mut self, msg: MidiCcMessage) -> Result<MidiParseOutcome, MidiLearnSpecError> {
        msg.validate()?;
        let timeout = self.config.partial_timeout_ms;
        let emit_msb_only = self.config.emit_on_msb_only;
        let is_cc14_msb =
            msg.controller <= MAX_CC14_MSB && self.config.cc14_msb_set.contains(&msg.controller);
        let is_cc14_lsb = msg.controller >= CC14_LSB_OFFSET
            && msg.controller <= MAX_CC14_MSB + CC14_LSB_OFFSET
            && self
                .config
                .cc14_msb_set
                .contains(&(msg.controller - CC14_LSB_OFFSET));

        let state = self.channels.entry(msg.channel).or_default();

        match msg.controller {
            CC_NRPN_MSB => {
                if msg.value == MAX_MIDI_DATA_BYTE {
                    if let Some((lsb, ts)) = state.nrpn_param_lsb {
                        if lsb == MAX_MIDI_DATA_BYTE && !is_expired(ts, msg.timestamp_ms, timeout) {
                            return Ok(Self::apply_rpn_null_reset(
                                state,
                                msg.channel,
                                msg.timestamp_ms,
                            ));
                        }
                    }
                }
                state.nrpn_param_msb = Some((msg.value, msg.timestamp_ms));
                state.nrpn_data_msb = None;
                Self::try_latch_nrpn_parameter(state, msg.timestamp_ms, timeout);
                Ok(MidiParseOutcome::Pending)
            }
            CC_NRPN_LSB => {
                if msg.value == MAX_MIDI_DATA_BYTE {
                    if let Some((msb, ts)) = state.nrpn_param_msb {
                        if msb == MAX_MIDI_DATA_BYTE && !is_expired(ts, msg.timestamp_ms, timeout) {
                            return Ok(Self::apply_rpn_null_reset(
                                state,
                                msg.channel,
                                msg.timestamp_ms,
                            ));
                        }
                    }
                }
                state.nrpn_param_lsb = Some((msg.value, msg.timestamp_ms));
                state.nrpn_data_msb = None;
                Self::try_latch_nrpn_parameter(state, msg.timestamp_ms, timeout);
                Ok(MidiParseOutcome::Pending)
            }
            CC_RPN_MSB => {
                state.rpn_param_msb = Some((msg.value, msg.timestamp_ms));
                if msg.value == MAX_MIDI_DATA_BYTE {
                    if let Some((lsb, ts)) = state.rpn_param_lsb {
                        if lsb == MAX_MIDI_DATA_BYTE && !is_expired(ts, msg.timestamp_ms, timeout) {
                            return Ok(Self::apply_rpn_null_reset(
                                state,
                                msg.channel,
                                msg.timestamp_ms,
                            ));
                        }
                    }
                }
                Ok(MidiParseOutcome::Pending)
            }
            CC_RPN_LSB => {
                state.rpn_param_lsb = Some((msg.value, msg.timestamp_ms));
                if msg.value == MAX_MIDI_DATA_BYTE {
                    if let Some((msb, ts)) = state.rpn_param_msb {
                        if msb == MAX_MIDI_DATA_BYTE && !is_expired(ts, msg.timestamp_ms, timeout) {
                            return Ok(Self::apply_rpn_null_reset(
                                state,
                                msg.channel,
                                msg.timestamp_ms,
                            ));
                        }
                    }
                }
                Ok(MidiParseOutcome::Pending)
            }
            CC_DATA_ENTRY_MSB => {
                let Some((param, param_ts)) = state.active_nrpn_param else {
                    state.stray_data_entry_count = state.stray_data_entry_count.saturating_add(1);
                    return Ok(MidiParseOutcome::IgnoredStrayDataEntry {
                        channel: msg.channel,
                        controller: msg.controller,
                        value: msg.value,
                    });
                };
                if is_expired(param_ts, msg.timestamp_ms, timeout) {
                    state.active_nrpn_param = None;
                    state.nrpn_data_msb = None;
                    state.stray_data_entry_count = state.stray_data_entry_count.saturating_add(1);
                    return Ok(MidiParseOutcome::IgnoredStrayDataEntry {
                        channel: msg.channel,
                        controller: msg.controller,
                        value: msg.value,
                    });
                }
                state.active_nrpn_param = Some((param, msg.timestamp_ms));
                state.nrpn_data_msb = Some((msg.value, msg.timestamp_ms));
                if emit_msb_only {
                    let raw = combine_14bit(msg.value, 0);
                    return Ok(MidiParseOutcome::Emitted(build_14bit_event(
                        msg.channel,
                        MidiControlKind::Nrpn { parameter: param },
                        raw,
                        msg.timestamp_ms,
                    )));
                }
                Ok(MidiParseOutcome::Pending)
            }
            CC_DATA_ENTRY_LSB => {
                let Some((param, param_ts)) = state.active_nrpn_param else {
                    state.stray_data_entry_count = state.stray_data_entry_count.saturating_add(1);
                    return Ok(MidiParseOutcome::IgnoredStrayDataEntry {
                        channel: msg.channel,
                        controller: msg.controller,
                        value: msg.value,
                    });
                };
                if is_expired(param_ts, msg.timestamp_ms, timeout) {
                    state.active_nrpn_param = None;
                    state.nrpn_data_msb = None;
                    state.stray_data_entry_count = state.stray_data_entry_count.saturating_add(1);
                    return Ok(MidiParseOutcome::IgnoredStrayDataEntry {
                        channel: msg.channel,
                        controller: msg.controller,
                        value: msg.value,
                    });
                }
                let Some((msb, msb_ts)) = state.nrpn_data_msb else {
                    state.stray_data_entry_count = state.stray_data_entry_count.saturating_add(1);
                    return Ok(MidiParseOutcome::IgnoredStrayDataEntry {
                        channel: msg.channel,
                        controller: msg.controller,
                        value: msg.value,
                    });
                };
                if is_expired(msb_ts, msg.timestamp_ms, timeout) {
                    state.nrpn_data_msb = None;
                    state.stray_data_entry_count = state.stray_data_entry_count.saturating_add(1);
                    return Ok(MidiParseOutcome::IgnoredStrayDataEntry {
                        channel: msg.channel,
                        controller: msg.controller,
                        value: msg.value,
                    });
                }
                state.active_nrpn_param = Some((param, msg.timestamp_ms));
                let raw = combine_14bit(msb, msg.value);
                Ok(MidiParseOutcome::Emitted(build_14bit_event(
                    msg.channel,
                    MidiControlKind::Nrpn { parameter: param },
                    raw,
                    msg.timestamp_ms,
                )))
            }
            _ if is_cc14_msb => {
                state
                    .cc14_msb_latches
                    .insert(msg.controller, (msg.value, msg.timestamp_ms));
                if emit_msb_only {
                    let raw = combine_14bit(msg.value, 0);
                    return Ok(MidiParseOutcome::Emitted(build_14bit_event(
                        msg.channel,
                        MidiControlKind::Cc14Bit {
                            msb_cc: msg.controller,
                            lsb_cc: msg.controller + CC14_LSB_OFFSET,
                        },
                        raw,
                        msg.timestamp_ms,
                    )));
                }
                Ok(MidiParseOutcome::Pending)
            }
            _ if is_cc14_lsb => {
                let msb_cc = msg.controller - CC14_LSB_OFFSET;
                let Some(&(msb_val, msb_ts)) = state.cc14_msb_latches.get(&msb_cc) else {
                    return Ok(MidiParseOutcome::Pending);
                };
                if is_expired(msb_ts, msg.timestamp_ms, timeout) {
                    state.cc14_msb_latches.remove(&msb_cc);
                    return Ok(MidiParseOutcome::Pending);
                }
                let raw = combine_14bit(msb_val, msg.value);
                Ok(MidiParseOutcome::Emitted(build_14bit_event(
                    msg.channel,
                    MidiControlKind::Cc14Bit {
                        msb_cc,
                        lsb_cc: msg.controller,
                    },
                    raw,
                    msg.timestamp_ms,
                )))
            }
            _ => {
                let raw = u16::from(msg.value);
                let max_raw = u16::from(MAX_MIDI_DATA_BYTE);
                let normalized = f64::from(raw) / f64::from(max_raw);
                Ok(MidiParseOutcome::Emitted(ParsedMidiControlEvent {
                    address: MidiControlAddress {
                        channel: msg.channel,
                        kind: MidiControlKind::Cc7Bit {
                            controller: msg.controller,
                        },
                    },
                    raw_value: raw,
                    max_raw,
                    normalized,
                    resolution: ControlResolution::Bit7,
                    timestamp_ms: msg.timestamp_ms,
                }))
            }
        }
    }

    pub fn audit_rpn_null_state(
        &self,
        channel: u8,
    ) -> Result<RpnNullAuditState, MidiLearnSpecError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(MidiLearnSpecError::InvalidChannel(channel));
        }
        match self.channels.get(&channel) {
            Some(st) => Ok(RpnNullAuditState {
                channel,
                has_open_nrpn: st.active_nrpn_param.is_some(),
                last_rpn_null_ms: st.last_rpn_null_ms,
                rpn_null_reset_count: st.rpn_null_reset_count,
                stray_data_entry_count: st.stray_data_entry_count,
            }),
            None => Ok(RpnNullAuditState {
                channel,
                has_open_nrpn: false,
                last_rpn_null_ms: None,
                rpn_null_reset_count: 0,
                stray_data_entry_count: 0,
            }),
        }
    }

    pub fn is_rpn_null_compliant(&self, channel: u8) -> Result<bool, MidiLearnSpecError> {
        let st = self.audit_rpn_null_state(channel)?;
        if !self.config.require_rpn_null_reset {
            return Ok(true);
        }
        Ok(!st.has_open_nrpn)
    }

    fn try_latch_nrpn_parameter(state: &mut ChannelParserState, now_ms: u64, timeout: u64) {
        if let (Some((msb, msb_ts)), Some((lsb, lsb_ts))) =
            (state.nrpn_param_msb, state.nrpn_param_lsb)
        {
            if !is_expired(msb_ts, now_ms, timeout) && !is_expired(lsb_ts, now_ms, timeout) {
                let param = combine_14bit(msb, lsb);
                if param < MAX_MIDI_14BIT_VALUE {
                    state.active_nrpn_param = Some((param, now_ms));
                }
            }
        }
    }

    fn apply_rpn_null_reset(
        state: &mut ChannelParserState,
        channel: u8,
        timestamp_ms: u64,
    ) -> MidiParseOutcome {
        state.nrpn_param_msb = None;
        state.nrpn_param_lsb = None;
        state.active_nrpn_param = None;
        state.nrpn_data_msb = None;
        state.rpn_param_msb = None;
        state.rpn_param_lsb = None;
        state.last_rpn_null_ms = Some(timestamp_ms);
        state.rpn_null_reset_count = state.rpn_null_reset_count.saturating_add(1);
        MidiParseOutcome::RpnNullReset {
            channel,
            timestamp_ms,
        }
    }
}

fn is_expired(prev_ts: u64, now_ms: u64, timeout: u64) -> bool {
    if timeout == 0 {
        return false;
    }
    now_ms.saturating_sub(prev_ts) > timeout
}

fn combine_14bit(msb: u8, lsb: u8) -> u16 {
    (u16::from(msb) << 7) | u16::from(lsb)
}

fn split_14bit(val: u16) -> (u8, u8) {
    let clamped = val.min(MAX_MIDI_14BIT_VALUE);
    let msb = ((clamped >> 7) & 0x7F) as u8;
    let lsb = (clamped & 0x7F) as u8;
    (msb, lsb)
}

fn build_14bit_event(
    channel: u8,
    kind: MidiControlKind,
    raw: u16,
    timestamp_ms: u64,
) -> ParsedMidiControlEvent {
    let normalized = f64::from(raw) / f64::from(MAX_MIDI_14BIT_VALUE);
    ParsedMidiControlEvent {
        address: MidiControlAddress { channel, kind },
        raw_value: raw,
        max_raw: MAX_MIDI_14BIT_VALUE,
        normalized,
        resolution: ControlResolution::Bit14,
        timestamp_ms,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MappingScope {
    Global,
    Track { track_id: u32 },
    Focus { device_id: u32 },
}

impl MappingScope {
    pub fn precedence_rank(self) -> u8 {
        match self {
            Self::Global => 1,
            Self::Track { .. } => 2,
            Self::Focus { .. } => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Global => "Global",
            Self::Track { .. } => "Track",
            Self::Focus { .. } => "Focus",
        }
    }

    pub fn matches_context(self, ctx: &ActiveRuntimeContext) -> bool {
        match self {
            Self::Global => true,
            Self::Track { track_id } => ctx.active_track_id == Some(track_id),
            Self::Focus { device_id } => ctx.focused_device_id == Some(device_id),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ActiveRuntimeContext {
    pub active_track_id: Option<u32>,
    pub focused_device_id: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PickupMode {
    Jump,
    Pickup,
    ValueScaling,
}

impl PickupMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Jump => "Jump",
            Self::Pickup => "Pickup",
            Self::ValueScaling => "ValueScaling",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseCurve {
    Linear,
    Logarithmic,
    Exponential,
    Stepped { steps: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterRange {
    pub min_value: f64,
    pub max_value: f64,
    pub curve: ResponseCurve,
    pub inverted: bool,
}

impl ParameterRange {
    pub fn unit_linear() -> Self {
        Self {
            min_value: 0.0,
            max_value: 1.0,
            curve: ResponseCurve::Linear,
            inverted: false,
        }
    }

    pub fn validate(&self) -> Result<(), MidiLearnSpecError> {
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(MidiLearnSpecError::InvalidParameterRange {
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        if let ResponseCurve::Stepped { steps } = self.curve {
            if steps < 2 {
                return Err(MidiLearnSpecError::InvalidSteppedCount(steps));
            }
        }
        Ok(())
    }

    pub fn apply(&self, normalized: f64) -> f64 {
        let clamped = normalized.clamp(0.0, 1.0);
        let directed = if self.inverted {
            1.0 - clamped
        } else {
            clamped
        };
        let shaped = match self.curve {
            ResponseCurve::Linear => directed,
            ResponseCurve::Exponential => directed * directed,
            ResponseCurve::Logarithmic => directed.sqrt(),
            ResponseCurve::Stepped { steps } => {
                let denom = f64::from(steps.saturating_sub(1).max(1));
                (directed * denom).round() / denom
            }
        };
        self.min_value + (self.max_value - self.min_value) * shaped
    }

    pub fn invert_to_normalized(&self, value: f64) -> f64 {
        let span = self.max_value - self.min_value;
        if span <= 0.0 || !value.is_finite() {
            return 0.0;
        }
        let shaped = ((value - self.min_value) / span).clamp(0.0, 1.0);
        let directed = match self.curve {
            ResponseCurve::Linear => shaped,
            ResponseCurve::Exponential => shaped.sqrt(),
            ResponseCurve::Logarithmic => shaped * shaped,
            ResponseCurve::Stepped { steps } => {
                let denom = f64::from(steps.saturating_sub(1).max(1));
                (shaped * denom).round() / denom
            }
        };
        if self.inverted {
            (1.0 - directed).clamp(0.0, 1.0)
        } else {
            directed.clamp(0.0, 1.0)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiMappingEntry {
    pub mapping_id: u64,
    pub address: MidiControlAddress,
    pub target_param_id: String,
    pub scope: MappingScope,
    pub priority: u16,
    pub pickup_mode: PickupMode,
    pub hysteresis_deadzone: f64,
    pub range: ParameterRange,
    pub feedback_enabled: bool,
}

impl MidiMappingEntry {
    pub fn validate(&self) -> Result<(), MidiLearnSpecError> {
        self.address.validate()?;
        if self.target_param_id.trim().is_empty() {
            return Err(MidiLearnSpecError::EmptyParameterId);
        }
        if !self.hysteresis_deadzone.is_finite()
            || self.hysteresis_deadzone < 0.0
            || self.hysteresis_deadzone > MAX_HYSTERESIS_DEADZONE
        {
            return Err(MidiLearnSpecError::InvalidHysteresisDeadzone(
                self.hysteresis_deadzone,
            ));
        }
        self.range.validate()?;
        Ok(())
    }

    fn arbitration_key(&self) -> (u8, u16, std::cmp::Reverse<u64>) {
        (
            self.scope.precedence_rank(),
            self.priority,
            std::cmp::Reverse(self.mapping_id),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictKind {
    DuplicateExactAddressAndScope,
    ShadowedByHigherScope,
    Cc14BitOverlapWith7Bit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingConflict {
    pub address: MidiControlAddress,
    pub conflict_kind: ConflictKind,
    pub winner_mapping_id: u64,
    pub loser_mapping_ids: Vec<u64>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictArbitrationReport {
    pub conflicts: Vec<MappingConflict>,
    pub hard_conflict_count: usize,
    pub shadow_conflict_count: usize,
}

#[derive(Debug, Clone, Default)]
pub struct MidiLearnRegistry {
    entries: BTreeMap<u64, MidiMappingEntry>,
}

impl MidiLearnRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, entry: MidiMappingEntry) -> Result<(), MidiLearnSpecError> {
        entry.validate()?;
        if self.entries.contains_key(&entry.mapping_id) {
            return Err(MidiLearnSpecError::DuplicateMappingId(entry.mapping_id));
        }
        self.entries.insert(entry.mapping_id, entry);
        Ok(())
    }

    pub fn remove(&mut self, mapping_id: u64) -> Result<MidiMappingEntry, MidiLearnSpecError> {
        self.entries
            .remove(&mapping_id)
            .ok_or(MidiLearnSpecError::MappingNotFound(mapping_id))
    }

    pub fn get(&self, mapping_id: u64) -> Option<&MidiMappingEntry> {
        self.entries.get(&mapping_id)
    }

    pub fn entries(&self) -> &BTreeMap<u64, MidiMappingEntry> {
        &self.entries
    }

    pub fn resolve_active(
        &self,
        address: MidiControlAddress,
        ctx: &ActiveRuntimeContext,
    ) -> Option<&MidiMappingEntry> {
        self.entries
            .values()
            .filter(|entry| entry.address == address && entry.scope.matches_context(ctx))
            .max_by_key(|entry| entry.arbitration_key())
    }

    pub fn detect_conflicts(&self) -> ConflictArbitrationReport {
        let mut by_address: BTreeMap<MidiControlAddress, Vec<&MidiMappingEntry>> = BTreeMap::new();
        for entry in self.entries.values() {
            by_address.entry(entry.address).or_default().push(entry);
        }

        let mut conflicts = Vec::new();
        let mut hard_conflict_count = 0usize;
        let mut shadow_conflict_count = 0usize;

        for (address, mut group) in by_address {
            if group.len() < 2 {
                continue;
            }
            group.sort_by(|a, b| b.arbitration_key().cmp(&a.arbitration_key()));

            let mut by_scope: BTreeMap<MappingScope, Vec<&MidiMappingEntry>> = BTreeMap::new();
            for entry in &group {
                by_scope.entry(entry.scope).or_default().push(*entry);
            }

            for (scope, scope_entries) in &by_scope {
                if scope_entries.len() >= 2 {
                    let winner = scope_entries[0].mapping_id;
                    let losers: Vec<u64> =
                        scope_entries[1..].iter().map(|e| e.mapping_id).collect();
                    hard_conflict_count += 1;
                    conflicts.push(MappingConflict {
                        address,
                        conflict_kind: ConflictKind::DuplicateExactAddressAndScope,
                        winner_mapping_id: winner,
                        loser_mapping_ids: losers,
                        reason: format!(
                            "同一通道与同一作用域 {} 下存在多重绑定，按优先级与映射编号仲裁由 #{} 胜出",
                            scope.label(),
                            winner
                        ),
                    });
                }
            }

            if by_scope.len() >= 2 {
                let winner = group[0].mapping_id;
                let winner_scope = group[0].scope;
                let losers: Vec<u64> = group
                    .iter()
                    .filter(|e| e.scope != winner_scope)
                    .map(|e| e.mapping_id)
                    .collect();
                if !losers.is_empty() {
                    shadow_conflict_count += 1;
                    conflicts.push(MappingConflict {
                        address,
                        conflict_kind: ConflictKind::ShadowedByHigherScope,
                        winner_mapping_id: winner,
                        loser_mapping_ids: losers,
                        reason: format!(
                            "跨作用域多重绑定重叠，高优先级作用域 {} 的映射 #{} 在激活时遮蔽低级作用域映射",
                            winner_scope.label(),
                            winner
                        ),
                    });
                }
            }
        }

        let mut cc14_by_channel: BTreeMap<u8, Vec<&MidiMappingEntry>> = BTreeMap::new();
        let mut cc7_by_channel: BTreeMap<u8, Vec<&MidiMappingEntry>> = BTreeMap::new();

        for entry in self.entries.values() {
            match entry.address.kind {
                MidiControlKind::Cc14Bit { .. } => {
                    cc14_by_channel
                        .entry(entry.address.channel)
                        .or_default()
                        .push(entry);
                }
                MidiControlKind::Cc7Bit { .. } => {
                    cc7_by_channel
                        .entry(entry.address.channel)
                        .or_default()
                        .push(entry);
                }
                MidiControlKind::Nrpn { .. } => {}
            }
        }

        for (channel, mut cc14_list) in cc14_by_channel {
            let Some(cc7_list) = cc7_by_channel.get(&channel) else {
                continue;
            };
            cc14_list.sort_by_key(|e| e.mapping_id);
            for cc14_entry in cc14_list {
                let MidiControlKind::Cc14Bit { msb_cc, lsb_cc } = cc14_entry.address.kind else {
                    continue;
                };
                let mut overlapping: Vec<u64> = cc7_list
                    .iter()
                    .filter_map(|cc7_entry| match cc7_entry.address.kind {
                        MidiControlKind::Cc7Bit { controller }
                            if controller == msb_cc || controller == lsb_cc =>
                        {
                            Some(cc7_entry.mapping_id)
                        }
                        _ => None,
                    })
                    .collect();
                overlapping.sort_unstable();
                if !overlapping.is_empty() {
                    hard_conflict_count += 1;
                    conflicts.push(MappingConflict {
                        address: cc14_entry.address,
                        conflict_kind: ConflictKind::Cc14BitOverlapWith7Bit,
                        winner_mapping_id: cc14_entry.mapping_id,
                        loser_mapping_ids: overlapping,
                        reason: format!(
                            "通道 {} 的 14-bit CC 对 (MSB={}, LSB={}) 与 7-bit CC 映射编号重叠，优先保留 14-bit 映射 #{}",
                            channel, msb_cc, lsb_cc, cc14_entry.mapping_id
                        ),
                    });
                }
            }
        }

        ConflictArbitrationReport {
            conflicts,
            hard_conflict_count,
            shadow_conflict_count,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LearnSessionState {
    Idle,
    Armed {
        next_mapping_id: u64,
        target_param_id: String,
        scope: MappingScope,
        priority: u16,
        pickup_mode: PickupMode,
        hysteresis_deadzone: f64,
        range: ParameterRange,
        feedback_enabled: bool,
    },
}

#[derive(Debug, Clone)]
pub struct MidiLearnSession {
    state: LearnSessionState,
}

impl Default for MidiLearnSession {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiLearnSession {
    pub fn new() -> Self {
        Self {
            state: LearnSessionState::Idle,
        }
    }

    pub fn state(&self) -> &LearnSessionState {
        &self.state
    }

    pub fn arm(
        &mut self,
        next_mapping_id: u64,
        target_param_id: String,
        scope: MappingScope,
        priority: u16,
        pickup_mode: PickupMode,
        hysteresis_deadzone: f64,
        range: ParameterRange,
        feedback_enabled: bool,
    ) -> Result<(), MidiLearnSpecError> {
        if target_param_id.trim().is_empty() {
            return Err(MidiLearnSpecError::EmptyParameterId);
        }
        if !hysteresis_deadzone.is_finite()
            || hysteresis_deadzone < 0.0
            || hysteresis_deadzone > MAX_HYSTERESIS_DEADZONE
        {
            return Err(MidiLearnSpecError::InvalidHysteresisDeadzone(
                hysteresis_deadzone,
            ));
        }
        range.validate()?;
        self.state = LearnSessionState::Armed {
            next_mapping_id,
            target_param_id,
            scope,
            priority,
            pickup_mode,
            hysteresis_deadzone,
            range,
            feedback_enabled,
        };
        Ok(())
    }

    pub fn cancel(&mut self) {
        self.state = LearnSessionState::Idle;
    }

    pub fn capture_event(
        &mut self,
        event: &ParsedMidiControlEvent,
    ) -> Result<MidiMappingEntry, MidiLearnSpecError> {
        let LearnSessionState::Armed {
            next_mapping_id,
            target_param_id,
            scope,
            priority,
            pickup_mode,
            hysteresis_deadzone,
            range,
            feedback_enabled,
        } = &self.state
        else {
            return Err(MidiLearnSpecError::LearnSessionNotArmed);
        };

        let entry = MidiMappingEntry {
            mapping_id: *next_mapping_id,
            address: event.address,
            target_param_id: target_param_id.clone(),
            scope: *scope,
            priority: *priority,
            pickup_mode: *pickup_mode,
            hysteresis_deadzone: *hysteresis_deadzone,
            range: *range,
            feedback_enabled: *feedback_enabled,
        };
        entry.validate()?;
        self.state = LearnSessionState::Idle;
        Ok(entry)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakeoverState {
    pub caught: bool,
    pub last_hardware_norm: Option<f64>,
    pub last_software_norm: f64,
    pub last_output_norm: f64,
    pub hysteresis_deadzone: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakeoverDecision {
    pub applied: bool,
    pub output_normalized: f64,
    pub mapped_value: f64,
    pub caught: bool,
    pub delta_from_software: f64,
    pub suppressed_by_deadzone: bool,
}

#[derive(Debug, Clone, Default)]
pub struct TakeoverEngine {
    states: BTreeMap<u64, TakeoverState>,
}

impl TakeoverEngine {
    pub fn new() -> Self {
        Self {
            states: BTreeMap::new(),
        }
    }

    pub fn state(&self, mapping_id: u64) -> Option<&TakeoverState> {
        self.states.get(&mapping_id)
    }

    pub fn notify_software_change(
        &mut self,
        mapping_id: u64,
        new_software_norm: f64,
    ) -> Result<(), MidiLearnSpecError> {
        validate_normalized(new_software_norm)?;
        if let Some(st) = self.states.get_mut(&mapping_id) {
            if (new_software_norm - st.last_output_norm).abs() > st.hysteresis_deadzone {
                st.caught = false;
            }
            st.last_software_norm = new_software_norm;
            st.last_output_norm = new_software_norm;
        }
        Ok(())
    }

    pub fn process_hardware_input(
        &mut self,
        entry: &MidiMappingEntry,
        hardware_norm: f64,
        current_software_norm: f64,
    ) -> Result<TakeoverDecision, MidiLearnSpecError> {
        entry.validate()?;
        validate_normalized(hardware_norm)?;
        validate_normalized(current_software_norm)?;

        let dz = entry.hysteresis_deadzone;
        let st = self
            .states
            .entry(entry.mapping_id)
            .or_insert(TakeoverState {
                caught: entry.pickup_mode == PickupMode::Jump,
                last_hardware_norm: None,
                last_software_norm: current_software_norm,
                last_output_norm: current_software_norm,
                hysteresis_deadzone: dz,
            });

        st.hysteresis_deadzone = dz;
        if (current_software_norm - st.last_output_norm).abs() > dz
            && entry.pickup_mode != PickupMode::Jump
        {
            st.caught = false;
            st.last_output_norm = current_software_norm;
        }
        st.last_software_norm = current_software_norm;

        let prev_hw = st.last_hardware_norm;
        let delta = (hardware_norm - current_software_norm).abs();

        let (applied, output_norm, suppressed) = match entry.pickup_mode {
            PickupMode::Jump => {
                st.caught = true;
                if let Some(prev) = prev_hw {
                    if (hardware_norm - prev).abs() <= dz
                        && (hardware_norm - st.last_output_norm).abs() <= dz
                    {
                        (false, st.last_output_norm, true)
                    } else {
                        (true, hardware_norm, false)
                    }
                } else {
                    (true, hardware_norm, false)
                }
            }
            PickupMode::Pickup => {
                let crossed = match prev_hw {
                    Some(prev) => {
                        let d_prev = prev - current_software_norm;
                        let d_curr = hardware_norm - current_software_norm;
                        (d_prev <= 0.0 && d_curr >= 0.0) || (d_prev >= 0.0 && d_curr <= 0.0)
                    }
                    None => false,
                };
                if !st.caught && (delta <= dz || crossed) {
                    st.caught = true;
                }
                if st.caught {
                    if (hardware_norm - st.last_output_norm).abs() <= dz * 0.5 && delta <= dz * 0.5
                    {
                        (false, st.last_output_norm, true)
                    } else {
                        (true, hardware_norm, false)
                    }
                } else {
                    (false, current_software_norm, false)
                }
            }
            PickupMode::ValueScaling => {
                let crossed = match prev_hw {
                    Some(prev) => {
                        let d_prev = prev - current_software_norm;
                        let d_curr = hardware_norm - current_software_norm;
                        (d_prev <= 0.0 && d_curr >= 0.0) || (d_prev >= 0.0 && d_curr <= 0.0)
                    }
                    None => false,
                };
                if !st.caught && (delta <= dz || crossed) {
                    st.caught = true;
                }
                if st.caught {
                    (true, hardware_norm, false)
                } else if let Some(prev) = prev_hw {
                    let hw_step = hardware_norm - prev;
                    if hw_step.abs() <= dz * 0.25 {
                        (false, current_software_norm, true)
                    } else {
                        let scaled =
                            compute_value_scaling(prev, hardware_norm, current_software_norm);
                        if (scaled - hardware_norm).abs() <= dz {
                            st.caught = true;
                        }
                        (true, scaled, false)
                    }
                } else {
                    (false, current_software_norm, false)
                }
            }
        };

        st.last_hardware_norm = Some(hardware_norm);
        if applied {
            st.last_output_norm = output_norm;
        }

        let mapped_value = entry.range.apply(output_norm);
        Ok(TakeoverDecision {
            applied,
            output_normalized: output_norm,
            mapped_value,
            caught: st.caught,
            delta_from_software: (output_norm - current_software_norm).abs(),
            suppressed_by_deadzone: suppressed,
        })
    }
}

fn validate_normalized(val: f64) -> Result<(), MidiLearnSpecError> {
    if !val.is_finite() || !(0.0..=1.0).contains(&val) {
        return Err(MidiLearnSpecError::InvalidNormalizedValue(val));
    }
    Ok(())
}

fn compute_value_scaling(prev_hw: f64, curr_hw: f64, current_sw: f64) -> f64 {
    let hw_delta = curr_hw - prev_hw;
    if hw_delta > 0.0 {
        let hw_remaining = (1.0 - prev_hw).max(1e-6);
        let sw_remaining = (1.0 - current_sw).max(0.0);
        let ratio = (hw_delta / hw_remaining).clamp(0.0, 1.0);
        (current_sw + sw_remaining * ratio).clamp(0.0, 1.0)
    } else if hw_delta < 0.0 {
        let hw_remaining = prev_hw.max(1e-6);
        let sw_remaining = current_sw.max(0.0);
        let ratio = ((-hw_delta) / hw_remaining).clamp(0.0, 1.0);
        (current_sw - sw_remaining * ratio).clamp(0.0, 1.0)
    } else {
        current_sw
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeedbackFrame {
    pub channel: u8,
    pub controller: u8,
    pub value: u8,
    pub sequence_index: u32,
    pub mapping_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackPlan {
    pub frames: Vec<FeedbackFrame>,
    pub skipped_disabled: usize,
    pub skipped_unchanged: usize,
    pub skipped_inactive_scope: usize,
    pub rpn_null_appended: bool,
}

pub fn build_feedback_plan(
    registry: &MidiLearnRegistry,
    ctx: &ActiveRuntimeContext,
    software_values: &BTreeMap<String, f64>,
    last_sent_raw: &mut BTreeMap<u64, u16>,
    append_rpn_null: bool,
) -> Result<FeedbackPlan, MidiLearnSpecError> {
    let mut frames = Vec::new();
    let mut skipped_disabled = 0usize;
    let mut skipped_unchanged = 0usize;
    let mut skipped_inactive_scope = 0usize;
    let mut rpn_null_appended = false;

    let mut ordered_entries: Vec<&MidiMappingEntry> = registry.entries().values().collect();
    ordered_entries.sort_by_key(|e| (e.address.channel, e.mapping_id));

    let mut seq = 0u32;

    for entry in ordered_entries {
        if !entry.feedback_enabled {
            skipped_disabled += 1;
            continue;
        }
        if !entry.scope.matches_context(ctx) {
            skipped_inactive_scope += 1;
            continue;
        }
        let Some(&sw_value) = software_values.get(&entry.target_param_id) else {
            continue;
        };
        let norm = entry.range.invert_to_normalized(sw_value);
        validate_normalized(norm)?;

        let max_raw = entry.address.kind.max_raw_value();
        let raw_val = (norm * f64::from(max_raw))
            .round()
            .clamp(0.0, f64::from(max_raw)) as u16;

        if last_sent_raw.get(&entry.mapping_id) == Some(&raw_val) {
            skipped_unchanged += 1;
            continue;
        }
        last_sent_raw.insert(entry.mapping_id, raw_val);

        match entry.address.kind {
            MidiControlKind::Cc7Bit { controller } => {
                frames.push(FeedbackFrame {
                    channel: entry.address.channel,
                    controller,
                    value: (raw_val as u8).min(MAX_MIDI_DATA_BYTE),
                    sequence_index: seq,
                    mapping_id: entry.mapping_id,
                });
                seq += 1;
            }
            MidiControlKind::Cc14Bit { msb_cc, lsb_cc } => {
                let (msb, lsb) = split_14bit(raw_val);
                frames.push(FeedbackFrame {
                    channel: entry.address.channel,
                    controller: msb_cc,
                    value: msb,
                    sequence_index: seq,
                    mapping_id: entry.mapping_id,
                });
                seq += 1;
                frames.push(FeedbackFrame {
                    channel: entry.address.channel,
                    controller: lsb_cc,
                    value: lsb,
                    sequence_index: seq,
                    mapping_id: entry.mapping_id,
                });
                seq += 1;
            }
            MidiControlKind::Nrpn { parameter } => {
                let (p_msb, p_lsb) = split_14bit(parameter);
                let (v_msb, v_lsb) = split_14bit(raw_val);
                for (cc, val) in [
                    (CC_NRPN_MSB, p_msb),
                    (CC_NRPN_LSB, p_lsb),
                    (CC_DATA_ENTRY_MSB, v_msb),
                    (CC_DATA_ENTRY_LSB, v_lsb),
                ] {
                    frames.push(FeedbackFrame {
                        channel: entry.address.channel,
                        controller: cc,
                        value: val,
                        sequence_index: seq,
                        mapping_id: entry.mapping_id,
                    });
                    seq += 1;
                }
                if append_rpn_null {
                    for (cc, val) in [
                        (CC_RPN_MSB, MAX_MIDI_DATA_BYTE),
                        (CC_RPN_LSB, MAX_MIDI_DATA_BYTE),
                    ] {
                        frames.push(FeedbackFrame {
                            channel: entry.address.channel,
                            controller: cc,
                            value: val,
                            sequence_index: seq,
                            mapping_id: entry.mapping_id,
                        });
                        seq += 1;
                    }
                    rpn_null_appended = true;
                }
            }
        }
    }

    Ok(FeedbackPlan {
        frames,
        skipped_disabled,
        skipped_unchanged,
        skipped_inactive_scope,
        rpn_null_appended,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoverageAuditReport {
    pub total_catalog_params: usize,
    pub mapped_catalog_params: usize,
    pub unmapped_params: Vec<String>,
    pub orphan_mapping_ids: Vec<u64>,
    pub coverage_ratio: f64,
    pub by_scope_counts: BTreeMap<String, usize>,
    pub by_resolution_counts: BTreeMap<String, usize>,
    pub by_pickup_mode_counts: BTreeMap<String, usize>,
    pub feedback_enabled_count: usize,
    pub hard_conflict_count: usize,
    pub shadow_conflict_count: usize,
    pub audit_passed: bool,
}

pub fn audit_mapping_coverage(
    registry: &MidiLearnRegistry,
    parameter_catalog: &BTreeSet<String>,
    min_coverage_threshold: f64,
) -> Result<CoverageAuditReport, MidiLearnSpecError> {
    if !min_coverage_threshold.is_finite() || !(0.0..=1.0).contains(&min_coverage_threshold) {
        return Err(MidiLearnSpecError::InvalidCoverageThreshold(
            min_coverage_threshold,
        ));
    }

    let mut mapped_set: BTreeSet<String> = BTreeSet::new();
    let mut orphan_mapping_ids = Vec::new();
    let mut by_scope_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_resolution_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_pickup_mode_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut feedback_enabled_count = 0usize;

    for entry in registry.entries().values() {
        *by_scope_counts
            .entry(entry.scope.label().to_string())
            .or_insert(0) += 1;
        let res_label = match entry.address.kind.resolution() {
            ControlResolution::Bit7 => "Bit7",
            ControlResolution::Bit14 => "Bit14",
        };
        *by_resolution_counts
            .entry(res_label.to_string())
            .or_insert(0) += 1;
        *by_pickup_mode_counts
            .entry(entry.pickup_mode.label().to_string())
            .or_insert(0) += 1;
        if entry.feedback_enabled {
            feedback_enabled_count += 1;
        }
        if parameter_catalog.contains(&entry.target_param_id) {
            mapped_set.insert(entry.target_param_id.clone());
        } else {
            orphan_mapping_ids.push(entry.mapping_id);
        }
    }

    let unmapped_params: Vec<String> = parameter_catalog
        .iter()
        .filter(|param| !mapped_set.contains(*param))
        .cloned()
        .collect();

    let total_catalog_params = parameter_catalog.len();
    let mapped_catalog_params = mapped_set.len();
    let coverage_ratio = if total_catalog_params == 0 {
        1.0
    } else {
        mapped_catalog_params as f64 / total_catalog_params as f64
    };

    let conflict_report = registry.detect_conflicts();
    let audit_passed = conflict_report.hard_conflict_count == 0
        && orphan_mapping_ids.is_empty()
        && coverage_ratio >= min_coverage_threshold;

    Ok(CoverageAuditReport {
        total_catalog_params,
        mapped_catalog_params,
        unmapped_params,
        orphan_mapping_ids,
        coverage_ratio,
        by_scope_counts,
        by_resolution_counts,
        by_pickup_mode_counts,
        feedback_enabled_count,
        hard_conflict_count: conflict_report.hard_conflict_count,
        shadow_conflict_count: conflict_report.shadow_conflict_count,
        audit_passed,
    })
}

#[cfg(test)]
mod tests;
