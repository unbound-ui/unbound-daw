use std::collections::BTreeMap;

use crate::hardware_surface_protocol::calibration::{MCU_FADER_MAX_RAW, raw_to_normalized};
use crate::hardware_surface_protocol::types::{
    FaderCalibrationCurve, SurfaceControlTarget, SurfaceInboundEvent, SurfaceOutboundFrame,
    SurfaceProtocolError,
};

pub const MCU_SYSEX_HEADER: [u8; 6] = [0xF0, 0x00, 0x00, 0x66, 0x14, 0x12];
pub const MCU_SCRIBBLE_LEN: usize = 56;
pub const MCU_STRIP_CHARS: usize = 7;
pub const MCU_MAX_STRIPS: u8 = 8;

pub fn encode_pitch_bend_fader(
    strip_index: u8,
    raw_14bit: u16,
) -> Result<SurfaceOutboundFrame, SurfaceProtocolError> {
    if strip_index > MCU_MAX_STRIPS || raw_14bit > MCU_FADER_MAX_RAW {
        return Err(SurfaceProtocolError::CalibrationOutOfRange);
    }
    let status = 0xE0 | strip_index;
    let lsb = (raw_14bit & 0x7F) as u8;
    let msb = ((raw_14bit >> 7) & 0x7F) as u8;
    Ok(SurfaceOutboundFrame::MidiShort([status, lsb, msb]))
}

pub fn encode_led_note(target: SurfaceControlTarget, active: bool) -> Option<SurfaceOutboundFrame> {
    let note = match target {
        SurfaceControlTarget::TrackRecArmLed { strip_index } if strip_index < MCU_MAX_STRIPS => {
            strip_index
        }
        SurfaceControlTarget::TrackSoloLed { strip_index } if strip_index < MCU_MAX_STRIPS => {
            0x08 + strip_index
        }
        SurfaceControlTarget::TrackMuteLed { strip_index } if strip_index < MCU_MAX_STRIPS => {
            0x10 + strip_index
        }
        SurfaceControlTarget::TrackSelectLed { strip_index } if strip_index < MCU_MAX_STRIPS => {
            0x18 + strip_index
        }
        SurfaceControlTarget::BankShiftLeft => 0x2E,
        SurfaceControlTarget::BankShiftRight => 0x2F,
        SurfaceControlTarget::TransportCycle => 0x56,
        SurfaceControlTarget::TransportStop => 0x5D,
        SurfaceControlTarget::TransportPlay => 0x5E,
        SurfaceControlTarget::TransportRecord => 0x5F,
        _ => return None,
    };
    let velocity = if active { 0x7F } else { 0x00 };
    Some(SurfaceOutboundFrame::MidiShort([0x90, note, velocity]))
}

pub fn format_scribble_7chars(text: &str) -> [u8; MCU_STRIP_CHARS] {
    let mut out = [b' '; MCU_STRIP_CHARS];
    for (idx, byte) in text.bytes().take(MCU_STRIP_CHARS).enumerate() {
        out[idx] = if (0x20..=0x7E).contains(&byte) {
            byte
        } else {
            b'?'
        };
    }
    out
}

pub fn build_scribble_diff_frames(
    upper_cache: &mut [u8; MCU_SCRIBBLE_LEN],
    lower_cache: &mut [u8; MCU_SCRIBBLE_LEN],
    strip_index: u8,
    upper_7chars: &str,
    lower_7chars: &str,
) -> Vec<SurfaceOutboundFrame> {
    if strip_index >= MCU_MAX_STRIPS {
        return Vec::new();
    }
    let start = usize::from(strip_index) * MCU_STRIP_CHARS;
    let upper_bytes = format_scribble_7chars(upper_7chars);
    let lower_bytes = format_scribble_7chars(lower_7chars);
    let mut frames = Vec::new();
    if let Some(frame) = emit_row_diff(upper_cache, 0, start, &upper_bytes) {
        frames.push(frame);
    }
    if let Some(frame) = emit_row_diff(lower_cache, MCU_SCRIBBLE_LEN as u8, start, &lower_bytes) {
        frames.push(frame);
    }
    frames
}

fn emit_row_diff(
    cache: &mut [u8; MCU_SCRIBBLE_LEN],
    row_base_offset: u8,
    start: usize,
    incoming: &[u8; MCU_STRIP_CHARS],
) -> Option<SurfaceOutboundFrame> {
    let mut first_diff = None;
    let mut last_diff = 0usize;
    for (i, &byte) in incoming.iter().enumerate() {
        let pos = start + i;
        if cache[pos] != byte {
            if first_diff.is_none() {
                first_diff = Some(pos);
            }
            last_diff = pos;
            cache[pos] = byte;
        }
    }
    let begin = first_diff?;
    let mut sysex = Vec::with_capacity(MCU_SYSEX_HEADER.len() + 2 + (last_diff - begin + 1));
    sysex.extend_from_slice(&MCU_SYSEX_HEADER);
    sysex.push(row_base_offset.saturating_add(begin as u8));
    sysex.extend_from_slice(&cache[begin..=last_diff]);
    sysex.push(0xF7);
    Some(SurfaceOutboundFrame::MidiSysEx(sysex))
}

fn decode_note_target(note: u8) -> Option<SurfaceControlTarget> {
    match note {
        0x00..=0x07 => Some(SurfaceControlTarget::TrackRecArmLed { strip_index: note }),
        0x08..=0x0F => Some(SurfaceControlTarget::TrackSoloLed {
            strip_index: note - 0x08,
        }),
        0x10..=0x17 => Some(SurfaceControlTarget::TrackMuteLed {
            strip_index: note - 0x10,
        }),
        0x18..=0x1F => Some(SurfaceControlTarget::TrackSelectLed {
            strip_index: note - 0x18,
        }),
        0x2E => Some(SurfaceControlTarget::BankShiftLeft),
        0x2F => Some(SurfaceControlTarget::BankShiftRight),
        0x56 => Some(SurfaceControlTarget::TransportCycle),
        0x5D => Some(SurfaceControlTarget::TransportStop),
        0x5E => Some(SurfaceControlTarget::TransportPlay),
        0x5F => Some(SurfaceControlTarget::TransportRecord),
        _ => None,
    }
}

fn decode_vpot_delta(value: u8) -> i16 {
    let magnitude = i16::from(value & 0x3F);
    if (value & 0x40) != 0 {
        -magnitude
    } else {
        magnitude
    }
}

pub fn decode_mcu_midi_bytes(
    bytes: &[u8],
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
            idx += offset + 2;
            continue;
        }
        if (0xE0..=0xE8).contains(&status) {
            if idx + 2 >= bytes.len() {
                return Err(SurfaceProtocolError::MalformedMidiFrame);
            }
            let lsb = bytes[idx + 1];
            let msb = bytes[idx + 2];
            if lsb > 0x7F || msb > 0x7F {
                return Err(SurfaceProtocolError::MalformedMidiFrame);
            }
            let strip_index = status & 0x0F;
            let raw_14bit = (u16::from(msb) << 7) | u16::from(lsb);
            let curve = calibrations.get(&strip_index).unwrap_or(&default_curve);
            let normalized = raw_to_normalized(curve, raw_14bit)?;
            events.push(SurfaceInboundEvent::FaderMoved {
                strip_index,
                raw_14bit,
                normalized,
            });
            idx += 3;
            continue;
        }
        if (0x90..=0x9F).contains(&status) {
            if idx + 2 >= bytes.len() {
                return Err(SurfaceProtocolError::MalformedMidiFrame);
            }
            let note = bytes[idx + 1];
            let vel = bytes[idx + 2];
            if note > 0x7F || vel > 0x7F {
                return Err(SurfaceProtocolError::MalformedMidiFrame);
            }
            let pressed = vel > 0;
            if (0x68..=0x70).contains(&note) {
                events.push(SurfaceInboundEvent::FaderTouched {
                    strip_index: note - 0x68,
                    touched: pressed,
                });
            } else if let Some(target) = decode_note_target(note) {
                events.push(SurfaceInboundEvent::ButtonPressed { target, pressed });
            }
            idx += 3;
            continue;
        }
        if (0xB0..=0xBF).contains(&status) {
            if idx + 2 >= bytes.len() {
                return Err(SurfaceProtocolError::MalformedMidiFrame);
            }
            let cc = bytes[idx + 1];
            let val = bytes[idx + 2];
            if cc > 0x7F || val > 0x7F {
                return Err(SurfaceProtocolError::MalformedMidiFrame);
            }
            if (0x10..=0x17).contains(&cc) {
                events.push(SurfaceInboundEvent::EncoderTurned {
                    strip_index: cc - 0x10,
                    delta_ticks: decode_vpot_delta(val),
                });
            } else if cc == 0x3C {
                events.push(SurfaceInboundEvent::EncoderTurned {
                    strip_index: 0xFF,
                    delta_ticks: decode_vpot_delta(val),
                });
            }
            idx += 3;
            continue;
        }
        return Err(SurfaceProtocolError::MalformedMidiFrame);
    }
    Ok(events)
}
