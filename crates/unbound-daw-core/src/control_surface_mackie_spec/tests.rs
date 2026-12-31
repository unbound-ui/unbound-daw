use super::{
    MCU_FADER_MAX_14BIT, MCU_FNV1A_OFFSET_BASIS, MCU_LCD_COLUMNS, MCU_SYSEX_END,
    MCU_SYSEX_LCD_HEADER, McuFaderEvent, McuFaderTarget, McuLcdDisplay, McuLcdWrite, McuLedEvent,
    McuLedKind, McuLedState, McuMessage, McuSurfaceError, McuSurfaceState, McuVPotDelta,
    McuVPotLedMode, McuVPotLedRing, decode_mcu_message, decode_mcu_stream, encode_mcu_message,
    fader_14bit_to_normalized_f32, fader_14bit_to_normalized_f64, fnv1a64_bytes,
    normalized_f32_to_fader_14bit, normalized_f64_to_fader_14bit, sanitize_lcd_ascii_padded,
    sanitize_lcd_ascii_truncated,
};

#[test]
fn fader_14bit_roundtrip_and_normalization() -> Result<(), McuSurfaceError> {
    for &raw in &[0u16, 1, 4096, 8192, 12288, MCU_FADER_MAX_14BIT] {
        let msg = McuMessage::Fader(McuFaderEvent::new(McuFaderTarget::Channel(3), raw)?);
        let encoded = encode_mcu_message(&msg)?;
        assert_eq!(encoded.len(), 3);
        assert_eq!(encoded[0], 0xE3);
        let decoded = decode_mcu_message(&encoded)?;
        assert_eq!(decoded, msg);

        let n32 = fader_14bit_to_normalized_f32(raw)?;
        assert_eq!(normalized_f32_to_fader_14bit(n32)?, raw);
        let n64 = fader_14bit_to_normalized_f64(raw)?;
        assert_eq!(normalized_f64_to_fader_14bit(n64)?, raw);
    }

    let master = McuMessage::Fader(McuFaderEvent::new(McuFaderTarget::Master, 10000)?);
    let encoded_master = encode_mcu_message(&master)?;
    assert_eq!(encoded_master[0], 0xE8);
    assert_eq!(decode_mcu_message(&encoded_master)?, master);
    Ok(())
}

#[test]
fn fader_errors_are_chinese() {
    let err = fader_14bit_to_normalized_f32(MCU_FADER_MAX_14BIT + 1);
    assert_eq!(
        err,
        Err(McuSurfaceError::InvalidFaderValue { value: 16384 })
    );
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("推子值越界"));
    }

    let norm_err = normalized_f32_to_fader_14bit(1.5);
    assert!(norm_err.is_err());
    if let Err(e) = norm_err {
        assert!(e.to_string().contains("归一化推子值非法"));
    }

    let nan_err = normalized_f64_to_fader_14bit(f64::NAN);
    assert!(nan_err.is_err());
}

#[test]
fn vpot_delta_and_led_ring_codec() -> Result<(), McuSurfaceError> {
    let cw = McuMessage::VPotDelta(McuVPotDelta::new(2, 7)?);
    let cw_bytes = encode_mcu_message(&cw)?;
    assert_eq!(cw_bytes, vec![0xB0, 0x12, 0x07]);
    assert_eq!(decode_mcu_message(&cw_bytes)?, cw);

    let ccw = McuMessage::VPotDelta(McuVPotDelta::new(5, -12)?);
    let ccw_bytes = encode_mcu_message(&ccw)?;
    assert_eq!(ccw_bytes, vec![0xB0, 0x15, 0x4C]);
    assert_eq!(decode_mcu_message(&ccw_bytes)?, ccw);

    let zero = McuMessage::VPotDelta(McuVPotDelta::new(0, 0)?);
    assert_eq!(decode_mcu_message(&[0xB0, 0x10, 0x40])?, zero);

    let ring = McuMessage::VPotLedRing(McuVPotLedRing::new(4, McuVPotLedMode::BoostCut, 6, true)?);
    let ring_bytes = encode_mcu_message(&ring)?;
    assert_eq!(ring_bytes, vec![0xB0, 0x34, 0x56]);
    assert_eq!(decode_mcu_message(&ring_bytes)?, ring);

    assert!(McuVPotDelta::new(0, 64).is_err());
    assert!(McuVPotLedRing::new(0, McuVPotLedMode::Wrap, 12, false).is_err());
    Ok(())
}

#[test]
fn led_feedback_mute_solo_rec_select() -> Result<(), McuSurfaceError> {
    let cases = [
        (McuLedKind::Rec, 0usize, McuLedState::On, 0x00u8, 0x7Fu8),
        (
            McuLedKind::Solo,
            3usize,
            McuLedState::Blinking,
            0x0Bu8,
            0x01u8,
        ),
        (McuLedKind::Mute, 7usize, McuLedState::On, 0x17u8, 0x7Fu8),
        (McuLedKind::Select, 2usize, McuLedState::Off, 0x1Au8, 0x00u8),
    ];

    for (kind, channel, state, expected_note, expected_vel) in cases {
        let msg = McuMessage::Led(McuLedEvent::new(channel, kind, state)?);
        let bytes = encode_mcu_message(&msg)?;
        assert_eq!(bytes, vec![0x90, expected_note, expected_vel]);
        assert_eq!(decode_mcu_message(&bytes)?, msg);
    }

    let note_off = decode_mcu_message(&[0x80, 0x12, 0x40])?;
    assert_eq!(
        note_off,
        McuMessage::Led(McuLedEvent::new(2, McuLedKind::Mute, McuLedState::Off)?)
    );
    assert!(decode_mcu_message(&[0x90, 0x10, 0x40]).is_err());
    Ok(())
}

#[test]
fn lcd_2x56_ascii_truncation_and_sysex() -> Result<(), McuSurfaceError> {
    assert_eq!(sanitize_lcd_ascii_truncated("LeadVox123", 7), b"LeadVox");
    assert_eq!(sanitize_lcd_ascii_padded("Kick", 7), b"Kick   ");
    assert_eq!(sanitize_lcd_ascii_truncated("音轨\nA", 4), b"?? A");

    let mut lcd = McuLcdDisplay::new();
    lcd.set_strip(0, 0, "KickDrum")?;
    lcd.set_strip(0, 7, "Master")?;
    lcd.set_strip(1, 0, "-6.0dB")?;

    assert_eq!(lcd.strip_text(0, 0)?, "KickDru");
    assert_eq!(lcd.strip_text(0, 7)?, "Master ");
    assert_eq!(lcd.strip_text(1, 0)?, "-6.0dB ");
    assert_eq!(lcd.row_text(0)?.len(), MCU_LCD_COLUMNS);

    let row0 = lcd.encode_row_sysex(0)?;
    assert_eq!(&row0[..6], &MCU_SYSEX_LCD_HEADER);
    assert_eq!(row0[6], 0);
    assert_eq!(row0[row0.len() - 1], MCU_SYSEX_END);
    assert_eq!(row0.len(), 6 + 1 + MCU_LCD_COLUMNS + 1);

    let decoded = decode_mcu_message(&row0)?;
    assert_eq!(
        decoded,
        McuMessage::LcdWrite(McuLcdWrite {
            offset: 0,
            bytes: lcd.row_text(0)?.into_bytes(),
        })
    );

    let full = lcd.encode_full_sysex();
    assert_eq!(full.len(), 6 + 1 + 112 + 1);
    assert!(lcd.set_strip(2, 0, "Nope").is_err());
    Ok(())
}

#[test]
fn multi_bank_switching_and_deterministic_fnv1a() -> Result<(), McuSurfaceError> {
    let mut state_a = McuSurfaceState::new(20);
    let mut state_b = McuSurfaceState::new(20);
    assert_eq!(state_a.max_bank_offset(), 12);
    assert_eq!(state_a.visible_track_index(0)?, Some(0));
    assert_eq!(
        state_a.state_digest_fnv1a64(),
        state_b.state_digest_fnv1a64()
    );

    let initial_digest = state_a.state_digest_fnv1a64();
    assert_eq!(state_a.shift_bank(1), 8);
    assert_eq!(state_a.current_bank_index(), 1);
    assert_eq!(state_a.visible_track_index(0)?, Some(8));
    assert_ne!(state_a.state_digest_fnv1a64(), initial_digest);

    assert_eq!(state_a.shift_bank(5), 12);
    assert_eq!(state_a.shift_channels(-2), 10);
    assert_eq!(state_a.switch_bank_offset(8)?, 8);
    assert!(state_a.switch_bank_offset(13).is_err());

    let stream_msgs = [
        McuMessage::Fader(McuFaderEvent::new(McuFaderTarget::Channel(1), 12345)?),
        McuMessage::VPotDelta(McuVPotDelta::new(1, 5)?),
        McuMessage::Led(McuLedEvent::new(1, McuLedKind::Mute, McuLedState::On)?),
        McuMessage::LcdWrite(McuLcdWrite::for_strip(0, 1, "SnareTop")?),
    ];

    let mut wire = Vec::new();
    for msg in &stream_msgs {
        wire.extend_from_slice(&encode_mcu_message(msg)?);
    }
    let decoded_stream = decode_mcu_stream(&wire)?;
    assert_eq!(decoded_stream.len(), stream_msgs.len());

    state_b.switch_bank_offset(8)?;
    for msg in &decoded_stream {
        state_a.apply_message(msg)?;
    }
    for msg in &stream_msgs {
        state_b.apply_message(msg)?;
    }

    assert_eq!(state_a.channels[1].fader_14bit, 12345);
    assert_eq!(state_a.channels[1].vpot_position, 5);
    assert_eq!(state_a.channels[1].mute, McuLedState::On);
    assert_eq!(state_a.lcd.strip_text(0, 1)?, "SnareTo");
    assert_eq!(
        state_a.state_digest_fnv1a64(),
        state_b.state_digest_fnv1a64()
    );

    assert_eq!(fnv1a64_bytes(b""), MCU_FNV1A_OFFSET_BASIS);
    assert_eq!(fnv1a64_bytes(b"mcu"), fnv1a64_bytes(b"mcu"));
    assert_ne!(fnv1a64_bytes(b"mcu"), fnv1a64_bytes(b"MCU"));
    Ok(())
}
