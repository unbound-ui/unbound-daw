use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_CH: u8 = 15;
const MAX_7BIT: u8 = 127;
const MAX_14BIT: u16 = 16383;
const PB_CENTER: u16 = 8192;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const CC_DATA_MSB: u8 = 6;
const CC_DATA_LSB: u8 = 38;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiPortId(pub String);

impl MidiPortId {
    pub fn new(raw: impl Into<String>) -> Result<Self, MidiLearnError> {
        let s = raw.into().trim().to_string();
        if s.is_empty() {
            return Err(MidiLearnError::EmptyIdentifier("端口标识".into()));
        }
        Ok(Self(s))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiPortDescriptor {
    pub port_id: MidiPortId,
    pub display_name: String,
    pub online: bool,
    pub supports_14bit_cc: bool,
    pub supports_nrpn: bool,
    pub default_encoder_mode: Option<RelativeEncoderMode>,
}

impl MidiPortDescriptor {
    pub fn new(port_id: MidiPortId, name: impl Into<String>) -> Result<Self, MidiLearnError> {
        let display_name = name.into().trim().to_string();
        if display_name.is_empty() {
            return Err(MidiLearnError::EmptyIdentifier("端口显示名称".into()));
        }
        Ok(Self {
            port_id,
            display_name,
            online: true,
            supports_14bit_cc: true,
            supports_nrpn: true,
            default_encoder_mode: None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiChannelFilter {
    Exact(u8),
    Omni,
}

impl MidiChannelFilter {
    pub fn exact(ch: u8) -> Result<Self, MidiLearnError> {
        if ch > MAX_CH {
            return Err(MidiLearnError::ChannelOutOfRange(ch));
        }
        Ok(Self::Exact(ch))
    }

    pub fn matches(&self, ch: u8) -> bool {
        match self {
            Self::Exact(c) => *c == ch,
            Self::Omni => ch <= MAX_CH,
        }
    }

    pub fn specificity_score(&self) -> u8 {
        if matches!(self, Self::Exact(_)) { 2 } else { 1 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiSourceKind {
    ControlChange7Bit {
        controller: u8,
    },
    ControlChange14Bit {
        msb_controller: u8,
        lsb_controller: u8,
    },
    Nrpn {
        parameter_msb: u8,
        parameter_lsb: u8,
        high_resolution: bool,
    },
    PitchBend,
}

impl MidiSourceKind {
    pub fn cc_7bit(controller: u8) -> Result<Self, MidiLearnError> {
        if controller > MAX_7BIT {
            return Err(MidiLearnError::ControllerOutOfRange(controller));
        }
        Ok(Self::ControlChange7Bit { controller })
    }

    pub fn cc_14bit(msb: u8, lsb: u8) -> Result<Self, MidiLearnError> {
        if msb > 31 {
            return Err(MidiLearnError::Invalid14BitCcPair(
                msb,
                lsb,
                "高字节须位于 0..=31".into(),
            ));
        }
        if lsb != msb + 32 {
            return Err(MidiLearnError::Invalid14BitCcPair(
                msb,
                lsb,
                format!("低字节应为 {}", msb + 32),
            ));
        }
        if msb == CC_DATA_MSB {
            return Err(MidiLearnError::Invalid14BitCcPair(
                msb,
                lsb,
                "CC 6/38 为 NRPN 保留通道".into(),
            ));
        }
        Ok(Self::ControlChange14Bit {
            msb_controller: msb,
            lsb_controller: lsb,
        })
    }

    pub fn nrpn(msb: u8, lsb: u8, high_resolution: bool) -> Result<Self, MidiLearnError> {
        if msb > MAX_7BIT || lsb > MAX_7BIT {
            return Err(MidiLearnError::NrpnAddressOutOfRange(msb, lsb));
        }
        Ok(Self::Nrpn {
            parameter_msb: msb,
            parameter_lsb: lsb,
            high_resolution,
        })
    }

    pub fn nrpn_index(&self) -> Option<u16> {
        match self {
            Self::Nrpn {
                parameter_msb: m,
                parameter_lsb: l,
                ..
            } => Some((u16::from(*m) << 7) | u16::from(*l)),
            _ => None,
        }
    }

    pub fn max_raw_value(&self) -> u16 {
        match self {
            Self::ControlChange7Bit { .. }
            | Self::Nrpn {
                high_resolution: false,
                ..
            } => u16::from(MAX_7BIT),
            _ => MAX_14BIT,
        }
    }

    pub fn has_cross_resolution_collision(&self, other: &Self) -> bool {
        use MidiSourceKind::{ControlChange7Bit as C7, ControlChange14Bit as C14, Nrpn};
        match (*self, *other) {
            (
                C7 { controller: c },
                C14 {
                    msb_controller: m,
                    lsb_controller: l,
                },
            )
            | (
                C14 {
                    msb_controller: m,
                    lsb_controller: l,
                },
                C7 { controller: c },
            ) => c == m || c == l,
            (
                Nrpn {
                    parameter_msb: am,
                    parameter_lsb: al,
                    high_resolution: ah,
                },
                Nrpn {
                    parameter_msb: bm,
                    parameter_lsb: bl,
                    high_resolution: bh,
                },
            ) => am == bm && al == bl && ah != bh,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiSourceKey {
    pub port_id: Option<MidiPortId>,
    pub channel: MidiChannelFilter,
    pub kind: MidiSourceKind,
}

impl MidiSourceKey {
    pub fn new(
        port_id: Option<MidiPortId>,
        channel: MidiChannelFilter,
        kind: MidiSourceKind,
    ) -> Result<Self, MidiLearnError> {
        if let MidiChannelFilter::Exact(ch) = channel {
            MidiChannelFilter::exact(ch)?;
        }
        match kind {
            MidiSourceKind::ControlChange7Bit { controller } => {
                MidiSourceKind::cc_7bit(controller)?;
            }
            MidiSourceKind::ControlChange14Bit {
                msb_controller: m,
                lsb_controller: l,
            } => {
                MidiSourceKind::cc_14bit(m, l)?;
            }
            MidiSourceKind::Nrpn {
                parameter_msb: m,
                parameter_lsb: l,
                high_resolution: h,
            } => {
                MidiSourceKind::nrpn(m, l, h)?;
            }
            MidiSourceKind::PitchBend => {}
        }
        Ok(Self {
            port_id,
            channel,
            kind,
        })
    }

    pub fn matches_incoming(&self, port: &MidiPortId, ch: u8, kind: &MidiSourceKind) -> bool {
        self.port_id.as_ref().is_none_or(|p| p == port)
            && self.channel.matches(ch)
            && &self.kind == kind
    }

    pub fn specificity_rank(&self) -> u8 {
        (if self.port_id.is_some() { 10 } else { 0 }) + self.channel.specificity_score()
    }

    pub fn overlaps_source(&self, other: &Self) -> bool {
        let port_ok = self
            .port_id
            .as_ref()
            .zip(other.port_id.as_ref())
            .is_none_or(|(a, b)| a == b);
        let chan_ok = match (self.channel, other.channel) {
            (MidiChannelFilter::Exact(a), MidiChannelFilter::Exact(b)) => a == b,
            _ => true,
        };
        port_ok
            && chan_ok
            && (self.kind == other.kind || self.kind.has_cross_resolution_collision(&other.kind))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BindingScope {
    Global,
    FocusedTrack,
    FocusedPluginParam { plugin_class_id: u64 },
}

impl BindingScope {
    pub fn priority_rank(&self) -> u8 {
        match self {
            Self::Global => 10,
            Self::FocusedTrack => 30,
            Self::FocusedPluginParam { .. } => 50,
        }
    }

    pub fn is_active(&self, f: &ScopeFocusContext) -> bool {
        match self {
            Self::Global => true,
            Self::FocusedTrack => f.focused_track_id.is_some(),
            Self::FocusedPluginParam { plugin_class_id } => {
                f.focused_plugin_class_id == Some(*plugin_class_id)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScopeFocusContext {
    pub focused_track_id: Option<u64>,
    pub focused_plugin_class_id: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopePreemptionPolicy {
    HighestScopeWins,
    StackAllActiveScopes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPolicy {
    RejectOnConflict,
    OverwriteSameScope,
    OverwriteAllScopes,
    CoexistFanOut,
    StealOldestInScope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BindingId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TargetParamId {
    pub owner_id: u64,
    pub param_index: u32,
    pub param_name: String,
}

impl TargetParamId {
    pub fn new(
        owner_id: u64,
        param_index: u32,
        name: impl Into<String>,
    ) -> Result<Self, MidiLearnError> {
        let param_name = name.into().trim().to_string();
        if param_name.is_empty() {
            return Err(MidiLearnError::EmptyIdentifier("目标参数名称".into()));
        }
        Ok(Self {
            owner_id,
            param_index,
            param_name,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativeEncoderMode {
    TwosComplement,
    SignBit64,
    SignBitInverted,
    BinaryOffset64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EncoderAccelerationCurve {
    Linear,
    Quadratic { gain: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelativeEncoderConfig {
    pub mode: RelativeEncoderMode,
    pub base_step: f64,
    pub acceleration: EncoderAccelerationCurve,
    pub fine_divisor: f64,
}

impl RelativeEncoderConfig {
    pub fn standard(mode: RelativeEncoderMode) -> Self {
        Self {
            mode,
            base_step: 1.0 / 127.0,
            acceleration: EncoderAccelerationCurve::Linear,
            fine_divisor: 8.0,
        }
    }

    pub fn validate(&self) -> Result<(), MidiLearnError> {
        if !self.base_step.is_finite() || self.base_step <= 0.0 || self.base_step > 1.0 {
            return Err(MidiLearnError::InvalidConfiguration(
                "编码器基础步进须位于 (0.0, 1.0]".into(),
            ));
        }
        if !self.fine_divisor.is_finite() || self.fine_divisor < 1.0 {
            return Err(MidiLearnError::InvalidConfiguration(
                "微调分频系数须大于等于 1.0".into(),
            ));
        }
        Ok(())
    }

    pub fn decode_signed_steps(&self, raw: u8) -> Result<i16, MidiLearnError> {
        if raw > MAX_7BIT {
            return Err(MidiLearnError::DataValueOutOfRange(
                u16::from(raw),
                u16::from(MAX_7BIT),
            ));
        }
        let s = match self.mode {
            RelativeEncoderMode::TwosComplement => match raw {
                0 | 64 => 0,
                1..=63 => i16::from(raw),
                _ => i16::from(raw) - 128,
            },
            RelativeEncoderMode::SignBit64 => match raw {
                0 | 64 => 0,
                1..=63 => i16::from(raw),
                _ => -(i16::from(raw - 64)),
            },
            RelativeEncoderMode::SignBitInverted => match raw {
                0 | 64 => 0,
                1..=63 => -(i16::from(raw)),
                _ => i16::from(raw - 64),
            },
            RelativeEncoderMode::BinaryOffset64 => i16::from(raw) - 64,
        };
        Ok(s)
    }

    pub fn compute_normalized_delta(&self, raw: u8, fine: bool) -> Result<f64, MidiLearnError> {
        let steps = self.decode_signed_steps(raw)?;
        if steps == 0 {
            return Ok(0.0);
        }
        let mag = f64::from(steps.unsigned_abs());
        let accel = match self.acceleration {
            EncoderAccelerationCurve::Linear => 1.0,
            EncoderAccelerationCurve::Quadratic { gain } => 1.0 + gain * (mag - 1.0),
        };
        let d = (if steps > 0 { 1.0 } else { -1.0 }) * mag * self.base_step * accel;
        Ok(if fine { d / self.fine_divisor } else { d })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ControlInputMode {
    Absolute,
    Relative(RelativeEncoderConfig),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueRangeMapping {
    pub min_out: f64,
    pub max_out: f64,
    pub inverted: bool,
}

impl Default for ValueRangeMapping {
    fn default() -> Self {
        Self {
            min_out: 0.0,
            max_out: 1.0,
            inverted: false,
        }
    }
}

impl ValueRangeMapping {
    pub fn map_normalized(&self, input_norm: f64) -> f64 {
        let c = input_norm.clamp(0.0, 1.0);
        let x = if self.inverted { 1.0 - c } else { c };
        let lo = self.min_out.clamp(0.0, 1.0);
        let hi = self.max_out.clamp(lo, 1.0);
        lo + x * (hi - lo)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeoverMode {
    Immediate,
    Pickup,
    ValueScaling,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TakeoverState {
    Latched,
    WaitingForPickup {
        last_hardware_norm: Option<f64>,
    },
    Scaling {
        anchor_hardware_norm: f64,
        anchor_param_norm: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakeoverConfig {
    pub mode: TakeoverMode,
    pub pickup_tolerance: f64,
    pub detach_threshold: f64,
    pub scale_lock_epsilon: f64,
}

impl Default for TakeoverConfig {
    fn default() -> Self {
        Self {
            mode: TakeoverMode::Pickup,
            pickup_tolerance: 0.015,
            detach_threshold: 0.02,
            scale_lock_epsilon: 0.008,
        }
    }
}

impl TakeoverConfig {
    pub fn validate(&self) -> Result<(), MidiLearnError> {
        let ok = |v: f64| v.is_finite() && v > 0.0 && v < 0.5;
        if !ok(self.pickup_tolerance) || !ok(self.detach_threshold) || !ok(self.scale_lock_epsilon)
        {
            return Err(MidiLearnError::InvalidConfiguration(
                "软接管阈值须位于 (0.0, 0.5)".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakeoverEvaluation {
    pub applied_value: Option<f64>,
    pub state_after: TakeoverState,
    pub engaged_this_step: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoftTakeoverMachine {
    pub config: TakeoverConfig,
    pub state: TakeoverState,
    pub last_applied_param_norm: Option<f64>,
}

impl SoftTakeoverMachine {
    pub fn new(config: TakeoverConfig) -> Result<Self, MidiLearnError> {
        config.validate()?;
        let state = if config.mode == TakeoverMode::Immediate {
            TakeoverState::Latched
        } else {
            TakeoverState::WaitingForPickup {
                last_hardware_norm: None,
            }
        };
        Ok(Self {
            config,
            state,
            last_applied_param_norm: None,
        })
    }

    fn out(&self, applied_value: Option<f64>, engaged_this_step: bool) -> TakeoverEvaluation {
        TakeoverEvaluation {
            applied_value,
            state_after: self.state,
            engaged_this_step,
        }
    }

    fn latch(&mut self, hw: f64, engaged: bool) -> TakeoverEvaluation {
        self.state = TakeoverState::Latched;
        self.last_applied_param_norm = Some(hw);
        self.out(Some(hw), engaged)
    }

    fn prev_hw(&self) -> Option<f64> {
        match self.state {
            TakeoverState::Latched => self.last_applied_param_norm,
            TakeoverState::WaitingForPickup { last_hardware_norm } => last_hardware_norm,
            TakeoverState::Scaling {
                anchor_hardware_norm,
                ..
            } => Some(anchor_hardware_norm),
        }
    }

    pub fn notify_external_param_change(&mut self, new_param_norm: f64) {
        let c = new_param_norm.clamp(0.0, 1.0);
        if self.config.mode != TakeoverMode::Immediate
            && self
                .last_applied_param_norm
                .is_none_or(|l| (l - c).abs() >= self.config.detach_threshold)
        {
            self.state = TakeoverState::WaitingForPickup {
                last_hardware_norm: self.prev_hw(),
            };
        }
        self.last_applied_param_norm = Some(c);
    }

    pub fn reset_unlatched(&mut self) {
        self.state = if self.config.mode == TakeoverMode::Immediate {
            TakeoverState::Latched
        } else {
            TakeoverState::WaitingForPickup {
                last_hardware_norm: None,
            }
        };
    }

    pub fn evaluate(&mut self, hardware_norm: f64, current_param_norm: f64) -> TakeoverEvaluation {
        let (hw, param) = (
            hardware_norm.clamp(0.0, 1.0),
            current_param_norm.clamp(0.0, 1.0),
        );
        let was_latched = self.state == TakeoverState::Latched;
        let dist = (hw - param).abs();
        if self.config.mode != TakeoverMode::Immediate
            && was_latched
            && self
                .last_applied_param_norm
                .is_some_and(|l| (l - param).abs() >= self.config.detach_threshold)
        {
            self.state = TakeoverState::WaitingForPickup {
                last_hardware_norm: self.last_applied_param_norm,
            };
        }
        if self.config.mode == TakeoverMode::Immediate || self.state == TakeoverState::Latched {
            return self.latch(hw, !was_latched);
        }
        if self.config.mode == TakeoverMode::Pickup {
            let crossed = self
                .prev_hw()
                .is_some_and(|p| (p - param) * (hw - param) <= 0.0 && (p - param).abs() > 0.0);
            if dist <= self.config.pickup_tolerance || crossed {
                return self.latch(hw, true);
            }
            self.state = TakeoverState::WaitingForPickup {
                last_hardware_norm: Some(hw),
            };
            self.last_applied_param_norm = Some(param);
            return self.out(None, false);
        }
        if dist <= self.config.scale_lock_epsilon {
            return self.latch(hw, true);
        }
        let TakeoverState::Scaling {
            anchor_hardware_norm: ah,
            anchor_param_norm: ap,
        } = self.state
        else {
            self.state = TakeoverState::Scaling {
                anchor_hardware_norm: hw,
                anchor_param_norm: param,
            };
            self.last_applied_param_norm = Some(param);
            return self.out(Some(param), false);
        };
        let scaled = if hw >= ah {
            if 1.0 - ah <= 1e-6 {
                1.0
            } else {
                ap + ((hw - ah) / (1.0 - ah)).clamp(0.0, 1.0) * (1.0 - ap)
            }
        } else if ah <= 1e-6 {
            0.0
        } else {
            ap - ((ah - hw) / ah).clamp(0.0, 1.0) * ap
        }
        .clamp(0.0, 1.0);
        if (scaled - hw).abs() <= self.config.scale_lock_epsilon || hw <= 1e-6 || hw >= 1.0 - 1e-6 {
            return self.latch(scaled, true);
        }
        self.last_applied_param_norm = Some(scaled);
        self.out(Some(scaled), false)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiBindingEntry {
    pub binding_id: BindingId,
    pub source_key: MidiSourceKey,
    pub scope: BindingScope,
    pub target: TargetParamId,
    pub input_mode: ControlInputMode,
    pub value_mapping: ValueRangeMapping,
    pub takeover: SoftTakeoverMachine,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BindingRegistrationRequest {
    pub source_key: MidiSourceKey,
    pub scope: BindingScope,
    pub target: TargetParamId,
    pub input_mode: ControlInputMode,
    pub value_mapping: ValueRangeMapping,
    pub takeover_config: TakeoverConfig,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictArbitrationOutcome {
    pub inserted_binding_id: BindingId,
    pub replaced_binding_ids: Vec<BindingId>,
    pub coexisting_binding_ids: Vec<BindingId>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RawMidiMessage {
    ControlChange {
        port_id: MidiPortId,
        channel: u8,
        controller: u8,
        value: u8,
        timestamp_ms: u64,
    },
    PitchBend {
        port_id: MidiPortId,
        channel: u8,
        lsb: u8,
        msb: u8,
        timestamp_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedMidiInput {
    pub port_id: MidiPortId,
    pub channel: u8,
    pub kind: MidiSourceKind,
    pub raw_value: u16,
    pub normalized: f64,
}

#[derive(Debug, Clone, Default)]
struct ChannelAssemblerState {
    nrpn_msb: Option<u8>,
    nrpn_lsb: Option<u8>,
    nrpn_data_msb: Option<u8>,
    cc14_msb_values: BTreeMap<u8, (u8, u64)>,
}

#[derive(Debug, Clone, Default)]
pub struct MidiMessageAssembler {
    pub registered_14bit_msbs: BTreeSet<u8>,
    pub nrpn_high_res_addresses: BTreeSet<(u8, u8)>,
    channel_states: BTreeMap<(MidiPortId, u8), ChannelAssemblerState>,
}

impl MidiMessageAssembler {
    fn mk(
        port: MidiPortId,
        ch: u8,
        kind: MidiSourceKind,
        raw: u16,
        max: u16,
    ) -> Option<NormalizedMidiInput> {
        Some(NormalizedMidiInput {
            port_id: port,
            channel: ch,
            kind,
            raw_value: raw,
            normalized: f64::from(raw) / f64::from(max),
        })
    }

    pub fn register_14bit_cc_msb(&mut self, msb: u8) -> Result<(), MidiLearnError> {
        MidiSourceKind::cc_14bit(msb, msb.saturating_add(32))?;
        self.registered_14bit_msbs.insert(msb);
        Ok(())
    }

    pub fn register_nrpn_high_res(&mut self, msb: u8, lsb: u8) -> Result<(), MidiLearnError> {
        MidiSourceKind::nrpn(msb, lsb, true)?;
        self.nrpn_high_res_addresses.insert((msb, lsb));
        Ok(())
    }

    pub fn ingest(
        &mut self,
        msg: RawMidiMessage,
    ) -> Result<Option<NormalizedMidiInput>, MidiLearnError> {
        match msg {
            RawMidiMessage::PitchBend {
                port_id,
                channel,
                lsb,
                msb,
                ..
            } => {
                MidiChannelFilter::exact(channel)?;
                if lsb > MAX_7BIT || msb > MAX_7BIT {
                    return Err(MidiLearnError::DataValueOutOfRange(
                        u16::from(msb.max(lsb)),
                        u16::from(MAX_7BIT),
                    ));
                }
                Ok(Self::mk(
                    port_id,
                    channel,
                    MidiSourceKind::PitchBend,
                    (u16::from(msb) << 7) | u16::from(lsb),
                    MAX_14BIT,
                ))
            }
            RawMidiMessage::ControlChange {
                port_id,
                channel,
                controller: cc,
                value: val,
                timestamp_ms: ts,
            } => {
                MidiChannelFilter::exact(channel)?;
                MidiSourceKind::cc_7bit(cc)?;
                if val > MAX_7BIT {
                    return Err(MidiLearnError::DataValueOutOfRange(
                        u16::from(val),
                        u16::from(MAX_7BIT),
                    ));
                }
                let emit = |kind, raw, max| Ok(Self::mk(port_id.clone(), channel, kind, raw, max));
                let st = self
                    .channel_states
                    .entry((port_id.clone(), channel))
                    .or_default();
                if cc == CC_NRPN_MSB || cc == CC_NRPN_LSB {
                    if cc == CC_NRPN_MSB {
                        st.nrpn_msb = Some(val);
                    } else {
                        st.nrpn_lsb = Some(val);
                    }
                    st.nrpn_data_msb = None;
                    return Ok(None);
                }
                if cc == CC_DATA_MSB
                    && let (Some(pm), Some(pl)) = (st.nrpn_msb, st.nrpn_lsb)
                {
                    if self.nrpn_high_res_addresses.contains(&(pm, pl)) {
                        st.nrpn_data_msb = Some(val);
                        return Ok(None);
                    }
                    let k = MidiSourceKind::Nrpn {
                        parameter_msb: pm,
                        parameter_lsb: pl,
                        high_resolution: false,
                    };
                    return emit(k, u16::from(val), u16::from(MAX_7BIT));
                }
                if cc == CC_DATA_LSB
                    && let (Some(pm), Some(pl), Some(dm)) =
                        (st.nrpn_msb, st.nrpn_lsb, st.nrpn_data_msb)
                {
                    let k = MidiSourceKind::Nrpn {
                        parameter_msb: pm,
                        parameter_lsb: pl,
                        high_resolution: true,
                    };
                    return emit(k, (u16::from(dm) << 7) | u16::from(val), MAX_14BIT);
                }
                if cc <= 31 && self.registered_14bit_msbs.contains(&cc) {
                    st.cc14_msb_values.insert(cc, (val, ts));
                    return Ok(None);
                }
                if (32..=63).contains(&cc) && self.registered_14bit_msbs.contains(&(cc - 32)) {
                    let msb_cc = cc - 32;
                    if let Some((mv, mt)) = st.cc14_msb_values.get(&msb_cc).copied()
                        && ts.saturating_sub(mt) <= 40
                    {
                        let k = MidiSourceKind::ControlChange14Bit {
                            msb_controller: msb_cc,
                            lsb_controller: cc,
                        };
                        return emit(k, (u16::from(mv) << 7) | u16::from(val), MAX_14BIT);
                    }
                }
                emit(
                    MidiSourceKind::ControlChange7Bit { controller: cc },
                    u16::from(val),
                    u16::from(MAX_7BIT),
                )
            }
        }
    }

    pub fn pitch_bend_center_normalized() -> f64 {
        f64::from(PB_CENTER) / f64::from(MAX_14BIT)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterDispatchEvent {
    pub binding_id: BindingId,
    pub target: TargetParamId,
    pub scope: BindingScope,
    pub next_value: Option<f64>,
    pub relative_delta: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum MidiLearnSessionState {
    #[default]
    Idle,
    Armed,
    Captured {
        target: TargetParamId,
        scope: BindingScope,
        captured_key: MidiSourceKey,
        inferred_relative_mode: Option<RelativeEncoderMode>,
    },
}

#[derive(Debug, Clone, Default)]
pub struct MidiLearnSession {
    pub state: MidiLearnSessionState,
    armed_target: Option<(TargetParamId, BindingScope, Option<MidiPortId>, u8)>,
    candidate: Option<(MidiSourceKey, u8)>,
    recent_values: Vec<u16>,
}

impl MidiLearnSession {
    pub fn arm(
        &mut self,
        target: TargetParamId,
        scope: BindingScope,
        restricted_port: Option<MidiPortId>,
        required_hits: u8,
    ) -> Result<(), MidiLearnError> {
        if required_hits == 0 {
            return Err(MidiLearnError::InvalidConfiguration(
                "MIDI 学习确认命中次数至少为 1".into(),
            ));
        }
        self.recent_values.clear();
        self.candidate = None;
        self.armed_target = Some((target, scope, restricted_port, required_hits));
        self.state = MidiLearnSessionState::Armed;
        Ok(())
    }

    pub fn cancel(&mut self) {
        self.recent_values.clear();
        self.armed_target = None;
        self.candidate = None;
        self.state = MidiLearnSessionState::Idle;
    }

    pub fn observe_input(&mut self, input: &NormalizedMidiInput) -> Result<bool, MidiLearnError> {
        let Some((target, scope, restricted_port, req_hits)) = self.armed_target.clone() else {
            return Ok(false);
        };
        if self.state != MidiLearnSessionState::Armed
            || restricted_port
                .as_ref()
                .is_some_and(|p| p != &input.port_id)
        {
            return Ok(false);
        }
        let key = MidiSourceKey::new(
            Some(input.port_id.clone()),
            MidiChannelFilter::exact(input.channel)?,
            input.kind,
        )?;
        let hits = match &self.candidate {
            Some((prev, h)) if prev == &key => h.saturating_add(1),
            _ => {
                self.recent_values.clear();
                1
            }
        };
        self.candidate = Some((key.clone(), hits));
        self.recent_values.push(input.raw_value);
        if hits >= req_hits {
            let inferred = self.infer_relative_mode(&key.kind);
            self.state = MidiLearnSessionState::Captured {
                target,
                scope,
                captured_key: key,
                inferred_relative_mode: inferred,
            };
            return Ok(true);
        }
        Ok(false)
    }

    fn infer_relative_mode(&self, kind: &MidiSourceKind) -> Option<RelativeEncoderMode> {
        let v = &self.recent_values;
        if !matches!(kind, MidiSourceKind::ControlChange7Bit { .. }) || v.len() < 3 {
            return None;
        }
        let has = |lo, hi| v.iter().any(|x| (lo..=hi).contains(x));
        let all = |a: (u16, u16), b: (u16, u16)| {
            v.iter()
                .all(|x| (a.0..=a.1).contains(x) || (b.0..=b.1).contains(x))
        };
        if all((1, 6), (122, 127)) && has(1, 6) && has(122, 127) {
            Some(RelativeEncoderMode::TwosComplement)
        } else if all((58, 63), (65, 70)) && has(58, 63) && has(65, 70) {
            Some(RelativeEncoderMode::BinaryOffset64)
        } else if all((1, 6), (65, 70)) && has(1, 6) && has(65, 70) {
            Some(RelativeEncoderMode::SignBit64)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableHealthAudit {
    pub total_bindings: usize,
    pub offline_port_bindings: usize,
    pub unlatched_takeover_bindings: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiLearnTableConfig {
    pub conflict_policy: ConflictPolicy,
    pub preemption_policy: ScopePreemptionPolicy,
    pub max_fanout_per_source: usize,
}

impl Default for MidiLearnTableConfig {
    fn default() -> Self {
        Self {
            conflict_policy: ConflictPolicy::OverwriteSameScope,
            preemption_policy: ScopePreemptionPolicy::HighestScopeWins,
            max_fanout_per_source: 8,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MidiLearnBindingTable {
    pub config: MidiLearnTableConfig,
    ports: BTreeMap<MidiPortId, MidiPortDescriptor>,
    bindings: BTreeMap<BindingId, MidiBindingEntry>,
    next_binding_id: u64,
    pub assembler: MidiMessageAssembler,
    pub learn_session: MidiLearnSession,
}

impl MidiLearnBindingTable {
    pub fn new(config: MidiLearnTableConfig) -> Result<Self, MidiLearnError> {
        if config.max_fanout_per_source == 0 {
            return Err(MidiLearnError::InvalidConfiguration(
                "单源最大扇出绑定数至少为 1".into(),
            ));
        }
        Ok(Self {
            config,
            ports: BTreeMap::new(),
            bindings: BTreeMap::new(),
            next_binding_id: 1,
            assembler: MidiMessageAssembler::default(),
            learn_session: MidiLearnSession::default(),
        })
    }

    pub fn register_port(&mut self, desc: MidiPortDescriptor) -> Result<(), MidiLearnError> {
        if self.ports.contains_key(&desc.port_id) {
            return Err(MidiLearnError::InvalidConfiguration(format!(
                "控制器端口“{}”已存在",
                desc.port_id.0
            )));
        }
        self.ports.insert(desc.port_id.clone(), desc);
        Ok(())
    }

    pub fn set_port_online(
        &mut self,
        port_id: &MidiPortId,
        online: bool,
    ) -> Result<(), MidiLearnError> {
        let port = self
            .ports
            .get_mut(port_id)
            .ok_or_else(|| MidiLearnError::UnknownPort(port_id.0.clone()))?;
        port.online = online;
        if !online {
            for e in self
                .bindings
                .values_mut()
                .filter(|e| e.source_key.port_id.as_ref() == Some(port_id))
            {
                e.takeover.reset_unlatched();
            }
        }
        Ok(())
    }

    pub fn remap_port(
        &mut self,
        old_id: &MidiPortId,
        new_id: &MidiPortId,
    ) -> Result<usize, MidiLearnError> {
        if !self.ports.contains_key(new_id) {
            return Err(MidiLearnError::UnknownPort(new_id.0.clone()));
        }
        let mut count = 0usize;
        for e in self
            .bindings
            .values_mut()
            .filter(|e| e.source_key.port_id.as_ref() == Some(old_id))
        {
            e.source_key.port_id = Some(new_id.clone());
            e.takeover.reset_unlatched();
            count += 1;
        }
        Ok(count)
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn register_binding(
        &mut self,
        req: BindingRegistrationRequest,
    ) -> Result<ConflictArbitrationOutcome, MidiLearnError> {
        req.takeover_config.validate()?;
        if let ControlInputMode::Relative(rc) = req.input_mode {
            rc.validate()?;
            if !matches!(
                req.source_key.kind,
                MidiSourceKind::ControlChange7Bit { .. }
            ) {
                return Err(MidiLearnError::InvalidConfiguration(
                    "相对编码器仅支持 7 位 CC 控制源".into(),
                ));
            }
        }
        if let Some(ref pid) = req.source_key.port_id {
            let p = self
                .ports
                .get(pid)
                .ok_or_else(|| MidiLearnError::UnknownPort(pid.0.clone()))?;
            if matches!(
                req.source_key.kind,
                MidiSourceKind::ControlChange14Bit { .. }
            ) && !p.supports_14bit_cc
            {
                return Err(MidiLearnError::UnsupportedPortCapability(
                    pid.0.clone(),
                    "14 位高精度 CC".into(),
                ));
            }
            if matches!(req.source_key.kind, MidiSourceKind::Nrpn { .. }) && !p.supports_nrpn {
                return Err(MidiLearnError::UnsupportedPortCapability(
                    pid.0.clone(),
                    "NRPN 非注册参数".into(),
                ));
            }
        }

        let (mut same, mut other, mut cross) = (Vec::new(), Vec::new(), Vec::new());
        for (&id, e) in &self.bindings {
            if !e.source_key.overlaps_source(&req.source_key) {
                continue;
            }
            if e.source_key
                .kind
                .has_cross_resolution_collision(&req.source_key.kind)
            {
                cross.push(id);
            } else if e.scope == req.scope {
                same.push(id);
            } else {
                other.push(id);
            }
        }
        if !cross.is_empty() {
            return Err(MidiLearnError::CrossResolutionConflict(cross));
        }

        let (mut replaced, mut coexisting) = (Vec::new(), Vec::new());
        match self.config.conflict_policy {
            ConflictPolicy::RejectOnConflict => {
                same.extend(other);
                if !same.is_empty() {
                    return Err(MidiLearnError::BindingConflict(same));
                }
            }
            ConflictPolicy::OverwriteSameScope => {
                for id in same {
                    self.bindings.remove(&id);
                    replaced.push(id);
                }
                coexisting = other;
            }
            ConflictPolicy::OverwriteAllScopes => {
                for id in same.into_iter().chain(other) {
                    self.bindings.remove(&id);
                    replaced.push(id);
                }
            }
            ConflictPolicy::CoexistFanOut => {
                let total = same.len() + other.len();
                if total >= self.config.max_fanout_per_source {
                    return Err(MidiLearnError::FanoutLimitExceeded(
                        self.config.max_fanout_per_source,
                        total,
                    ));
                }
                coexisting = same.into_iter().chain(other).collect();
            }
            ConflictPolicy::StealOldestInScope => {
                if same.len() >= self.config.max_fanout_per_source
                    && let Some(&v) = same.iter().min()
                {
                    self.bindings.remove(&v);
                    replaced.push(v);
                }
                coexisting = same
                    .into_iter()
                    .filter(|id| !replaced.contains(id))
                    .chain(other)
                    .collect();
            }
        }

        match req.source_key.kind {
            MidiSourceKind::ControlChange14Bit { msb_controller, .. } => {
                self.assembler.register_14bit_cc_msb(msb_controller)?
            }
            MidiSourceKind::Nrpn {
                parameter_msb,
                parameter_lsb,
                high_resolution: true,
            } => self
                .assembler
                .register_nrpn_high_res(parameter_msb, parameter_lsb)?,
            _ => {}
        }

        let id = BindingId(self.next_binding_id);
        self.next_binding_id = self.next_binding_id.saturating_add(1);
        self.bindings.insert(
            id,
            MidiBindingEntry {
                binding_id: id,
                source_key: req.source_key,
                scope: req.scope,
                target: req.target,
                input_mode: req.input_mode,
                value_mapping: req.value_mapping,
                takeover: SoftTakeoverMachine::new(req.takeover_config)?,
                label: req.label,
            },
        );
        Ok(ConflictArbitrationOutcome {
            inserted_binding_id: id,
            replaced_binding_ids: replaced,
            coexisting_binding_ids: coexisting,
        })
    }

    pub fn commit_learn_session(
        &mut self,
        input_mode: ControlInputMode,
        value_mapping: ValueRangeMapping,
        takeover_config: TakeoverConfig,
        label: impl Into<String>,
    ) -> Result<ConflictArbitrationOutcome, MidiLearnError> {
        let MidiLearnSessionState::Captured {
            target,
            scope,
            captured_key,
            ..
        } = self.learn_session.state.clone()
        else {
            return Err(MidiLearnError::InvalidConfiguration(
                "当前 MIDI 学习会话尚未捕获稳定输入源".into(),
            ));
        };
        let out = self.register_binding(BindingRegistrationRequest {
            source_key: captured_key,
            scope,
            target,
            input_mode,
            value_mapping,
            takeover_config,
            label: label.into(),
        })?;
        self.learn_session.cancel();
        Ok(out)
    }

    pub fn process_raw_message<F>(
        &mut self,
        msg: RawMidiMessage,
        focus: &ScopeFocusContext,
        fine: bool,
        read_param: F,
    ) -> Result<Vec<ParameterDispatchEvent>, MidiLearnError>
    where
        F: Fn(&TargetParamId) -> f64,
    {
        match self.assembler.ingest(msg)? {
            Some(input) => self.dispatch_normalized_input(&input, focus, fine, read_param),
            None => Ok(Vec::new()),
        }
    }

    pub fn dispatch_normalized_input<F>(
        &mut self,
        input: &NormalizedMidiInput,
        focus: &ScopeFocusContext,
        fine: bool,
        read_param: F,
    ) -> Result<Vec<ParameterDispatchEvent>, MidiLearnError>
    where
        F: Fn(&TargetParamId) -> f64,
    {
        if self.ports.get(&input.port_id).is_some_and(|p| !p.online) {
            return Ok(Vec::new());
        }
        if self.learn_session.state == MidiLearnSessionState::Armed {
            self.learn_session.observe_input(input)?;
            return Ok(Vec::new());
        }
        let mut events = Vec::new();
        for id in self.select_active_bindings(input, focus) {
            let Some(e) = self.bindings.get_mut(&id) else {
                continue;
            };
            let prev = read_param(&e.target).clamp(0.0, 1.0);
            let (next_value, relative_delta) = match e.input_mode {
                ControlInputMode::Absolute => (
                    e.takeover
                        .evaluate(e.value_mapping.map_normalized(input.normalized), prev)
                        .applied_value,
                    None,
                ),
                ControlInputMode::Relative(rc) => {
                    let raw = u8::try_from(input.raw_value).map_err(|_| {
                        MidiLearnError::DataValueOutOfRange(input.raw_value, u16::from(MAX_7BIT))
                    })?;
                    let delta = rc.compute_normalized_delta(raw, fine)?;
                    let next =
                        (prev + delta).clamp(e.value_mapping.min_out, e.value_mapping.max_out);
                    e.takeover.last_applied_param_norm = Some(next);
                    e.takeover.state = TakeoverState::Latched;
                    ((delta.abs() > 0.0).then_some(next), Some(delta))
                }
            };
            events.push(ParameterDispatchEvent {
                binding_id: e.binding_id,
                target: e.target.clone(),
                scope: e.scope,
                next_value,
                relative_delta,
            });
        }
        Ok(events)
    }

    fn select_active_bindings(
        &self,
        input: &NormalizedMidiInput,
        focus: &ScopeFocusContext,
    ) -> Vec<BindingId> {
        let cands: Vec<_> = self
            .bindings
            .iter()
            .filter(|(_, e)| {
                e.source_key
                    .matches_incoming(&input.port_id, input.channel, &input.kind)
                    && e.scope.is_active(focus)
            })
            .map(|(&id, e)| (e.scope.priority_rank(), e.source_key.specificity_rank(), id))
            .collect();
        match self.config.preemption_policy {
            ScopePreemptionPolicy::HighestScopeWins => {
                let best = cands.iter().map(|c| (c.0, c.1)).max();
                cands
                    .into_iter()
                    .filter(|c| Some((c.0, c.1)) == best)
                    .map(|c| c.2)
                    .collect()
            }
            ScopePreemptionPolicy::StackAllActiveScopes => cands.into_iter().map(|c| c.2).collect(),
        }
    }

    pub fn audit_health(&self) -> TableHealthAudit {
        let offline_port_bindings = self
            .bindings
            .values()
            .filter(|e| {
                e.source_key
                    .port_id
                    .as_ref()
                    .and_then(|p| self.ports.get(p))
                    .is_some_and(|p| !p.online)
            })
            .count();
        let unlatched_takeover_bindings = self
            .bindings
            .values()
            .filter(|e| e.takeover.state != TakeoverState::Latched)
            .count();
        TableHealthAudit {
            total_bindings: self.bindings.len(),
            offline_port_bindings,
            unlatched_takeover_bindings,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiLearnError {
    EmptyIdentifier(String),
    ChannelOutOfRange(u8),
    ControllerOutOfRange(u8),
    Invalid14BitCcPair(u8, u8, String),
    NrpnAddressOutOfRange(u8, u8),
    DataValueOutOfRange(u16, u16),
    InvalidConfiguration(String),
    UnknownPort(String),
    UnsupportedPortCapability(String, String),
    BindingConflict(Vec<BindingId>),
    CrossResolutionConflict(Vec<BindingId>),
    FanoutLimitExceeded(usize, usize),
}

impl fmt::Display for MidiLearnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(k) => write!(f, "字段“{}”不能为空白字符串", k),
            Self::ChannelOutOfRange(c) => write!(f, "MIDI 通道 {} 超出有效范围 0..=15", c),
            Self::ControllerOutOfRange(c) => {
                write!(f, "MIDI 控制器编号 {} 超出有效范围 0..=127", c)
            }
            Self::Invalid14BitCcPair(m, l, r) => {
                write!(f, "14 位 CC 组合 ({}, {}) 无效：{}", m, l, r)
            }
            Self::NrpnAddressOutOfRange(m, l) => {
                write!(f, "NRPN 参数地址 ({}, {}) 超出 0..=127", m, l)
            }
            Self::DataValueOutOfRange(v, m) => write!(f, "MIDI 数值 {} 超出允许上限 {}", v, m),
            Self::InvalidConfiguration(d) => write!(f, "MIDI 学习配置无效：{}", d),
            Self::UnknownPort(p) => write!(f, "未找到已注册的控制器端口“{}”", p),
            Self::UnsupportedPortCapability(p, c) => {
                write!(f, "控制器端口“{}”不支持能力：{}", p, c)
            }
            Self::BindingConflict(v) => write!(f, "源地址绑定冲突，与 {} 条既有绑定重叠", v.len()),
            Self::CrossResolutionConflict(v) => {
                write!(f, "跨分辨率源地址冲突，涉及 {} 条既有绑定", v.len())
            }
            Self::FanoutLimitExceeded(m, c) => {
                write!(f, "同源扇出绑定数量已达上限（当前 {}，上限 {}）", c, m)
            }
        }
    }
}

impl std::error::Error for MidiLearnError {}

#[cfg(test)]
mod tests;
