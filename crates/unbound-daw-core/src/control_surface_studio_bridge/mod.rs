use std::collections::BTreeMap;

use crate::control_surface_model::{
    BankWindow, BindingConflict, BindingTarget, CONTROL_SURFACE_EXTENSION_KEY, ConflictResolution,
    ControlSurfaceError, ControlSurfaceState, MappingSource, ParameterBinding, ResponseCurve,
    SurfaceLayout, TakeoverMode, apply_conflict_resolution, load_control_surface_from_project,
    save_control_surface_to_project,
};
use crate::id::TrackId;
use crate::mcu_osc_protocol::{
    MCU_CHANNEL_COUNT, MCU_LCD_CHANNEL_WIDTH, MCU_LCD_COLUMNS, McuFaderMessage, McuFaderTarget,
    McuLcdWrite, McuMessage, McuProtocolError, OscArg, OscMessage, OscPacket, OscProtocolError,
    decode_mcu_stream, decode_osc_packet, encode_mcu_message, encode_osc_packet,
    normalized_f64_to_fader_14bit, osc_address_matches, sanitize_lcd_ascii,
};
use crate::model::Project;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlSurfaceLoadStatus {
    Loaded,
    MissingUsingDefault,
    CorruptedFallback(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutedBindingValue {
    pub binding_id: String,
    pub target: BindingTarget,
    pub takeover: TakeoverMode,
    pub mapped_value: f64,
}

#[must_use]
pub fn showcase_control_surface_state() -> ControlSurfaceState {
    let mut bindings = BTreeMap::new();
    let entries = [
        ParameterBinding {
            id: "bind_strip_0_vol".to_owned(),
            source: MappingSource::PitchBend14 { channel: 0 },
            target: BindingTarget::BankStripVolume { strip_index: 0 },
            curve: ResponseCurve::Log,
            takeover: TakeoverMode::PickUp,
            min_value: 0.0,
            max_value: 1.0,
            inverted: false,
            enabled: true,
        },
        ParameterBinding {
            id: "bind_strip_1_vol".to_owned(),
            source: MappingSource::PitchBend14 { channel: 1 },
            target: BindingTarget::BankStripVolume { strip_index: 1 },
            curve: ResponseCurve::Log,
            takeover: TakeoverMode::ValueScaling,
            min_value: 0.0,
            max_value: 1.0,
            inverted: false,
            enabled: true,
        },
        ParameterBinding {
            id: "bind_filter_cutoff".to_owned(),
            source: MappingSource::MidiCc14 {
                channel: 0,
                msb_cc: 1,
                lsb_cc: 33,
            },
            target: BindingTarget::PluginParameter {
                track_id: TrackId::new(1),
                slot_index: 0,
                param_index: 0,
            },
            curve: ResponseCurve::Exp,
            takeover: TakeoverMode::PickUp,
            min_value: 0.0,
            max_value: 1.0,
            inverted: false,
            enabled: true,
        },
        ParameterBinding {
            id: "bind_send_reverb".to_owned(),
            source: MappingSource::MidiNrpn14 {
                channel: 0,
                parameter: 1024,
            },
            target: BindingTarget::TrackSendLevel {
                track_id: TrackId::new(1),
                send_index: 0,
            },
            curve: ResponseCurve::SCurve,
            takeover: TakeoverMode::ValueScaling,
            min_value: 0.0,
            max_value: 1.0,
            inverted: false,
            enabled: true,
        },
        ParameterBinding {
            id: "bind_osc_master".to_owned(),
            source: MappingSource::OscAddress {
                address: "/mixer/master/volume".to_owned(),
                arg_index: 0,
            },
            target: BindingTarget::MasterVolume,
            curve: ResponseCurve::Linear,
            takeover: TakeoverMode::Jump,
            min_value: 0.0,
            max_value: 1.0,
            inverted: false,
            enabled: true,
        },
        ParameterBinding {
            id: "bind_osc_strip_pan".to_owned(),
            source: MappingSource::OscAddress {
                address: "/mixer/strip/?/pan".to_owned(),
                arg_index: 0,
            },
            target: BindingTarget::BankStripPan { strip_index: 0 },
            curve: ResponseCurve::Linear,
            takeover: TakeoverMode::RelativeTwosComp,
            min_value: 0.0,
            max_value: 1.0,
            inverted: false,
            enabled: true,
        },
    ];
    for binding in entries {
        bindings.insert(binding.id.clone(), binding);
    }
    ControlSurfaceState {
        preset_name: "默认八通道电动推子控台".to_owned(),
        layout: SurfaceLayout::mcu_8_channel(),
        bank: BankWindow::standard_8ch(),
        bindings,
    }
}

pub fn store_project_control_surface_optional(
    project: &mut Project,
    state: Option<&ControlSurfaceState>,
) -> Result<(), ControlSurfaceError> {
    match state {
        Some(surface_state) => save_control_surface_to_project(project, surface_state),
        None => {
            project.extra_fields.remove(CONTROL_SURFACE_EXTENSION_KEY);
            Ok(())
        }
    }
}

#[must_use]
pub fn load_project_control_surface_or_fallback(
    project: &Project,
) -> (ControlSurfaceState, ControlSurfaceLoadStatus) {
    match load_control_surface_from_project(project) {
        Ok(Some(state)) => (state, ControlSurfaceLoadStatus::Loaded),
        Ok(None) => (
            showcase_control_surface_state(),
            ControlSurfaceLoadStatus::MissingUsingDefault,
        ),
        Err(err) => (
            showcase_control_surface_state(),
            ControlSurfaceLoadStatus::CorruptedFallback(err.to_string()),
        ),
    }
}

pub fn decode_inbound_mcu_bytes(bytes: &[u8]) -> Result<Vec<McuMessage>, McuProtocolError> {
    decode_mcu_stream(bytes)
}

pub fn encode_outbound_mcu_fader(
    channel: u8,
    normalized: f64,
) -> Result<Vec<u8>, McuProtocolError> {
    let target = if usize::from(channel) < MCU_CHANNEL_COUNT {
        McuFaderTarget::Channel(channel)
    } else {
        McuFaderTarget::Master
    };
    let value_14bit = normalized_f64_to_fader_14bit(normalized)?;
    let msg = McuFaderMessage::new(target, value_14bit)?;
    encode_mcu_message(&McuMessage::Fader(msg))
}

pub fn encode_outbound_mcu_lcd_lines(
    track_names: &[&str],
    value_labels: &[&str],
) -> Result<Vec<u8>, McuProtocolError> {
    let mut row0 = String::with_capacity(MCU_LCD_COLUMNS);
    let mut row1 = String::with_capacity(MCU_LCD_COLUMNS);
    for idx in 0..MCU_CHANNEL_COUNT {
        let name = track_names.get(idx).copied().unwrap_or("");
        let val = value_labels.get(idx).copied().unwrap_or("");
        let name_ascii =
            String::from_utf8(sanitize_lcd_ascii(name, MCU_LCD_CHANNEL_WIDTH)).unwrap_or_default();
        let val_ascii =
            String::from_utf8(sanitize_lcd_ascii(val, MCU_LCD_CHANNEL_WIDTH)).unwrap_or_default();
        row0.push_str(&name_ascii);
        row1.push_str(&val_ascii);
    }
    let mut full = String::with_capacity(MCU_LCD_COLUMNS * 2);
    full.push_str(&row0);
    full.push_str(&row1);
    let write = McuLcdWrite::new(0, &full)?;
    encode_mcu_message(&McuMessage::LcdWrite(write))
}

pub fn decode_inbound_osc_datagram(bytes: &[u8]) -> Result<OscPacket, OscProtocolError> {
    decode_osc_packet(bytes)
}

pub fn encode_outbound_osc_param(address: &str, value: f32) -> Result<Vec<u8>, OscProtocolError> {
    let finite = if value.is_finite() { value } else { 0.0 };
    let msg = OscMessage::new(address, vec![OscArg::Float32(finite)]);
    encode_osc_packet(&OscPacket::Message(msg))
}

fn extract_osc_normalized_arg(args: &[OscArg], arg_index: u8) -> Option<f64> {
    let arg = args.get(usize::from(arg_index))?;
    match arg {
        OscArg::Float32(v) if v.is_finite() => Some(f64::from(*v).clamp(0.0, 1.0)),
        OscArg::Int32(v) => Some((f64::from(*v) / 127.0).clamp(0.0, 1.0)),
        OscArg::True => Some(1.0),
        OscArg::False => Some(0.0),
        _ => None,
    }
}

#[must_use]
pub fn evaluate_binding_value(binding: &ParameterBinding, normalized_input: f64) -> f64 {
    let clamped = if normalized_input.is_finite() {
        normalized_input.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let shaped = binding.curve.evaluate(clamped);
    let oriented = if binding.inverted {
        1.0 - shaped
    } else {
        shaped
    };
    let lo = binding.min_value.min(binding.max_value);
    let hi = binding.min_value.max(binding.max_value);
    (lo + (hi - lo) * oriented).clamp(lo, hi)
}

#[must_use]
pub fn route_osc_message_to_bindings(
    state: &ControlSurfaceState,
    msg: &OscMessage,
) -> Vec<RoutedBindingValue> {
    let mut routed = Vec::new();
    for binding in state.bindings.values() {
        if !binding.enabled {
            continue;
        }
        if let MappingSource::OscAddress { address, arg_index } = &binding.source {
            let matched = osc_address_matches(address, &msg.address).unwrap_or(false);
            if matched && let Some(norm) = extract_osc_normalized_arg(&msg.args, *arg_index) {
                routed.push(RoutedBindingValue {
                    binding_id: binding.id.clone(),
                    target: binding.target.clone(),
                    takeover: binding.takeover,
                    mapped_value: evaluate_binding_value(binding, norm),
                });
            }
        }
    }
    routed
}

#[must_use]
pub fn detect_state_conflicts(state: &ControlSurfaceState) -> Vec<BindingConflict> {
    state.detect_conflicts()
}

pub fn resolve_state_conflict(
    state: &mut ControlSurfaceState,
    resolution: &ConflictResolution,
) -> Result<(), ControlSurfaceError> {
    apply_conflict_resolution(&mut state.bindings, resolution)
}
