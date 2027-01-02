use super::{
    AutomationState, BridgeTickConfig, ControlSurfaceProfile, DisplayRowMode,
    MeterBallisticsConfig, MeterBridgeEngine, MidiWireMessage, OverloadLatchMode,
    ScribbleBankFrame, ScribbleBridgeError, ScribbleMeterBridge, StripCell, StripColor,
    SurfaceProtocol, TextAlign, TrackChannelBinding, abbreviate_label, build_default_mcu_bridge,
    build_meter_snapshot_table, compute_row_diff_spans, db_to_meter_segment, decode_hui_meter_msg,
    decode_hui_scribble_sysex, decode_mcu_color_sysex, decode_mcu_lcd_sysex, decode_mcu_meter_msg,
    encode_hui_meter_msg, encode_hui_scribble_sysex, encode_mcu_color_sysex, encode_mcu_lcd_sysex,
    encode_mcu_meter_msg, format_bridge_summary_zh, format_cell_bytes, sanitize_ascii_printable,
};

#[test]
fn protocol_defaults_and_capabilities() -> Result<(), ScribbleBridgeError> {
    let mcu = ControlSurfaceProfile::mcu_default();
    assert_eq!(mcu.protocol, SurfaceProtocol::Mcu);
    assert_eq!(mcu.bank_size, 8);
    assert_eq!(mcu.row_byte_width(), 56);
    assert_eq!(mcu.total_visible_strips(), 8);
    assert!(!mcu.enable_color_sysex);
    assert!(mcu.protocol.is_mcu_family());
    assert!(mcu.protocol.supports_dual_row());
    assert!(!mcu.protocol.supports_color());

    let rgb = ControlSurfaceProfile::mcu_rgb_default();
    assert!(rgb.enable_color_sysex);
    assert!(rgb.protocol.supports_color());

    let hui = ControlSurfaceProfile::hui_default();
    assert_eq!(hui.row_byte_width(), 32);
    assert!(!hui.protocol.supports_dual_row());
    assert!(!hui.protocol.is_mcu_family());

    let extended = ControlSurfaceProfile::new(SurfaceProtocol::McuXtender, 8, 3)?;
    assert_eq!(extended.total_visible_strips(), 32);
    assert_eq!(extended.device_id, 0x15);

    assert!(ControlSurfaceProfile::new(SurfaceProtocol::Mcu, 0, 0).is_err());
    assert!(ControlSurfaceProfile::new(SurfaceProtocol::Mcu, 33, 0).is_err());
    assert!(ControlSurfaceProfile::new(SurfaceProtocol::Mcu, 8, 4).is_err());
    assert!(mcu.with_device_id(0x80).is_err());
    Ok(())
}

#[test]
fn error_display_is_simplified_chinese() {
    let errors = [
        ScribbleBridgeError::InvalidBankSize { size: 0, max: 32 },
        ScribbleBridgeError::InvalidExtenderCount { count: 5, max: 3 },
        ScribbleBridgeError::StripIndexOutOfRange {
            index: 9,
            bank_size: 8,
        },
        ScribbleBridgeError::StripCountMismatch {
            expected: 8,
            actual: 6,
        },
        ScribbleBridgeError::InvalidDeviceId { device_id: 0xFF },
        ScribbleBridgeError::InvalidRowOffset {
            offset: 120,
            max: 111,
        },
        ScribbleBridgeError::InvalidColorCode { code: 9 },
        ScribbleBridgeError::InvalidMeterSegment { segment: 13 },
        ScribbleBridgeError::InvalidMeterDb {
            db_text: "NaN".to_string(),
        },
        ScribbleBridgeError::InvalidBudget {
            field: "max_bytes_per_tick".to_string(),
            value: 4,
        },
        ScribbleBridgeError::DuplicateTrackId { track_id: 7 },
        ScribbleBridgeError::UnknownTrackId { track_id: 99 },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn strip_color_codec_and_role_hints() -> Result<(), ScribbleBridgeError> {
    for code in 0..=7u8 {
        let color = StripColor::from_code(code)?;
        assert_eq!(color.to_code(), code);
        assert!(!color.label_zh().is_empty());
    }
    assert!(StripColor::from_code(8).is_err());
    assert_eq!(
        StripColor::from_track_role_hint("Lead Vocal"),
        StripColor::Yellow
    );
    assert_eq!(
        StripColor::from_track_role_hint("Kick Drum"),
        StripColor::Red
    );
    assert_eq!(
        StripColor::from_track_role_hint("Sub Bass"),
        StripColor::Magenta
    );
    assert_eq!(
        StripColor::from_track_role_hint("Rhythm Guitar"),
        StripColor::Green
    );
    assert_eq!(
        StripColor::from_track_role_hint("Grand Piano"),
        StripColor::Cyan
    );
    assert_eq!(
        StripColor::from_track_role_hint("Master Bus"),
        StripColor::Blue
    );
    assert_eq!(
        StripColor::from_track_role_hint("FX Return"),
        StripColor::White
    );
    Ok(())
}

#[test]
fn sanitize_and_abbreviate_labels_preserve_digits() {
    let folded = sanitize_ascii_printable("主唱·Café—∞");
    assert!(folded.is_ascii());
    assert!(folded.contains("Cafe"));
    assert!(folded.contains("inf"));

    let short = abbreviate_label("Vocal", 7);
    assert_eq!(short, "Vocal");

    let compact = abbreviate_label("Lead Guitar 1", 6);
    assert!(compact.len() <= 6);
    assert!(compact.ends_with('1'));

    let tight = abbreviate_label("BackgroundVox12", 6);
    assert!(tight.len() <= 6);
    assert!(tight.ends_with("12"));

    assert_eq!(abbreviate_label("Kick", 0), "");
    assert_eq!(abbreviate_label("SynthPad", 4).len(), 4);
}

#[test]
fn cell_formatting_respects_alignment_and_gap() {
    let left = format_cell_bytes("Vox", 7, TextAlign::Left, true);
    assert_eq!(left, b"Vox    ");

    let center = format_cell_bytes("Pan", 7, TextAlign::Center, true);
    assert_eq!(center.len(), 7);
    assert_eq!(center[6], b' ');
    assert!(center.starts_with(b" "));

    let right = format_cell_bytes("12", 7, TextAlign::Right, true);
    assert_eq!(right, b"    12 ");

    let hui = format_cell_bytes("LeadGtr", 4, TextAlign::Left, false);
    assert_eq!(hui.len(), 4);
    assert!(hui.iter().all(|b| *b >= 0x20 && *b <= 0x7E));
}

#[test]
fn scribble_bank_frame_render_and_fingerprint() -> Result<(), ScribbleBridgeError> {
    let profile = ControlSurfaceProfile::mcu_rgb_default();
    let mut cells = Vec::new();
    for i in 0..8 {
        cells.push(StripCell::new(
            &format!("Track{i}"),
            &format!("-{i}.0dB"),
            StripColor::from_code(i as u8)?,
        ));
    }
    let frame_a = ScribbleBankFrame::render_cells(&profile, &cells, 1)?;
    let frame_b = ScribbleBankFrame::render_cells(&profile, &cells, 2)?;
    assert_eq!(frame_a.fingerprint(), frame_b.fingerprint());
    assert!(
        frame_a.cell_upper_str(0)?.starts_with("Trck0")
            || frame_a.cell_upper_str(0)?.starts_with("Track0")
    );
    assert_eq!(frame_a.cell_lower_str(3)?.len(), 7);
    assert!(frame_a.cell_upper_str(8).is_err());

    cells[2].upper = "SoloVox".to_string();
    let frame_c = ScribbleBankFrame::render_cells(&profile, &cells, 3)?;
    assert_ne!(frame_a.fingerprint(), frame_c.fingerprint());

    let spans = compute_row_diff_spans(&frame_a.upper_row, &frame_c.upper_row, 0);
    assert!(!spans.is_empty());
    assert!(spans[0].offset >= 14);
    Ok(())
}

#[test]
fn mcu_lcd_and_color_sysex_roundtrip() -> Result<(), ScribbleBridgeError> {
    let text = b"Kick  ";
    let raw_lcd = encode_mcu_lcd_sysex(0x14, 0, text)?;
    let (dev, off, payload) = decode_mcu_lcd_sysex(&raw_lcd)?;
    assert_eq!(dev, 0x14);
    assert_eq!(off, 0);
    assert_eq!(payload, text);

    let colors = [1u8, 2, 3, 4, 5, 6, 7, 0];
    let raw_color = encode_mcu_color_sysex(0x14, &colors)?;
    let (c_dev, decoded_colors) = decode_mcu_color_sysex(&raw_color)?;
    assert_eq!(c_dev, 0x14);
    assert_eq!(decoded_colors.len(), 8);
    assert_eq!(decoded_colors[0], StripColor::Red);
    assert_eq!(decoded_colors[7], StripColor::Black);

    assert!(encode_mcu_lcd_sysex(0x14, 112, b"A").is_err());
    assert!(encode_mcu_lcd_sysex(0x14, 108, b"ABCDE").is_err());
    assert!(encode_mcu_lcd_sysex(0x14, 0, &[0x80]).is_err());
    assert!(encode_mcu_color_sysex(0x14, &[8]).is_err());

    let mut bad_header = raw_lcd.clone();
    bad_header[3] = 0x55;
    assert!(decode_mcu_lcd_sysex(&bad_header).is_err());

    let mut bad_end = raw_color.clone();
    let last = bad_end.len() - 1;
    bad_end[last] = 0x00;
    assert!(decode_mcu_color_sysex(&bad_end).is_err());
    Ok(())
}

#[test]
fn hui_scribble_and_meter_wire_roundtrip() -> Result<(), ScribbleBridgeError> {
    let zone_bytes = *b"VOX1";
    let raw_hui = encode_hui_scribble_sysex(3, zone_bytes)?;
    assert_eq!(raw_hui.len(), 13);
    let (zone, decoded) = decode_hui_scribble_sysex(&raw_hui)?;
    assert_eq!(zone, 3);
    assert_eq!(decoded, zone_bytes);
    assert!(decode_hui_scribble_sysex(&raw_hui[..12]).is_err());

    let mcu_meter = encode_mcu_meter_msg(5, 11)?;
    assert_eq!(decode_mcu_meter_msg(mcu_meter)?, (5, 11));
    let mcu_ov = encode_mcu_meter_msg(2, 0x0E)?;
    assert_eq!(decode_mcu_meter_msg(mcu_ov)?, (2, 0x0E));
    let mcu_clr = encode_mcu_meter_msg(2, 0x0F)?;
    assert_eq!(decode_mcu_meter_msg(mcu_clr)?, (2, 0x0F));
    assert!(encode_mcu_meter_msg(8, 5).is_err());
    assert!(encode_mcu_meter_msg(0, 13).is_err());
    assert!(decode_mcu_meter_msg([0xB0, 0x00]).is_err());

    let hui_l = encode_hui_meter_msg(4, false, 9)?;
    assert_eq!(decode_hui_meter_msg(hui_l)?, (4, false, 9));
    let hui_r = encode_hui_meter_msg(4, true, 12)?;
    assert_eq!(decode_hui_meter_msg(hui_r)?, (4, true, 12));
    assert!(encode_hui_meter_msg(4, false, 13).is_err());
    assert!(decode_hui_meter_msg([0xD0, 0x00, 0x00]).is_err());
    Ok(())
}

#[test]
fn meter_db_curve_and_ballistics_overload_latch() -> Result<(), ScribbleBridgeError> {
    let mut cfg = MeterBallisticsConfig::mcu_broadcast();
    cfg.validate()?;
    assert_eq!(db_to_meter_segment(-70.0, &cfg)?, 0);
    assert_eq!(db_to_meter_segment(-60.0, &cfg)?, 0);
    assert_eq!(db_to_meter_segment(0.0, &cfg)?, 12);
    assert_eq!(db_to_meter_segment(6.0, &cfg)?, 12);
    assert!(db_to_meter_segment(f32::NAN, &cfg).is_err());
    let mid = db_to_meter_segment(-30.0, &cfg)?;
    assert!(mid > 3 && mid < 10);

    cfg.latch_mode = OverloadLatchMode::TimedHoldFrames(2);
    let mut engine = MeterBridgeEngine::new(8, cfg)?;
    let (seg1, _, ov1) = engine.step_channel(0, 0.5, -2.0, 0.05)?;
    assert_eq!(seg1, 12);
    assert!(ov1);
    assert!(engine.left_state(0)?.overload_latched);

    let (_, _, ov2) = engine.step_channel(0, -40.0, -40.0, 0.05)?;
    assert!(ov2);
    let (_, _, ov3) = engine.step_channel(0, -40.0, -40.0, 0.05)?;
    assert!(!ov3);

    let snap = build_meter_snapshot_table(&engine)?;
    assert_eq!(snap.len(), 8);
    assert!(snap[0].1 < 0.0);

    let msgs = engine.collect_meter_messages(SurfaceProtocol::Mcu, true);
    assert_eq!(msgs.len(), 16);
    Ok(())
}

#[test]
fn meter_manual_reset_and_hui_dual_stereo() -> Result<(), ScribbleBridgeError> {
    let mut cfg = MeterBallisticsConfig::mcu_broadcast();
    cfg.latch_mode = OverloadLatchMode::ManualReset;
    cfg.dual_stereo_hui = true;
    let mut engine = MeterBridgeEngine::new(4, cfg)?;
    engine.step_channel(1, 1.0, -6.0, 0.02)?;
    assert!(engine.left_state(1)?.overload_latched);
    engine.step_channel(1, -50.0, -50.0, 0.5)?;
    assert!(engine.left_state(1)?.overload_latched);
    engine.clear_overloads();
    assert!(!engine.left_state(1)?.overload_latched);

    let hui_msgs = engine.collect_meter_messages(SurfaceProtocol::Hui, true);
    assert_eq!(hui_msgs.len(), 8);
    let first_bytes = hui_msgs[0].to_bytes()?;
    assert_eq!(first_bytes.len(), 3);
    assert_eq!(first_bytes[0], 0xA0);
    Ok(())
}

#[test]
fn bridge_full_tick_budgeting_and_bank_scrolling() -> Result<(), ScribbleBridgeError> {
    let names = [
        "Kick", "Snare", "Hat", "Bass", "Gtr1", "Gtr2", "Piano", "Vox", "Pad", "Synth", "BusA",
        "Master",
    ];
    let mut bridge = build_default_mcu_bridge(&names)?;
    assert!(
        bridge
            .register_track(TrackChannelBinding::new(1, "Dup"))
            .is_err()
    );
    assert!(bridge.update_track_param(999, "EQ", "+2dB").is_err());

    bridge.update_track_param(1, "GAIN", "+1.5")?;
    bridge.update_track_automation(1, AutomationState::Write)?;
    bridge.set_track_selected(1, true)?;
    bridge.step_meter_db(0, -3.0, -3.0, 0.05)?;

    let first_tick = bridge.flush_tick(true)?;
    assert!(first_tick.full_refresh_used);
    assert!(first_tick.bytes_used <= 192 || first_tick.messages.len() == 1);
    assert!(!first_tick.messages.is_empty());

    let mut drain_guard = 0usize;
    while bridge.health_report().pending_queue_len > 0 && drain_guard < 16 {
        let step = bridge.flush_tick(false)?;
        assert!(!step.messages.is_empty());
        drain_guard += 1;
    }
    assert_eq!(bridge.health_report().pending_queue_len, 0);

    bridge.bank_page_next();
    assert_eq!(bridge.bank_offset(), 4);
    bridge.bank_page_prev();
    assert_eq!(bridge.bank_offset(), 0);
    bridge.shift_channel_by(2);
    assert_eq!(bridge.bank_offset(), 2);

    bridge.set_row_modes(DisplayRowMode::TrackName, DisplayRowMode::AutomationBadge);
    let cells = bridge.build_current_cells();
    assert_eq!(cells.len(), 8);

    let report = bridge.health_report();
    assert_eq!(report.bound_tracks, 12);
    let summary = format_bridge_summary_zh(&report);
    assert!(summary.contains("协议="));
    assert!(summary.contains("指纹=0x"));
    Ok(())
}

#[test]
fn hui_bridge_tick_and_wire_validation() -> Result<(), ScribbleBridgeError> {
    let mut bridge = ScribbleMeterBridge::new(
        ControlSurfaceProfile::hui_default(),
        BridgeTickConfig::balanced(),
        MeterBallisticsConfig::mcu_broadcast(),
    )?;
    bridge.register_track(TrackChannelBinding::new(1, "Lead Vox"))?;
    bridge.register_track(TrackChannelBinding::new(2, "Bass"))?;
    let tick = bridge.flush_tick(true)?;
    assert!(!tick.messages.is_empty());
    let mut saw_hui_scribble = false;
    for msg in &tick.messages {
        let wire = msg.to_bytes()?;
        assert_eq!(wire.len(), msg.encoded_len());
        if let MidiWireMessage::HuiScribbleWrite { .. } = msg {
            let (zone, _) = decode_hui_scribble_sysex(&wire)?;
            assert!(zone < 8);
            saw_hui_scribble = true;
        }
    }
    assert!(saw_hui_scribble);
    Ok(())
}

#[test]
fn invalid_configs_are_rejected() {
    let mut tick = BridgeTickConfig::balanced();
    tick.max_bytes_per_tick = 8;
    assert!(tick.validate().is_err());

    let mut tick2 = BridgeTickConfig::balanced();
    tick2.max_messages_per_tick = 0;
    assert!(tick2.validate().is_err());

    let mut mcfg = MeterBallisticsConfig::mcu_broadcast();
    mcfg.floor_db = 0.0;
    mcfg.ceiling_db = -10.0;
    assert!(mcfg.validate().is_err());

    let mut mcfg2 = MeterBallisticsConfig::mcu_broadcast();
    mcfg2.attack_db_per_sec = 0.0;
    assert!(mcfg2.validate().is_err());

    let mut mcfg3 = MeterBallisticsConfig::mcu_broadcast();
    mcfg3.decay_db_per_sec = -5.0;
    assert!(mcfg3.validate().is_err());
}

#[test]
fn meter_auto_clear_and_edge_values() -> Result<(), ScribbleBridgeError> {
    let mut cfg = MeterBallisticsConfig::mcu_broadcast();
    cfg.latch_mode = OverloadLatchMode::AutoClear;
    assert_eq!(db_to_meter_segment(f32::NEG_INFINITY, &cfg)?, 0);
    assert_eq!(db_to_meter_segment(f32::INFINITY, &cfg)?, 12);

    let mut engine = MeterBridgeEngine::new(2, cfg)?;
    let (l_seg, r_seg, ov) = engine.step_channel(0, 1.0, 0.2, 0.05)?;
    assert_eq!(l_seg, 12);
    assert_eq!(r_seg, 12);
    assert!(ov);
    assert!(engine.right_state(0)?.overload_latched);

    let (_, _, ov_after) = engine.step_channel(0, -30.0, -30.0, 0.05)?;
    assert!(!ov_after);
    assert!(!engine.left_state(0)?.overload_latched);
    assert!(!engine.right_state(0)?.overload_latched);

    engine.reset_all();
    assert_eq!(engine.left_state(0)?.displayed_db, cfg.floor_db);
    assert_eq!(engine.right_state(0)?.displayed_db, cfg.floor_db);
    assert!(engine.left_state(2).is_err());
    assert!(engine.right_state(2).is_err());
    assert!(engine.step_channel(2, -10.0, -10.0, 0.02).is_err());
    assert!(engine.step_channel(0, -10.0, -10.0, -0.1).is_err());
    assert!(engine.step_channel(0, f32::NAN, -10.0, 0.02).is_err());
    assert!(MeterBridgeEngine::new(0, cfg).is_err());
    Ok(())
}

#[test]
fn row_diff_spans_split_long_runs_and_skip_equal() {
    let prev = vec![b'A'; 56];
    let next = vec![b'B'; 56];
    let spans = compute_row_diff_spans(&prev, &next, 0);
    assert!(spans.len() >= 2);
    for span in &spans {
        assert!(span.data.len() <= 25);
        assert_eq!(span.row_index, 0);
    }
    let empty = compute_row_diff_spans(&prev, &prev, 1);
    assert!(empty.is_empty());
}

#[test]
fn sysex_error_paths_and_wire_lengths() -> Result<(), ScribbleBridgeError> {
    let lcd = MidiWireMessage::McuLcdWrite {
        device_id: 0x14,
        offset: 56,
        bytes: b"Pan C".to_vec(),
    };
    let color = MidiWireMessage::McuColorWrite {
        device_id: 0x14,
        colors: vec![1, 2, 3, 4],
    };
    let hui = MidiWireMessage::HuiScribbleWrite {
        zone: 0,
        bytes: *b"GTR1",
    };
    let m_meter = MidiWireMessage::McuMeterPressure {
        channel: 1,
        level: 7,
    };
    let h_meter = MidiWireMessage::HuiMeterPolyPressure {
        channel: 2,
        is_right: true,
        level: 6,
    };
    for msg in [lcd, color, hui, m_meter, h_meter] {
        let bytes = msg.to_bytes()?;
        assert_eq!(bytes.len(), msg.encoded_len());
    }

    assert!(decode_mcu_lcd_sysex(&[0xF0, 0x00, 0x00]).is_err());
    let mut bad_op = encode_mcu_lcd_sysex(0x14, 0, b"OK")?;
    bad_op[5] = 0x99;
    assert!(decode_mcu_lcd_sysex(&bad_op).is_err());

    let mut bad_c_op = encode_mcu_color_sysex(0x14, &[1, 2])?;
    bad_c_op[5] = 0x12;
    assert!(decode_mcu_color_sysex(&bad_c_op).is_err());

    let mut bad_hui_dev = encode_hui_scribble_sysex(0, *b"TEST")?;
    bad_hui_dev[4] = 0x14;
    assert!(decode_hui_scribble_sysex(&bad_hui_dev).is_err());
    assert!(encode_hui_scribble_sysex(0x80, *b"TEST").is_err());
    assert!(encode_mcu_color_sysex(0x80, &[1]).is_err());
    assert!(encode_mcu_color_sysex(0x14, &[]).is_err());
    Ok(())
}

#[test]
fn strip_cell_builders_and_all_display_row_modes() -> Result<(), ScribbleBridgeError> {
    let cell = StripCell::blank()
        .with_selection(true, true)
        .with_align(TextAlign::Center, TextAlign::Right);
    assert!(cell.selected);
    assert!(cell.inverted);
    assert_eq!(cell.upper_align, TextAlign::Center);
    assert_eq!(cell.lower_align, TextAlign::Right);

    for state in [
        AutomationState::Off,
        AutomationState::Read,
        AutomationState::Touch,
        AutomationState::Latch,
        AutomationState::Write,
    ] {
        assert!(!state.badge().is_empty());
        assert!(!state.label_zh().is_empty());
    }

    let mut tcfg = BridgeTickConfig::balanced();
    tcfg.prefer_lower_row_on_conflict = true;
    tcfg.emit_color_only_on_change = false;
    let mut bridge = ScribbleMeterBridge::new(
        ControlSurfaceProfile::mcu_rgb_default(),
        tcfg,
        MeterBallisticsConfig::mcu_broadcast(),
    )?;
    let mut track = TrackChannelBinding::new(1, "Vocal");
    track.pan_readout = "L25".to_string();
    track.send_readout = "-6dB".to_string();
    track.db_readout = "-3dB".to_string();
    bridge.register_track(track)?;

    for mode in [
        DisplayRowMode::TrackName,
        DisplayRowMode::ParameterName,
        DisplayRowMode::ParameterValue,
        DisplayRowMode::PanReadout,
        DisplayRowMode::SendLevel,
        DisplayRowMode::DbReadout,
        DisplayRowMode::AutomationBadge,
        DisplayRowMode::Blank,
    ] {
        bridge.set_row_modes(mode, DisplayRowMode::TrackName);
        let cells = bridge.build_current_cells();
        assert_eq!(cells.len(), 8);
    }

    bridge.bank_page_prev();
    assert_eq!(bridge.bank_offset(), 0);
    bridge.clear_meter_overloads();
    assert_eq!(bridge.health_report().latched_overloads, 0);
    Ok(())
}
