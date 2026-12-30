use std::collections::BTreeMap;

use crate::hardware_surface_protocol::calibration::{MCU_FADER_MAX_RAW, raw_to_normalized};
use crate::hardware_surface_protocol::types::{
    FaderCalibrationCurve, SurfaceControlTarget, SurfaceInboundEvent, SurfaceOutboundFrame,
    SurfaceProtocolError,
};

pub const HUI_SYSEX_PREFIX: [u8; 5] = [0xF0, 0x00, 0x00, 0x66, 0x05];
pub const HUI_PING_FRAME: [u8; 3] = [0x90, 0x00, 0x7F];
pub const HUI_PING_ACK_FRAME: [u8; 3] = [0x90, 0x00, 0x00];
pub const HUI_MAX_STRIPS: u8 = 8;

#[derive(Debug, Clone, Default)]
pub struct HuiDecoderState {
    pending_fader_msb: [Option<u8>; 8],
    active_zone: Option<u8>,
}

pub fn encode_hui_ping() -> SurfaceOutboundFrame {
    SurfaceOutboundFrame::MidiShort(HUI_PING_FRAME)
}

pub fn encode_hui_handshake_ack() -> SurfaceOutboundFrame {
    let mut sysex = Vec::with_capacity(HUI_SYSEX_PREFIX.len() + 2);
    sysex.extend_from_slice(&HUI_SYSEX_PREFIX);
    sysex.push(0x00);
    sysex.push(0xF7);
    SurfaceOutboundFrame::MidiSysEx(sysex)
}

pub fn encode_hui_fader_9bit(
    strip_index: u8,
    raw_14bit: u16,
) -> Result<Vec<SurfaceOutboundFrame>, SurfaceProtocolError> {
    if strip_index >= HUI_MAX_STRIPS || raw_14bit > MCU_FADER_MAX_RAW {
        return Err(SurfaceProtocolError::CalibrationOutOfRange);
    }
    let msb = ((raw_14bit >> 7) & 0x7F) as u8;
    let lsb = (raw_14bit & 0x7F) as u8;
    Ok(vec![
        SurfaceOutboundFrame::MidiShort([0xB0, strip_index, msb]),
        SurfaceOutboundFrame::MidiShort([0xB0, 0x20 + strip_index, lsb]),
    ])
}

pub fn encode_hui_led(target: SurfaceControlTarget, active: bool) -> Vec<SurfaceOutboundFrame> {
    let Some((zone, port)) = target_to_hui_zone_port(target) else {
        return Vec::new();
    };
    let port_val = if active { 0x40 | port } else { port };
    vec![
        SurfaceOutboundFrame::MidiShort([0xB0, 0x0F, zone]),
        SurfaceOutboundFrame::MidiShort([0xB0, 0x2F, port_val]),
    ]
}

fn target_to_hui_zone_port(target: SurfaceControlTarget) -> Option<(u8, u8)> {
    match target {
        SurfaceControlTarget::TrackRecArmLed { strip_index } if strip_index < HUI_MAX_STRIPS => {
            Some((strip_index, 0x07))
        }
        SurfaceControlTarget::TrackSoloLed { strip_index } if strip_index < HUI_MAX_STRIPS => {
            Some((strip_index, 0x03))
        }
        SurfaceControlTarget::TrackMuteLed { strip_index } if strip_index < HUI_MAX_STRIPS => {
            Some((strip_index, 0x02))
        }
        SurfaceControlTarget::TrackSelectLed { strip_index } if strip_index < HUI_MAX_STRIPS => {
            Some((strip_index, 0x01))
        }
        SurfaceControlTarget::TransportStop => Some((0x0E, 0x03)),
        SurfaceControlTarget::TransportPlay => Some((0x0E, 0x04)),
        SurfaceControlTarget::TransportRecord => Some((0x0E, 0x05)),
        SurfaceControlTarget::TransportCycle => Some((0x0E, 0x06)),
        SurfaceControlTarget::BankShiftLeft => Some((0x0A, 0x00)),
        SurfaceControlTarget::BankShiftRight => Some((0x0A, 0x02)),
        _ => None,
    }
}

fn hui_zone_port_to_target(
    zone: u8,
    port: u8,
) -> Result<SurfaceControlTarget, SurfaceProtocolError> {
    if zone < HUI_MAX_STRIPS {
        return match port {
            0x01 => Ok(SurfaceControlTarget::TrackSelectLed { strip_index: zone }),
            0x02 => Ok(SurfaceControlTarget::TrackMuteLed { strip_index: zone }),
            0x03 => Ok(SurfaceControlTarget::TrackSoloLed { strip_index: zone }),
            0x07 => Ok(SurfaceControlTarget::TrackRecArmLed { strip_index: zone }),
            _ => Err(SurfaceProtocolError::UnsupportedHuiZone { zone, port }),
        };
    }
    match (zone, port) {
        (0x0E, 0x03) => Ok(SurfaceControlTarget::TransportStop),
        (0x0E, 0x04) => Ok(SurfaceControlTarget::TransportPlay),
        (0x0E, 0x05) => Ok(SurfaceControlTarget::TransportRecord),
        (0x0E, 0x06) => Ok(SurfaceControlTarget::TransportCycle),
        (0x0A, 0x00) => Ok(SurfaceControlTarget::BankShiftLeft),
        (0x0A, 0x02) => Ok(SurfaceControlTarget::BankShiftRight),
        _ => Err(SurfaceProtocolError::UnsupportedHuiZone { zone, port }),
    }
}

pub fn decode_hui_midi_bytes(
    state: &mut HuiDecoderState,
    bytes: &[u8],
    now_ms: u64,
    calibrations: &BTreeMap<u8, FaderCalibrationCurve>,
) -> Result<Vec<SurfaceInboundEvent>, SurfaceProtocolError> {
    let default_curve = FaderCalibrationCurve::default();
    let mut events = Vec::new();
    let mut idx = 0usize;
    while idx < bytes.len() {
        let status = bytes[idx];
        if status == 0xF0 {
            let rel_end = bytes[idx + 1..].iter().position(|&b| b == 0xF7);
            let Some(offset) = rel_end else {
                return Err(SurfaceProtocolError::TruncatedSysEx);
            };
            let end = idx + offset + 2;
            let frame = &bytes[idx..end];
            if frame.starts_with(&HUI_SYSEX_PREFIX) {
                events.push(SurfaceInboundEvent::HuiPingAck {
                    timestamp_ms: now_ms,
                });
            }
            idx = end;
            continue;
        }
        if status == 0x90 {
            if idx + 2 >= bytes.len() {
                return Err(SurfaceProtocolError::MalformedMidiFrame);
            }
            let note = bytes[idx + 1];
            let vel = bytes[idx + 2];
            if note == 0x00 && (vel == 0x00 || vel == 0x7F) {
                events.push(SurfaceInboundEvent::HuiPingAck {
                    timestamp_ms: now_ms,
                });
            }
            idx += 3;
            continue;
        }
        if status == 0xB0 {
            if idx + 2 >= bytes.len() {
                return Err(SurfaceProtocolError::MalformedMidiFrame);
            }
            let cc = bytes[idx + 1];
            let val = bytes[idx + 2];
            if cc > 0x7F || val > 0x7F {
                return Err(SurfaceProtocolError::MalformedMidiFrame);
            }
            if cc < HUI_MAX_STRIPS {
                state.pending_fader_msb[usize::from(cc)] = Some(val);
            } else if (0x20..0x20 + HUI_MAX_STRIPS).contains(&cc) {
                let strip = cc - 0x20;
                let msb = state.pending_fader_msb[usize::from(strip)].unwrap_or(0);
                let raw_14bit = (u16::from(msb) << 7) | u16::from(val);
                let curve = calibrations.get(&strip).unwrap_or(&default_curve);
                let normalized = raw_to_normalized(curve, raw_14bit)?;
                events.push(SurfaceInboundEvent::FaderMoved {
                    strip_index: strip,
                    raw_14bit,
                    normalized,
                });
            } else if cc == 0x0F {
                state.active_zone = Some(val);
            } else if cc == 0x2F {
                let Some(zone) = state.active_zone else {
                    return Err(SurfaceProtocolError::UnsupportedHuiZone {
                        zone: 0xFF,
                        port: val & 0x0F,
                    });
                };
                let port = val & 0x0F;
                let pressed = (val & 0x40) != 0;
                if zone < HUI_MAX_STRIPS && port == 0x00 {
                    events.push(SurfaceInboundEvent::FaderTouched {
                        strip_index: zone,
                        touched: pressed,
                    });
                } else {
                    let target = hui_zone_port_to_target(zone, port)?;
                    events.push(SurfaceInboundEvent::ButtonPressed { target, pressed });
                }
            } else {
                return Err(SurfaceProtocolError::MalformedMidiFrame);
            }
            idx += 3;
            continue;
        }
        return Err(SurfaceProtocolError::MalformedMidiFrame);
    }
    Ok(events)
}
