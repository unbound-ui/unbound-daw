use super::types::{
    MCU_SCRIBBLE_CELL_WIDTH, MCU_SCRIBBLE_STRIP_COLS, McuHuiError, STRIPS_PER_BANK,
    SevenSegmentTimecode, StripDisplayCell, SurfaceFramePacket, SurfaceProtocolKind, VPotLedMode,
    VPotRingState,
};

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const MCU_SYSEX_HEADER: [u8; 5] = [0x00, 0x00, 0x66, 0x14, 0x12];
const MAX_VPOT_VALUE: u8 = 11;
const MAX_FADER_14BIT: u16 = 16_383;
const MIDI_DATA_MASK: u8 = 0x7F;
const MIDI_CC_STATUS_CH0: u8 = 0xB0;
const HUI_FADER_LSB_BASE: u8 = 0x20;
const ASCII_PRINTABLE_START: u8 = 0x20;
const ASCII_PRINTABLE_END: u8 = 0x7E;
const ASCII_SPACE: u8 = b' ';
const ASCII_FALLBACK: u8 = b'?';

fn sanitize_ascii_byte(byte: u8) -> u8 {
    if (ASCII_PRINTABLE_START..=ASCII_PRINTABLE_END).contains(&byte) {
        byte
    } else {
        ASCII_SPACE
    }
}

pub fn format_scribble_cell_ascii(text: &str) -> [u8; MCU_SCRIBBLE_CELL_WIDTH] {
    let mut cell = [ASCII_SPACE; MCU_SCRIBBLE_CELL_WIDTH];
    let mut idx = 0usize;
    for ch in text.chars() {
        if idx >= MCU_SCRIBBLE_CELL_WIDTH {
            break;
        }
        cell[idx] = if ch.is_ascii() {
            let b = ch as u8;
            if (ASCII_PRINTABLE_START..=ASCII_PRINTABLE_END).contains(&b) {
                b
            } else {
                ASCII_SPACE
            }
        } else {
            ASCII_FALLBACK
        };
        idx += 1;
    }
    cell
}

pub fn encode_mcu_scribble_sysex(
    row: u8,
    cells: &[StripDisplayCell; STRIPS_PER_BANK],
) -> Result<SurfaceFramePacket, McuHuiError> {
    let row_offset = match row {
        0 => 0x00u8,
        1 => MCU_SCRIBBLE_STRIP_COLS as u8,
        _ => {
            return Err(McuHuiError::MalformedFrame(
                "Scribble Strip 行号超出范围 (0..=1)",
            ));
        }
    };

    for cell in cells {
        if usize::from(cell.strip_index) >= STRIPS_PER_BANK {
            return Err(McuHuiError::InvalidStripIndex(cell.strip_index));
        }
    }

    let mut sysex_bytes = Vec::with_capacity(8 + MCU_SCRIBBLE_STRIP_COLS);
    sysex_bytes.push(SYSEX_START);
    sysex_bytes.extend_from_slice(&MCU_SYSEX_HEADER);
    sysex_bytes.push(row_offset);

    for cell in cells {
        let line = if row == 0 {
            &cell.top_line
        } else {
            &cell.bottom_line
        };
        for &byte in line {
            sysex_bytes.push(sanitize_ascii_byte(byte));
        }
    }

    sysex_bytes.push(SYSEX_END);

    Ok(SurfaceFramePacket {
        protocol: SurfaceProtocolKind::MackieControlUniversal,
        sysex_bytes,
    })
}

pub fn encode_vpot_led_byte(state: VPotRingState) -> Result<u8, McuHuiError> {
    if state.value_0_to_11 > MAX_VPOT_VALUE {
        return Err(McuHuiError::InvalidVPotValue(state.value_0_to_11));
    }

    let mode_bits = match state.mode {
        VPotLedMode::SingleDot => 0x00u8,
        VPotLedMode::BoostCut => 0x10u8,
        VPotLedMode::Wrap => 0x20u8,
        VPotLedMode::Spread => 0x30u8,
    };

    let center_bit = if state.center_dot { 0x40u8 } else { 0x00u8 };
    Ok(center_bit | mode_bits | (state.value_0_to_11 & 0x0Fu8))
}

pub fn encode_hui_fader_message(strip_index: u8, fader_14bit: u16) -> Result<[u8; 6], McuHuiError> {
    if usize::from(strip_index) >= STRIPS_PER_BANK {
        return Err(McuHuiError::InvalidStripIndex(strip_index));
    }
    if fader_14bit > MAX_FADER_14BIT {
        return Err(McuHuiError::InvalidFaderValue(fader_14bit));
    }

    let msb = ((fader_14bit >> 7) as u8) & MIDI_DATA_MASK;
    let lsb = (fader_14bit as u8) & MIDI_DATA_MASK;
    let lsb_cc = HUI_FADER_LSB_BASE + strip_index;

    Ok([
        MIDI_CC_STATUS_CH0,
        strip_index,
        msb,
        MIDI_CC_STATUS_CH0,
        lsb_cc,
        lsb,
    ])
}

pub fn decode_mcu_pitch_bend_fader(lsb: u8, msb: u8) -> Result<u16, McuHuiError> {
    if lsb > MIDI_DATA_MASK || msb > MIDI_DATA_MASK {
        return Err(McuHuiError::MalformedFrame(
            "PitchBend 数据字节超过 7-bit 上限 (0..=127)",
        ));
    }

    Ok((u16::from(msb) << 7) | u16::from(lsb))
}

pub fn encode_timecode_digits(tc: SevenSegmentTimecode) -> [u8; 10] {
    let mut encoded = [ASCII_SPACE; 10];
    for (dst, &raw) in encoded.iter_mut().zip(tc.digits.iter()) {
        *dst = if raw <= 9 {
            b'0' + raw
        } else if (ASCII_PRINTABLE_START..=MIDI_DATA_MASK).contains(&raw) {
            raw
        } else {
            ASCII_SPACE
        };
    }
    encoded
}
