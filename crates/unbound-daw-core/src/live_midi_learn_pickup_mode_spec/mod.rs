use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_DATA_7BIT: u8 = 127;
const MAX_MIDI_DATA_14BIT: u16 = 16_383;
const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const EPSILON: f64 = 1.0e-9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiLearnError {
    InvalidChannel,
    InvalidSevenBitData,
    InvalidFourteenBitData,
    InvalidNormalizedValue,
    EmptyParameterId,
    InvalidRange,
    InvalidCurveParameter,
    InvalidBipolarCenter,
    InvalidQuantizeSteps,
    InvalidDeadzone,
    InvalidTolerance,
    InvalidTimeout,
    BindingConflict,
}

impl MidiLearnError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidChannel => "MIDI 通道编号超出有效范围 0..=15",
            Self::InvalidSevenBitData => "MIDI 7 位数据字节超出有效范围 0..=127",
            Self::InvalidFourteenBitData => "MIDI 14 位数据值超出有效范围 0..=16383",
            Self::InvalidNormalizedValue => "归一化数值必须是位于 0.0..=1.0 的有限浮点数",
            Self::EmptyParameterId => "目标参数标识不能为空或仅包含空白字符",
            Self::InvalidRange => "参数映射范围最小值必须小于最大值且均为有限浮点数",
            Self::InvalidCurveParameter => "响应曲线系数必须是大于 0.0 的有限浮点数",
            Self::InvalidBipolarCenter => "双极中心点必须位于归一化区间 0.05..=0.95 内",
            Self::InvalidQuantizeSteps => "量化步数至少为 2",
            Self::InvalidDeadzone => "死区配置不合法：边缘、中心或迟滞宽度超出允许范围",
            Self::InvalidTolerance => "接管容差必须是位于 0.0..=0.5 的有限浮点数",
            Self::InvalidTimeout => "自动学习超时刻度必须大于 0",
            Self::BindingConflict => "该 MIDI 来源已存在绑定且未允许覆盖",
        }
    }
}

impl fmt::Display for MidiLearnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for MidiLearnError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiSource {
    Cc { channel: u8, controller: u8 },
    Note { channel: u8, note: u8 },
    Nrpn14 { channel: u8, param: u16 },
}

impl MidiSource {
    pub fn validate(self) -> Result<(), MidiLearnError> {
        match self {
            Self::Cc {
                channel,
                controller,
            } => {
                validate_channel(channel)?;
                validate_7bit(controller)?;
                Ok(())
            }
            Self::Note { channel, note } => {
                validate_channel(channel)?;
                validate_7bit(note)?;
                Ok(())
            }
            Self::Nrpn14 { channel, param } => {
                validate_channel(channel)?;
                validate_14bit(param)?;
                Ok(())
            }
        }
    }

    pub fn channel(self) -> u8 {
        match self {
            Self::Cc { channel, .. }
            | Self::Note { channel, .. }
            | Self::Nrpn14 { channel, .. } => channel,
        }
    }

    pub fn is_14bit(self) -> bool {
        matches!(self, Self::Nrpn14 { .. })
    }

    pub fn normalize_raw(self, raw: u16) -> Result<f64, MidiLearnError> {
        self.validate()?;
        if self.is_14bit() {
            validate_14bit(raw)?;
            Ok(f64::from(raw) / f64::from(MAX_MIDI_DATA_14BIT))
        } else {
            if raw > u16::from(MAX_MIDI_DATA_7BIT) {
                return Err(MidiLearnError::InvalidSevenBitData);
            }
            Ok(f64::from(raw) / f64::from(MAX_MIDI_DATA_7BIT))
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Cc { .. } => 1,
            Self::Note { .. } => 2,
            Self::Nrpn14 { .. } => 3,
        }
    }

    fn code(self) -> u16 {
        match self {
            Self::Cc { controller, .. } => u16::from(controller),
            Self::Note { note, .. } => u16::from(note),
            Self::Nrpn14 { param, .. } => param,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiRawEvent {
    Cc {
        channel: u8,
        controller: u8,
        value: u8,
    },
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    NoteOff {
        channel: u8,
        note: u8,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ChannelNrpnState {
    param_msb: Option<u8>,
    param_lsb: Option<u8>,
    data_msb: Option<u8>,
    data_lsb: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NrpnDecoder {
    channels: BTreeMap<u8, ChannelNrpnState>,
}

impl NrpnDecoder {
    pub fn new() -> Self {
        Self {
            channels: BTreeMap::new(),
        }
    }

    pub fn reset(&mut self) {
        self.channels.clear();
    }

    pub fn feed_cc(
        &mut self,
        channel: u8,
        controller: u8,
        value: u8,
    ) -> Result<Option<(MidiSource, u16)>, MidiLearnError> {
        validate_channel(channel)?;
        validate_7bit(controller)?;
        validate_7bit(value)?;
        let state = self.channels.entry(channel).or_default();
        match controller {
            CC_NRPN_MSB => {
                state.param_msb = Some(value);
                state.data_msb = None;
                state.data_lsb = None;
                Ok(None)
            }
            CC_NRPN_LSB => {
                state.param_lsb = Some(value);
                state.data_msb = None;
                state.data_lsb = None;
                Ok(None)
            }
            CC_DATA_ENTRY_MSB => {
                state.data_msb = Some(value);
                if let (Some(p_msb), Some(p_lsb)) = (state.param_msb, state.param_lsb) {
                    let param = (u16::from(p_msb) << 7) | u16::from(p_lsb);
                    let raw = (u16::from(value) << 7) | u16::from(state.data_lsb.unwrap_or(0));
                    return Ok(Some((MidiSource::Nrpn14 { channel, param }, raw)));
                }
                Ok(None)
            }
            CC_DATA_ENTRY_LSB => {
                state.data_lsb = Some(value);
                if let (Some(p_msb), Some(p_lsb), Some(d_msb)) =
                    (state.param_msb, state.param_lsb, state.data_msb)
                {
                    let param = (u16::from(p_msb) << 7) | u16::from(p_lsb);
                    let raw = (u16::from(d_msb) << 7) | u16::from(value);
                    return Ok(Some((MidiSource::Nrpn14 { channel, param }, raw)));
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickupMode {
    None,
    Pickup,
    ValueScaling,
}

impl PickupMode {
    fn tag(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Pickup => 1,
            Self::ValueScaling => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ResponseCurve {
    Linear,
    Exponential(f64),
    Logarithmic(f64),
    SCurve(f64),
}

impl ResponseCurve {
    pub fn validate(self) -> Result<(), MidiLearnError> {
        match self {
            Self::Linear => Ok(()),
            Self::Exponential(k) | Self::Logarithmic(k) | Self::SCurve(k) => {
                if !k.is_finite() || k <= 0.0 {
                    return Err(MidiLearnError::InvalidCurveParameter);
                }
                Ok(())
            }
        }
    }

    pub fn apply(self, t: f64) -> Result<f64, MidiLearnError> {
        self.validate()?;
        validate_normalized(t)?;
        let out = match self {
            Self::Linear => t,
            Self::Exponential(k) => t.powf(k),
            Self::Logarithmic(k) => 1.0 - (1.0 - t).powf(k),
            Self::SCurve(k) => {
                if t <= 0.5 {
                    0.5 * (2.0 * t).powf(k)
                } else {
                    1.0 - 0.5 * (2.0 * (1.0 - t)).powf(k)
                }
            }
        };
        Ok(out.clamp(0.0, 1.0))
    }

    pub fn invert(self, y: f64) -> Result<f64, MidiLearnError> {
        self.validate()?;
        validate_normalized(y)?;
        let out = match self {
            Self::Linear => y,
            Self::Exponential(k) => y.powf(1.0 / k),
            Self::Logarithmic(k) => 1.0 - (1.0 - y).powf(1.0 / k),
            Self::SCurve(k) => {
                if y <= 0.5 {
                    0.5 * (2.0 * y).powf(1.0 / k)
                } else {
                    1.0 - 0.5 * (2.0 * (1.0 - y)).powf(1.0 / k)
                }
            }
        };
        Ok(out.clamp(0.0, 1.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScalingConfig {
    pub min_value: f64,
    pub max_value: f64,
    pub invert: bool,
    pub curve: ResponseCurve,
    pub bipolar_center: Option<f64>,
    pub quantize_steps: Option<u32>,
}

impl ScalingConfig {
    pub fn linear_unit() -> Self {
        Self {
            min_value: 0.0,
            max_value: 1.0,
            invert: false,
            curve: ResponseCurve::Linear,
            bipolar_center: None,
            quantize_steps: None,
        }
    }

    pub fn validate(&self) -> Result<(), MidiLearnError> {
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(MidiLearnError::InvalidRange);
        }
        self.curve.validate()?;
        if let Some(center) = self.bipolar_center
            && (!center.is_finite() || !(0.05..=0.95).contains(&center))
        {
            return Err(MidiLearnError::InvalidBipolarCenter);
        }
        if let Some(steps) = self.quantize_steps
            && steps < 2
        {
            return Err(MidiLearnError::InvalidQuantizeSteps);
        }
        Ok(())
    }

    pub fn apply_forward(&self, normalized: f64) -> Result<f64, MidiLearnError> {
        self.validate()?;
        validate_normalized(normalized)?;
        let directed = if self.invert {
            1.0 - normalized
        } else {
            normalized
        };
        let shaped = match self.bipolar_center {
            None => self.curve.apply(directed)?,
            Some(center) => {
                if directed <= center {
                    let seg = ((center - directed) / center).clamp(0.0, 1.0);
                    let curved = self.curve.apply(seg)?;
                    (0.5 - 0.5 * curved).clamp(0.0, 1.0)
                } else {
                    let seg = ((directed - center) / (1.0 - center)).clamp(0.0, 1.0);
                    let curved = self.curve.apply(seg)?;
                    (0.5 + 0.5 * curved).clamp(0.0, 1.0)
                }
            }
        };
        let quantized = match self.quantize_steps {
            Some(steps) => {
                let denom = f64::from(steps - 1);
                (shaped * denom).round() / denom
            }
            None => shaped,
        };
        Ok(self.min_value + quantized * (self.max_value - self.min_value))
    }

    pub fn apply_inverse(&self, param_value: f64) -> Result<f64, MidiLearnError> {
        self.validate()?;
        if !param_value.is_finite() {
            return Err(MidiLearnError::InvalidNormalizedValue);
        }
        let ratio =
            ((param_value - self.min_value) / (self.max_value - self.min_value)).clamp(0.0, 1.0);
        let directed = match self.bipolar_center {
            None => self.curve.invert(ratio)?,
            Some(center) => {
                if ratio <= 0.5 {
                    let seg = ((0.5 - ratio) * 2.0).clamp(0.0, 1.0);
                    let inv = self.curve.invert(seg)?;
                    (center - inv * center).clamp(0.0, 1.0)
                } else {
                    let seg = ((ratio - 0.5) * 2.0).clamp(0.0, 1.0);
                    let inv = self.curve.invert(seg)?;
                    (center + inv * (1.0 - center)).clamp(0.0, 1.0)
                }
            }
        };
        let out = if self.invert {
            1.0 - directed
        } else {
            directed
        };
        Ok(out.clamp(0.0, 1.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeadzoneConfig {
    pub lower_edge: f64,
    pub upper_edge: f64,
    pub center_width: f64,
    pub hysteresis: f64,
}

impl DeadzoneConfig {
    pub fn none() -> Self {
        Self {
            lower_edge: 0.0,
            upper_edge: 0.0,
            center_width: 0.0,
            hysteresis: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), MidiLearnError> {
        if !self.lower_edge.is_finite()
            || !self.upper_edge.is_finite()
            || !self.center_width.is_finite()
            || !self.hysteresis.is_finite()
        {
            return Err(MidiLearnError::InvalidDeadzone);
        }
        if self.lower_edge < 0.0
            || self.upper_edge < 0.0
            || self.center_width < 0.0
            || self.hysteresis < 0.0
        {
            return Err(MidiLearnError::InvalidDeadzone);
        }
        if self.lower_edge + self.upper_edge >= 0.9 {
            return Err(MidiLearnError::InvalidDeadzone);
        }
        if self.center_width > 0.4 || self.hysteresis > 0.25 {
            return Err(MidiLearnError::InvalidDeadzone);
        }
        Ok(())
    }

    pub fn filter_position(&self, normalized: f64) -> Result<f64, MidiLearnError> {
        self.validate()?;
        validate_normalized(normalized)?;
        if normalized <= self.lower_edge {
            return Ok(0.0);
        }
        if normalized >= 1.0 - self.upper_edge {
            return Ok(1.0);
        }
        let span = 1.0 - self.lower_edge - self.upper_edge;
        let remapped = ((normalized - self.lower_edge) / span).clamp(0.0, 1.0);
        if self.center_width <= 0.0 {
            return Ok(remapped);
        }
        let half = self.center_width * 0.5;
        let dist = remapped - 0.5;
        if dist.abs() <= half {
            return Ok(0.5);
        }
        let usable = 0.5 - half;
        if dist < 0.0 {
            let scaled = (0.5 - half - remapped) / usable;
            Ok((0.5 - 0.5 * scaled).clamp(0.0, 0.5))
        } else {
            let scaled = (remapped - (0.5 + half)) / usable;
            Ok((0.5 + 0.5 * scaled).clamp(0.5, 1.0))
        }
    }

    pub fn passes_hysteresis(&self, prev: f64, next: f64) -> bool {
        if self.hysteresis <= 0.0 {
            return true;
        }
        if next <= EPSILON || next >= 1.0 - EPSILON {
            return (next - prev).abs() > EPSILON;
        }
        (next - prev).abs() >= self.hysteresis
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TakeoverState {
    pub locked: bool,
    pub last_raw_norm: Option<f64>,
    pub current_param_norm: f64,
    pub last_emitted_norm: Option<f64>,
    pub scale_anchor_raw: Option<f64>,
    pub scale_anchor_param: f64,
    pub tolerance: f64,
}

impl TakeoverState {
    pub fn new(initial_param_norm: f64, tolerance: f64) -> Result<Self, MidiLearnError> {
        validate_normalized(initial_param_norm)?;
        validate_tolerance(tolerance)?;
        Ok(Self {
            locked: true,
            last_raw_norm: None,
            current_param_norm: initial_param_norm,
            last_emitted_norm: None,
            scale_anchor_raw: None,
            scale_anchor_param: initial_param_norm,
            tolerance,
        })
    }

    pub fn relock(&mut self, current_param_norm: f64) -> Result<(), MidiLearnError> {
        validate_normalized(current_param_norm)?;
        self.locked = true;
        self.current_param_norm = current_param_norm;
        self.scale_anchor_raw = None;
        self.scale_anchor_param = current_param_norm;
        self.last_emitted_norm = None;
        Ok(())
    }

    pub fn process(
        &mut self,
        incoming_norm: f64,
        mode: PickupMode,
        deadzone: &DeadzoneConfig,
    ) -> Result<(Option<f64>, bool), MidiLearnError> {
        validate_normalized(incoming_norm)?;
        deadzone.validate()?;
        let prev_raw = self.last_raw_norm;
        self.last_raw_norm = Some(incoming_norm);

        let mut unlocked_now = false;
        let candidate = match mode {
            PickupMode::None => {
                if self.locked {
                    self.locked = false;
                    unlocked_now = true;
                }
                incoming_norm
            }
            PickupMode::Pickup => {
                if self.locked {
                    let close_enough =
                        (incoming_norm - self.current_param_norm).abs() <= self.tolerance + EPSILON;
                    let crossed = match prev_raw {
                        Some(prev) => {
                            (prev < self.current_param_norm
                                && incoming_norm >= self.current_param_norm)
                                || (prev > self.current_param_norm
                                    && incoming_norm <= self.current_param_norm)
                        }
                        None => false,
                    };
                    if close_enough || crossed {
                        self.locked = false;
                        unlocked_now = true;
                        incoming_norm
                    } else {
                        return Ok((None, false));
                    }
                } else {
                    incoming_norm
                }
            }
            PickupMode::ValueScaling => {
                if self.locked {
                    match self.scale_anchor_raw {
                        None => {
                            self.scale_anchor_raw = Some(incoming_norm);
                            self.scale_anchor_param = self.current_param_norm;
                            if (incoming_norm - self.current_param_norm).abs()
                                <= self.tolerance + EPSILON
                            {
                                self.locked = false;
                                unlocked_now = true;
                                incoming_norm
                            } else {
                                return Ok((None, false));
                            }
                        }
                        Some(anchor_raw) => {
                            let anchor_param = self.scale_anchor_param;
                            if (incoming_norm - anchor_param).abs() <= self.tolerance + EPSILON {
                                self.locked = false;
                                unlocked_now = true;
                                incoming_norm
                            } else if incoming_norm >= anchor_raw {
                                let raw_rem = 1.0 - anchor_raw;
                                if raw_rem <= EPSILON {
                                    self.locked = false;
                                    unlocked_now = true;
                                    1.0
                                } else {
                                    let ratio =
                                        ((incoming_norm - anchor_raw) / raw_rem).clamp(0.0, 1.0);
                                    let scaled = anchor_param + ratio * (1.0 - anchor_param);
                                    if incoming_norm >= 1.0 - EPSILON {
                                        self.locked = false;
                                        unlocked_now = true;
                                    }
                                    scaled.clamp(0.0, 1.0)
                                }
                            } else if anchor_raw <= EPSILON {
                                self.locked = false;
                                unlocked_now = true;
                                0.0
                            } else {
                                let ratio =
                                    ((anchor_raw - incoming_norm) / anchor_raw).clamp(0.0, 1.0);
                                let scaled = anchor_param - ratio * anchor_param;
                                if incoming_norm <= EPSILON {
                                    self.locked = false;
                                    unlocked_now = true;
                                }
                                scaled.clamp(0.0, 1.0)
                            }
                        }
                    }
                } else {
                    incoming_norm
                }
            }
        };

        if let Some(last_emitted) = self.last_emitted_norm
            && !unlocked_now
            && !deadzone.passes_hysteresis(last_emitted, candidate)
        {
            return Ok((None, false));
        }

        self.current_param_norm = candidate;
        self.last_emitted_norm = Some(candidate);
        Ok((Some(candidate), unlocked_now))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LearnTarget {
    pub parameter_id: String,
    pub initial_value: f64,
    pub pickup_mode: PickupMode,
    pub pickup_tolerance: f64,
    pub scaling: ScalingConfig,
    pub deadzone: DeadzoneConfig,
}

impl LearnTarget {
    pub fn validate(&self) -> Result<(), MidiLearnError> {
        if self.parameter_id.trim().is_empty() {
            return Err(MidiLearnError::EmptyParameterId);
        }
        self.scaling.validate()?;
        self.deadzone.validate()?;
        validate_tolerance(self.pickup_tolerance)?;
        if !self.initial_value.is_finite() {
            return Err(MidiLearnError::InvalidNormalizedValue);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BindingEntry {
    pub source: MidiSource,
    pub target: LearnTarget,
    pub takeover: TakeoverState,
    pub created_order: u64,
}

#[derive(Clone, Debug, PartialEq)]
struct LearnSession {
    target: LearnTarget,
    started_tick: u64,
    timeout_ticks: u64,
    replace_existing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LearnOutcome {
    Ignored,
    Bound {
        source: MidiSource,
        parameter_id: String,
        replaced_parameter: Option<String>,
    },
    Expired,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParameterUpdate {
    pub source: MidiSource,
    pub parameter_id: String,
    pub raw_normalized: f64,
    pub filtered_normalized: f64,
    pub parameter_value: f64,
    pub mode: PickupMode,
    pub unlocked_on_event: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MidiLearnEngine {
    bindings: BTreeMap<MidiSource, BindingEntry>,
    nrpn_decoder: NrpnDecoder,
    session: Option<LearnSession>,
    next_order: u64,
}

impl MidiLearnEngine {
    pub fn new() -> Self {
        Self {
            bindings: BTreeMap::new(),
            nrpn_decoder: NrpnDecoder::new(),
            session: None,
            next_order: 1,
        }
    }

    pub fn arm_learn(
        &mut self,
        target: LearnTarget,
        started_tick: u64,
        timeout_ticks: u64,
        replace_existing: bool,
    ) -> Result<(), MidiLearnError> {
        target.validate()?;
        if timeout_ticks == 0 {
            return Err(MidiLearnError::InvalidTimeout);
        }
        self.session = Some(LearnSession {
            target,
            started_tick,
            timeout_ticks,
            replace_existing,
        });
        Ok(())
    }

    pub fn cancel_learn(&mut self) -> bool {
        self.session.take().is_some()
    }

    pub fn is_learning(&self) -> bool {
        self.session.is_some()
    }

    pub fn bind_manual(
        &mut self,
        source: MidiSource,
        target: LearnTarget,
        replace_existing: bool,
    ) -> Result<Option<String>, MidiLearnError> {
        source.validate()?;
        target.validate()?;
        if !replace_existing && self.bindings.contains_key(&source) {
            return Err(MidiLearnError::BindingConflict);
        }
        let init_norm = target.scaling.apply_inverse(target.initial_value)?;
        let takeover = TakeoverState::new(init_norm, target.pickup_tolerance)?;
        let order = self.next_order;
        self.next_order = self.next_order.saturating_add(1);
        let replaced = self
            .bindings
            .insert(
                source,
                BindingEntry {
                    source,
                    target,
                    takeover,
                    created_order: order,
                },
            )
            .map(|entry| entry.target.parameter_id);
        Ok(replaced)
    }

    pub fn unbind(&mut self, source: &MidiSource) -> Option<String> {
        self.bindings
            .remove(source)
            .map(|entry| entry.target.parameter_id)
    }

    pub fn unbind_parameter(&mut self, parameter_id: &str) -> usize {
        let keys: Vec<MidiSource> = self
            .bindings
            .iter()
            .filter(|(_, entry)| entry.target.parameter_id == parameter_id)
            .map(|(source, _)| *source)
            .collect();
        let count = keys.len();
        for key in keys {
            self.bindings.remove(&key);
        }
        count
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn get_binding(&self, source: &MidiSource) -> Option<&BindingEntry> {
        self.bindings.get(source)
    }

    pub fn sync_parameter_value(
        &mut self,
        parameter_id: &str,
        new_param_value: f64,
    ) -> Result<usize, MidiLearnError> {
        if parameter_id.trim().is_empty() {
            return Err(MidiLearnError::EmptyParameterId);
        }
        if !new_param_value.is_finite() {
            return Err(MidiLearnError::InvalidNormalizedValue);
        }
        let mut updated = 0usize;
        for entry in self.bindings.values_mut() {
            if entry.target.parameter_id == parameter_id {
                let norm = entry.target.scaling.apply_inverse(new_param_value)?;
                entry.takeover.relock(norm)?;
                updated += 1;
            }
        }
        Ok(updated)
    }

    pub fn process_raw_event(
        &mut self,
        event: MidiRawEvent,
        current_tick: u64,
    ) -> Result<(LearnOutcome, Option<ParameterUpdate>), MidiLearnError> {
        let expired = match &self.session {
            Some(sess) => current_tick.saturating_sub(sess.started_tick) >= sess.timeout_ticks,
            None => false,
        };
        if expired {
            self.session = None;
            return Ok((LearnOutcome::Expired, None));
        }

        let decoded = match event {
            MidiRawEvent::Cc {
                channel,
                controller,
                value,
            } => {
                if let Some((nrpn_source, nrpn_raw)) =
                    self.nrpn_decoder.feed_cc(channel, controller, value)?
                {
                    Some((nrpn_source, nrpn_raw))
                } else if matches!(
                    controller,
                    CC_NRPN_MSB | CC_NRPN_LSB | CC_DATA_ENTRY_MSB | CC_DATA_ENTRY_LSB
                ) {
                    None
                } else {
                    Some((
                        MidiSource::Cc {
                            channel,
                            controller,
                        },
                        u16::from(value),
                    ))
                }
            }
            MidiRawEvent::NoteOn {
                channel,
                note,
                velocity,
            } => {
                validate_channel(channel)?;
                validate_7bit(note)?;
                validate_7bit(velocity)?;
                Some((MidiSource::Note { channel, note }, u16::from(velocity)))
            }
            MidiRawEvent::NoteOff { channel, note } => {
                validate_channel(channel)?;
                validate_7bit(note)?;
                Some((MidiSource::Note { channel, note }, 0))
            }
        };

        let Some((source, raw_val)) = decoded else {
            return Ok((LearnOutcome::Ignored, None));
        };

        let raw_norm = source.normalize_raw(raw_val)?;

        if let Some(sess) = self.session.take() {
            let param_id = sess.target.parameter_id.clone();
            let replaced = self.bind_manual(source, sess.target, sess.replace_existing)?;
            return Ok((
                LearnOutcome::Bound {
                    source,
                    parameter_id: param_id,
                    replaced_parameter: replaced,
                },
                None,
            ));
        }

        let Some(entry) = self.bindings.get_mut(&source) else {
            return Ok((LearnOutcome::Ignored, None));
        };

        let dz_norm = entry.target.deadzone.filter_position(raw_norm)?;
        let (emitted, unlocked_on_event) =
            entry
                .takeover
                .process(dz_norm, entry.target.pickup_mode, &entry.target.deadzone)?;
        let Some(filtered_norm) = emitted else {
            return Ok((LearnOutcome::Ignored, None));
        };
        let parameter_value = entry.target.scaling.apply_forward(filtered_norm)?;

        Ok((
            LearnOutcome::Ignored,
            Some(ParameterUpdate {
                source,
                parameter_id: entry.target.parameter_id.clone(),
                raw_normalized: raw_norm,
                filtered_normalized: filtered_norm,
                parameter_value,
                mode: entry.target.pickup_mode,
                unlocked_on_event,
            }),
        ))
    }

    pub fn state_checksum(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for (source, entry) in &self.bindings {
            hash = fnv_u8(hash, source.tag());
            hash = fnv_u8(hash, source.channel());
            hash = fnv_u16(hash, source.code());
            hash = fnv_u8(hash, entry.target.pickup_mode.tag());
            hash = fnv_u64(hash, entry.created_order);
            for byte in entry.target.parameter_id.as_bytes() {
                hash = fnv_u8(hash, *byte);
            }
            hash = fnv_u8(hash, u8::from(entry.takeover.locked));
            hash = fnv_u64(hash, entry.takeover.current_param_norm.to_bits());
        }
        hash
    }
}

fn validate_channel(channel: u8) -> Result<(), MidiLearnError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(MidiLearnError::InvalidChannel);
    }
    Ok(())
}

fn validate_7bit(value: u8) -> Result<(), MidiLearnError> {
    if value > MAX_MIDI_DATA_7BIT {
        return Err(MidiLearnError::InvalidSevenBitData);
    }
    Ok(())
}

fn validate_14bit(value: u16) -> Result<(), MidiLearnError> {
    if value > MAX_MIDI_DATA_14BIT {
        return Err(MidiLearnError::InvalidFourteenBitData);
    }
    Ok(())
}

fn validate_normalized(value: f64) -> Result<(), MidiLearnError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(MidiLearnError::InvalidNormalizedValue);
    }
    Ok(())
}

fn validate_tolerance(tolerance: f64) -> Result<(), MidiLearnError> {
    if !tolerance.is_finite() || !(0.0..=0.5).contains(&tolerance) {
        return Err(MidiLearnError::InvalidTolerance);
    }
    Ok(())
}

fn fnv_u8(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV_PRIME)
}

fn fnv_u16(hash: u64, value: u16) -> u64 {
    let bytes = value.to_le_bytes();
    let h1 = fnv_u8(hash, bytes[0]);
    fnv_u8(h1, bytes[1])
}

fn fnv_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash = fnv_u8(hash, byte);
    }
    hash
}

#[cfg(test)]
mod tests;
