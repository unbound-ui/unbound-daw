use std::collections::BTreeMap;

use super::{
    BankDisplaySnapshot, ConnectionHeartbeatState, MCU_HUI_PROTOCOL_SCHEMA_VERSION,
    MCU_SCRIBBLE_CELL_WIDTH, MCU_SCRIBBLE_STRIP_COLS, McuHuiError, STRIPS_PER_BANK,
    SevenSegmentTimecode, StripDisplayCell, SurfaceProtocolKind, TransportLedFrame, VPotLedMode,
    VPotRingState, decode_mcu_pitch_bend_fader, encode_hui_fader_message,
    encode_mcu_scribble_sysex, encode_timecode_digits, encode_vpot_led_byte,
    format_scribble_cell_ascii, step_heartbeat,
};

fn sample_strip_cell(strip_index: u8, top: &str, bottom: &str) -> StripDisplayCell {
    StripDisplayCell {
        strip_index,
        top_line: format_scribble_cell_ascii(top),
        bottom_line: format_scribble_cell_ascii(bottom),
        fader_14bit: 8_192,
        vpot: VPotRingState {
            mode: VPotLedMode::BoostCut,
            value_0_to_11: 6,
            center_dot: true,
        },
        mute_lit: false,
        solo_lit: false,
        rec_arm_lit: false,
        select_lit: strip_index == 0,
        touch_active: false,
    }
}

fn sample_bank_cells() -> [StripDisplayCell; STRIPS_PER_BANK] {
    [
        sample_strip_cell(0, "CH1", "0.0dB"),
        sample_strip_cell(1, "CH2", "-3.0dB"),
        sample_strip_cell(2, "CH3", "-6.0dB"),
        sample_strip_cell(3, "CH4", "inf"),
        sample_strip_cell(4, "VOX", "+1.5dB"),
        sample_strip_cell(5, "DRM", "0.0dB"),
        sample_strip_cell(6, "BAS", "-2.0dB"),
        sample_strip_cell(7, "MST", "0.0dB"),
    ]
}

#[test]
fn schema_constants_match_spec() {
    assert_eq!(MCU_HUI_PROTOCOL_SCHEMA_VERSION, 1);
    assert_eq!(MCU_SCRIBBLE_STRIP_COLS, 56);
    assert_eq!(MCU_SCRIBBLE_CELL_WIDTH, 7);
    assert_eq!(STRIPS_PER_BANK, 8);
}

#[test]
fn format_scribble_cell_pads_truncates_and_sanitizes() {
    assert_eq!(format_scribble_cell_ascii("VOX"), *b"VOX    ");
    assert_eq!(format_scribble_cell_ascii("LEAD_VOX_1"), *b"LEAD_VO");
    assert_eq!(format_scribble_cell_ascii("A\nB\tC"), *b"A B C  ");
    assert_eq!(format_scribble_cell_ascii("音轨1"), *b"??1    ");
}

#[test]
fn encode_mcu_scribble_sysex_builds_valid_64_byte_frame() -> Result<(), McuHuiError> {
    let cells = sample_bank_cells();
    let top_pkt = encode_mcu_scribble_sysex(0, &cells)?;
    assert_eq!(top_pkt.protocol, SurfaceProtocolKind::MackieControlUniversal);
    assert_eq!(top_pkt.sysex_bytes.len(), 64);
    assert_eq!(&top_pkt.sysex_bytes[..7], &[0xF0, 0x00, 0x00, 0x66, 0x14, 0x12, 0x00]);
    assert_eq!(&top_pkt.sysex_bytes[7..14], b"CH1    ");
    assert_eq!(&top_pkt.sysex_bytes[56..63], b"MST    ");
    assert_eq!(top_pkt.sysex_bytes[63], 0xF7);

    let bottom_pkt = encode_mcu_scribble_sysex(1, &cells)?;
    assert_eq!(bottom_pkt.sysex_bytes.len(), 64);
    assert_eq!(bottom_pkt.sysex_bytes[6], 56);
    assert_eq!(&bottom_pkt.sysex_bytes[7..14], b"0.0dB  ");
    assert_eq!(bottom_pkt.sysex_bytes[63], 0xF7);

    assert!(encode_mcu_scribble_sysex(2, &cells).is_err());

    let mut bad_cells = cells;
    bad_cells[3].strip_index = 8;
    assert_eq!(
        encode_mcu_scribble_sysex(0, &bad_cells),
        Err(McuHuiError::InvalidStripIndex(8))
    );
    Ok(())
}

#[test]
fn encode_vpot_led_byte_encodes_all_modes_and_rejects_overflow() -> Result<(), McuHuiError> {
    assert_eq!(
        encode_vpot_led_byte(VPotRingState {
            mode: VPotLedMode::SingleDot,
            value_0_to_11: 0,
            center_dot: false,
        })?,
        0x00
    );
    assert_eq!(
        encode_vpot_led_byte(VPotRingState {
            mode: VPotLedMode::BoostCut,
            value_0_to_11: 6,
            center_dot: true,
        })?,
        0x56
    );
    assert_eq!(
        encode_vpot_led_byte(VPotRingState {
            mode: VPotLedMode::Wrap,
            value_0_to_11: 11,
            center_dot: false,
        })?,
        0x2B
    );
    assert_eq!(
        encode_vpot_led_byte(VPotRingState {
            mode: VPotLedMode::Spread,
            value_0_to_11: 5,
            center_dot: true,
        })?,
        0x75
    );
    assert_eq!(
        encode_vpot_led_byte(VPotRingState {
            mode: VPotLedMode::SingleDot,
            value_0_to_11: 12,
            center_dot: false,
        }),
        Err(McuHuiError::InvalidVPotValue(12))
    );
    Ok(())
}

#[test]
fn hui_fader_and_mcu_pitch_bend_roundtrip_and_bounds() -> Result<(), McuHuiError> {
    let msg = encode_hui_fader_message(3, 16_383)?;
    assert_eq!(msg, [0xB0, 3, 0x7F, 0xB0, 0x23, 0x7F]);
    assert_eq!(decode_mcu_pitch_bend_fader(msg[5], msg[2])?, 16_383);

    let mid = encode_hui_fader_message(0, 8_192)?;
    assert_eq!(mid, [0xB0, 0, 0x40, 0xB0, 0x20, 0x00]);
    assert_eq!(decode_mcu_pitch_bend_fader(mid[5], mid[2])?, 8_192);

    assert_eq!(
        encode_hui_fader_message(8, 0),
        Err(McuHuiError::InvalidStripIndex(8))
    );
    assert_eq!(
        encode_hui_fader_message(0, 16_384),
        Err(McuHuiError::InvalidFaderValue(16_384))
    );
    assert!(decode_mcu_pitch_bend_fader(0x80, 0x00).is_err());
    assert!(decode_mcu_pitch_bend_fader(0x00, 0x80).is_err());
    Ok(())
}

#[test]
fn encode_timecode_digits_converts_numeric_and_ascii() {
    let tc = SevenSegmentTimecode {
        digits: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        smpte_mode: true,
        beats_mode: false,
    };
    assert_eq!(encode_timecode_digits(tc), *b"0123456789");

    let mixed = SevenSegmentTimecode {
        digits: [0, 1, b':', 2, 3, b'.', 4, 5, 0xFF, 9],
        smpte_mode: false,
        beats_mode: true,
    };
    assert_eq!(encode_timecode_digits(mixed), *b"01:23.45 9");
}

#[test]
fn heartbeat_state_machine_covers_timeout_and_recovery() {
    let s0 = ConnectionHeartbeatState::Disconnected;
    let s1 = step_heartbeat(s0, 100, false, 500, 3);
    assert_eq!(
        s1,
        ConnectionHeartbeatState::AwaitingAck {
            last_ping_ms: 100,
            missed_count: 0,
        }
    );

    let s2 = step_heartbeat(s1, 140, true, 500, 3);
    assert_eq!(
        s2,
        ConnectionHeartbeatState::Connected {
            last_ack_ms: 140,
            rtt_ms: 40,
        }
    );

    let s3 = step_heartbeat(s2, 700, false, 500, 3);
    assert_eq!(
        s3,
        ConnectionHeartbeatState::AwaitingAck {
            last_ping_ms: 700,
            missed_count: 1,
        }
    );

    let s4 = step_heartbeat(s3, 1200, false, 500, 3);
    assert_eq!(
        s4,
        ConnectionHeartbeatState::AwaitingAck {
            last_ping_ms: 1200,
            missed_count: 2,
        }
    );

    let s5 = step_heartbeat(s4, 1700, false, 500, 3);
    assert_eq!(
        s5,
        ConnectionHeartbeatState::TimedOut { last_ack_ms: 1200 }
    );

    let s6 = step_heartbeat(s5, 2000, true, 500, 3);
    assert_eq!(
        s6,
        ConnectionHeartbeatState::Connected {
            last_ack_ms: 2000,
            rtt_ms: 0,
        }
    );
}

#[test]
fn bank_snapshot_serializes_deterministically_with_btree_map() -> Result<(), serde_json::Error> {
    let mut cells = BTreeMap::new();
    for cell in sample_bank_cells() {
        cells.insert(cell.strip_index, cell);
    }
    let snapshot = BankDisplaySnapshot {
        protocol: SurfaceProtocolKind::AvidHui,
        bank_offset: 0,
        cells,
        timecode: SevenSegmentTimecode {
            digits: [0, 0, 0, 1, 0, 2, 0, 3, 0, 4],
            smpte_mode: true,
            beats_mode: false,
        },
        transport: TransportLedFrame {
            rewind: false,
            fast_forward: false,
            stop: false,
            play: true,
            record: false,
            cycle: true,
            click: false,
        },
    };
    let json_a = serde_json::to_string(&snapshot)?;
    let json_b = serde_json::to_string(&snapshot)?;
    assert_eq!(json_a, json_b);
    Ok(())
}
