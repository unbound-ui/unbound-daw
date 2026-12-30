use super::*;

#[test]
fn mcu_fader_14bit_roundtrip_and_normalized() {
    let values = [0u16, 1, 127, 128, 4_096, 8_192, 12_345, MCU_FADER_MAX_14BIT];
    for ch in 0..MCU_CHANNEL_COUNT as u8 {
        for &val in &values {
            let msg = McuFaderMessage::new(McuFaderTarget::Channel(ch), val)
                .expect("valid channel fader");
            let encoded = msg.encode().expect("encode fader");
            let decoded = McuFaderMessage::decode(&encoded).expect("decode fader");
            assert_eq!(decoded, msg);
            let via_stream = decode_mcu_message(&encoded).expect("decode via stream");
            assert_eq!(via_stream, McuMessage::Fader(msg));
        }
    }

    for &val in &values {
        let master = McuFaderMessage::new(McuFaderTarget::Master, val).expect("valid master fader");
        let encoded = master.encode().expect("encode master");
        assert_eq!(encoded[0], 0xE8);
        let decoded = McuFaderMessage::decode(&encoded).expect("decode master");
        assert_eq!(decoded, master);

        let n32 = master.normalized_f32();
        let back32 = normalized_f32_to_fader_14bit(n32).expect("f32 back");
        assert_eq!(back32, val);

        let n64 = master.normalized_f64();
        let back64 = normalized_f64_to_fader_14bit(n64).expect("f64 back");
        assert_eq!(back64, val);
    }

    assert_eq!(normalized_f32_to_fader_14bit(-0.5).expect("clamp low"), 0);
    assert_eq!(
        normalized_f32_to_fader_14bit(2.5).expect("clamp high"),
        MCU_FADER_MAX_14BIT
    );
    assert_eq!(
        normalized_f32_to_fader_14bit(f32::NAN),
        Err(McuProtocolError::NonFiniteFloat)
    );
    assert_eq!(
        normalized_f64_to_fader_14bit(f64::INFINITY),
        Err(McuProtocolError::NonFiniteFloat)
    );
    assert_eq!(
        McuFaderMessage::new(McuFaderTarget::Channel(8), 0),
        Err(McuProtocolError::InvalidChannel { channel: 8, max: 7 })
    );
    assert_eq!(
        McuFaderMessage::new(McuFaderTarget::Master, 16_384),
        Err(McuProtocolError::InvalidFaderValue(16_384))
    );
    assert_eq!(
        McuFaderMessage::decode(&[0xE0, 0x80, 0x00]),
        Err(McuProtocolError::InvalidMidiDataByte(0x80))
    );
}

#[test]
fn mcu_vpot_delta_and_led_ring_roundtrip() {
    for ch in 0..MCU_CHANNEL_COUNT as u8 {
        for delta in [-63i8, -12, -1, 1, 7, 63] {
            let msg = McuVPotDelta::new(ch, delta).expect("valid vpot delta");
            let wire = msg.encode().expect("encode vpot delta");
            let decoded = McuVPotDelta::decode(&wire).expect("decode vpot delta");
            assert_eq!(decoded, msg);
            assert_eq!(
                decode_mcu_message(&wire).expect("decode mcu"),
                McuMessage::VPotDelta(msg)
            );
        }
    }
    assert_eq!(
        McuVPotDelta::new(0, 0),
        Err(McuProtocolError::InvalidVPotDelta(0))
    );
    assert_eq!(
        McuVPotDelta::new(0, 64),
        Err(McuProtocolError::InvalidVPotDelta(64))
    );
    assert_eq!(
        McuVPotDelta::new(0, -64),
        Err(McuProtocolError::InvalidVPotDelta(-64))
    );

    let modes = [
        McuVPotLedMode::Single,
        McuVPotLedMode::BoostCut,
        McuVPotLedMode::Wrap,
        McuVPotLedMode::Spread,
    ];
    for ch in 0..MCU_CHANNEL_COUNT as u8 {
        for &mode in &modes {
            for pos in 0..=MCU_VPOT_LED_MAX_POSITION {
                for center in [false, true] {
                    let ring = McuVPotLedRing::new(ch, mode, pos, center).expect("valid ring");
                    let wire = ring.encode().expect("encode ring");
                    let decoded = McuVPotLedRing::decode(&wire).expect("decode ring");
                    assert_eq!(decoded, ring);
                    assert_eq!(
                        decode_mcu_message(&wire).expect("decode mcu"),
                        McuMessage::VPotLedRing(ring)
                    );
                }
            }
        }
    }

    assert_eq!(
        McuVPotLedRing::new(0, McuVPotLedMode::Single, 6, false)
            .expect("ring")
            .segment_mask(),
        1u16 << 5
    );
    assert_eq!(
        McuVPotLedRing::new(0, McuVPotLedMode::Wrap, 4, false)
            .expect("ring")
            .segment_mask(),
        0b000_0000_1111
    );
    assert_eq!(
        McuVPotLedRing::new(0, McuVPotLedMode::BoostCut, 3, false)
            .expect("ring")
            .segment_mask(),
        0b000_0011_1100
    );
    assert_eq!(
        McuVPotLedRing::new(0, McuVPotLedMode::Spread, 2, false)
            .expect("ring")
            .segment_mask(),
        0b000_0111_0000
    );
    assert_eq!(
        McuVPotLedRing::new(0, McuVPotLedMode::Single, 12, false),
        Err(McuProtocolError::InvalidVPotLedPosition(12))
    );
}

#[test]
fn mcu_lcd_56x2_sysex_roundtrip_and_sanitization() {
    let mut display = McuLcdDisplay::new_blank();
    display
        .set_channel_cell(0, 0, "Drums\n\x07")
        .expect("set ch 0");
    display
        .set_channel_cell(0, 1, "BassLongNameExceeding7")
        .expect("set ch 1");
    display
        .set_channel_cell(1, 0, "-6.0dB")
        .expect("set row 1 ch 0");
    display
        .set_channel_cell(1, 7, "中文OK")
        .expect("set row 1 ch 7");

    let full_sysex = display.encode_full_sysex().expect("encode full lcd");
    assert!(full_sysex.starts_with(&MCU_SYSEX_LCD_HEADER));
    assert_eq!(full_sysex.last().copied(), Some(MCU_SYSEX_END));
    assert_eq!(full_sysex.len(), 6 + 1 + MCU_LCD_TOTAL_CELLS + 1);

    let decoded = McuLcdWrite::decode(&full_sysex).expect("decode full lcd");
    assert_eq!(decoded.offset, 0);
    assert_eq!(decoded.text.len(), MCU_LCD_TOTAL_CELLS);

    let mut rebuilt = McuLcdDisplay::new_blank();
    rebuilt.apply_write(&decoded).expect("apply write");
    assert_eq!(rebuilt, display);
    assert_eq!(&rebuilt.row_str(0).expect("row 0")[0..7], "Drums  ");
    assert_eq!(&rebuilt.row_str(0).expect("row 0")[7..14], "BassLon");
    assert_eq!(&rebuilt.row_str(1).expect("row 1")[49..56], "  OK   ");

    let row1_sysex = display.encode_row_sysex(1).expect("row 1 sysex");
    let decoded_row1 = McuLcdWrite::decode(&row1_sysex).expect("decode row 1");
    assert_eq!(decoded_row1.offset, 56);
    assert_eq!(decoded_row1.text.len(), 56);

    assert_eq!(
        McuLcdWrite::decode(&[0xF0, 0x00, 0x00, 0x66, 0x14, 0x11, 0x00, 0xF7]),
        Err(McuProtocolError::InvalidSysExFrame)
    );
    assert_eq!(
        McuLcdWrite::decode(&[0xF0, 0x00, 0x00, 0x66, 0x14, 0x12, 112, 0x41, 0xF7]),
        Err(McuProtocolError::InvalidLcdBounds {
            offset: 112,
            len: 1
        })
    );
    assert_eq!(
        McuLcdWrite::decode(&[0xF0, 0x00, 0x00, 0x66, 0x14, 0x12, 0x00, 0x80, 0xF7]),
        Err(McuProtocolError::InvalidMidiDataByte(0x80))
    );
}

#[test]
fn mcu_transport_leds_and_timecode_roundtrip() {
    let transport_buttons = [
        McuTransportButton::Marker,
        McuTransportButton::Nudge,
        McuTransportButton::Cycle,
        McuTransportButton::Drop,
        McuTransportButton::Replace,
        McuTransportButton::Click,
        McuTransportButton::SoloGlobal,
        McuTransportButton::Rewind,
        McuTransportButton::FastForward,
        McuTransportButton::Stop,
        McuTransportButton::Play,
        McuTransportButton::Record,
    ];
    for btn in transport_buttons {
        for state in [McuLedState::Off, McuLedState::Blink, McuLedState::On] {
            let msg = McuLedMessage {
                button: McuButton::Transport(btn),
                state,
            };
            let wire = msg.encode().expect("encode transport led");
            assert_eq!(McuLedMessage::decode(&wire).expect("decode led"), msg);
        }
        for pressed in [false, true] {
            let ev = McuButtonEvent {
                button: McuButton::Transport(btn),
                pressed,
            };
            let wire = ev.encode().expect("encode btn");
            assert_eq!(McuButtonEvent::decode(&wire).expect("decode btn"), ev);
        }
    }

    let blink_wire = McuLedMessage {
        button: McuButton::Transport(McuTransportButton::Play),
        state: McuLedState::Blink,
    }
    .encode()
    .expect("blink");
    assert_eq!(
        McuButtonEvent::decode(&blink_wire),
        Err(McuProtocolError::InvalidLedVelocity(0x01))
    );

    let channel_kinds = [
        McuChannelButtonKind::RecArm,
        McuChannelButtonKind::Solo,
        McuChannelButtonKind::Mute,
        McuChannelButtonKind::Select,
        McuChannelButtonKind::VPotPress,
        McuChannelButtonKind::FaderTouch,
    ];
    for ch in 0..MCU_CHANNEL_COUNT as u8 {
        for kind in channel_kinds {
            let msg = McuLedMessage {
                button: McuButton::Channel { channel: ch, kind },
                state: McuLedState::On,
            };
            let wire = msg.encode().expect("encode ch led");
            assert_eq!(McuLedMessage::decode(&wire).expect("decode ch led"), msg);
        }
    }

    let tc = McuTimecodeDisplay::from_left_to_right("0123456789", 0b00_0101_0100)
        .expect("valid timecode");
    let stream = tc.encode_stream().expect("encode timecode stream");
    let decoded = decode_mcu_stream(&stream).expect("decode timecode stream");
    assert_eq!(decoded.len(), MCU_TIMECODE_DIGITS);

    let mut rebuilt = McuTimecodeDisplay::default();
    for msg in decoded {
        let McuMessage::TimecodeDigit(d) = msg else {
            panic!("expected timecode digit");
        };
        rebuilt.apply_digit(d).expect("apply digit");
    }
    assert_eq!(rebuilt, tc);
    assert_eq!(rebuilt.to_left_to_right_string(), "0123456789");
}

#[test]
fn mcu_concatenated_stream_roundtrip() {
    let messages = vec![
        McuMessage::Fader(McuFaderMessage::new(McuFaderTarget::Channel(2), 10_000).expect("f")),
        McuMessage::VPotDelta(McuVPotDelta::new(3, -5).expect("v")),
        McuMessage::VPotLedRing(
            McuVPotLedRing::new(3, McuVPotLedMode::BoostCut, 8, true).expect("r"),
        ),
        McuMessage::LcdWrite(McuLcdWrite::new_padded(0, "Vocals", 7).expect("l")),
        McuMessage::Led(McuLedMessage {
            button: McuButton::Transport(McuTransportButton::Record),
            state: McuLedState::Blink,
        }),
        McuMessage::TimecodeDigit(McuTimecodeDigit::new(9, 'A', true).expect("t")),
    ];

    let mut stream = Vec::new();
    for m in &messages {
        stream.extend_from_slice(&encode_mcu_message(m).expect("encode"));
    }
    let decoded = decode_mcu_stream(&stream).expect("decode stream");
    assert_eq!(decoded, messages);
}

#[test]
fn osc_1_0_messages_all_type_tags_and_timetag() {
    let msg = OscMessage::new(
        "/mixer/track/1/state",
        vec![
            OscArg::Int32(-42),
            OscArg::Float32(0.75),
            OscArg::String(String::from("Lead Vocal")),
            OscArg::Blob(vec![0xDE, 0xAD, 0xBE, 0xEF, 0x01]),
            OscArg::True,
            OscArg::False,
            OscArg::Nil,
            OscArg::String(String::new()),
            OscArg::Blob(Vec::new()),
        ],
    );
    let pkt = OscPacket::Message(msg.clone());
    let wire = encode_osc_packet(&pkt).expect("encode osc msg");
    assert_eq!(wire.len() % 4, 0);
    let decoded = decode_osc_packet(&wire).expect("decode osc msg");
    assert_eq!(decoded, pkt);

    let tt = OscTimetag::new(3_900_000_000, 0x8000_0000);
    assert!(!tt.is_immediate());
    assert_eq!(OscTimetag::from_be_bytes(tt.to_be_bytes()), tt);
    assert!(OscTimetag::IMMEDIATE.is_immediate());
    assert_eq!(OscTimetag::IMMEDIATE.to_u64(), 1);

    let osc11_pkt = OscPacket::Message(OscMessage::new("/sync/pulse", vec![OscArg::Impulse]));
    assert_eq!(
        encode_osc_packet(&osc11_pkt),
        Err(OscProtocolError::UnsupportedTypeTag('I'))
    );
    let wire11 =
        encode_osc_packet_with_config(&osc11_pkt, OscCodecConfig::osc_1_1()).expect("encode 1.1");
    assert_eq!(
        decode_osc_packet(&wire11),
        Err(OscProtocolError::UnsupportedTypeTag('I'))
    );
    let dec11 =
        decode_osc_packet_with_config(&wire11, OscCodecConfig::osc_1_1()).expect("decode 1.1");
    assert_eq!(dec11, osc11_pkt);
}

#[test]
fn osc_nested_bundles_and_strict_bounds() {
    let inner = OscPacket::Bundle(OscBundle::new(
        OscTimetag::new(100, 200),
        vec![
            OscPacket::Message(OscMessage::new("/ch/1/fader", vec![OscArg::Float32(0.5)])),
            OscPacket::Message(OscMessage::new("/ch/1/mute", vec![OscArg::True])),
        ],
    ));
    let outer = OscPacket::Bundle(OscBundle::new(
        OscTimetag::IMMEDIATE,
        vec![
            inner,
            OscPacket::Message(OscMessage::new("/transport/play", vec![OscArg::Int32(1)])),
        ],
    ));

    let wire = encode_osc_packet(&outer).expect("encode nested bundle");
    let decoded = decode_osc_packet(&wire).expect("decode nested bundle");
    assert_eq!(decoded, outer);

    let mut deep = OscPacket::Message(OscMessage::new("/leaf", vec![OscArg::Int32(7)]));
    for _ in 0..20 {
        deep = OscPacket::Bundle(OscBundle::new(OscTimetag::IMMEDIATE, vec![deep]));
    }
    assert_eq!(
        encode_osc_packet(&deep),
        Err(OscProtocolError::BundleDepthExceeded(
            DEFAULT_MAX_OSC_BUNDLE_DEPTH
        ))
    );

    let mut raw_deep =
        encode_osc_packet(&OscPacket::Message(OscMessage::new("/x", vec![]))).expect("leaf");
    for _ in 0..80 {
        let mut next = Vec::with_capacity(20 + raw_deep.len());
        next.extend_from_slice(OSC_BUNDLE_HEADER);
        next.extend_from_slice(&OscTimetag::IMMEDIATE.to_be_bytes());
        next.extend_from_slice(&(raw_deep.len() as i32).to_be_bytes());
        next.extend_from_slice(&raw_deep);
        raw_deep = next;
    }
    assert_eq!(
        decode_osc_packet(&raw_deep),
        Err(OscProtocolError::BundleDepthExceeded(
            DEFAULT_MAX_OSC_BUNDLE_DEPTH
        ))
    );

    assert_eq!(decode_osc_packet(&[]), Err(OscProtocolError::EmptyPacket));
    assert_eq!(
        decode_osc_packet(&[b'/', b'a', 0]),
        Err(OscProtocolError::UnalignedPacket(3))
    );
    assert_eq!(
        decode_osc_packet(&[b'/', b'a', 0, 1]),
        Err(OscProtocolError::NonZeroPadding { offset: 3, byte: 1 })
    );
    assert_eq!(
        decode_osc_packet(b"no_slash\0\0\0\0"),
        Err(OscProtocolError::InvalidAddress(String::from("no_slash")))
    );
    assert_eq!(
        decode_osc_packet(b"#bundle\0\0\0\0\0\0\0\0\x01\xFF\xFF\xFF\xFC"),
        Err(OscProtocolError::InvalidSignedLength(-4))
    );
    assert_eq!(
        decode_osc_packet(b"#bundle\0\0\0\0\0\0\0\0\x01\x00\x00\x00\x05\0\0\0\0"),
        Err(OscProtocolError::InvalidBundleElementSize(5))
    );
    assert_eq!(
        decode_osc_packet(b"#bundle\0\0\0\0\0\0\0\0\x01\x7F\xFF\xFF\xFC\0\0\0\0"),
        Err(OscProtocolError::TruncatedBuffer {
            offset: 20,
            needed: 0x7FFF_FFFC,
            remaining: 4,
        })
    );
}

#[test]
fn osc_address_pattern_wildcard_and_dos_safety() {
    let star_all_in_seg = concat!("/track/", "*", "/gain");
    assert_eq!(
        osc_address_matches(star_all_in_seg, "/track/12/gain"),
        Ok(true)
    );
    assert_eq!(
        osc_address_matches(star_all_in_seg, concat!("/track/", "/gain")),
        Ok(true)
    );
    assert_eq!(
        osc_address_matches(star_all_in_seg, "/track/1/sub/gain"),
        Ok(false)
    );

    assert_eq!(osc_address_matches("/ch/?/mute", "/ch/7/mute"), Ok(true));
    assert_eq!(osc_address_matches("/ch/?/mute", "/ch/12/mute"), Ok(false));
    assert_eq!(osc_address_matches("/ch/[1-8]/pan", "/ch/4/pan"), Ok(true));
    assert_eq!(osc_address_matches("/ch/[1-8]/pan", "/ch/9/pan"), Ok(false));
    assert_eq!(osc_address_matches("/ch/[!0-7]/pan", "/ch/8/pan"), Ok(true));
    assert_eq!(
        osc_address_matches("/ch/[!0-7]/pan", "/ch/3/pan"),
        Ok(false)
    );
    assert_eq!(
        osc_address_matches("/{mixer,bus}/[1-4]/{gain,pan,mute}", "/bus/3/pan"),
        Ok(true)
    );
    assert_eq!(
        osc_address_matches("/{mixer,bus}/[1-4]/{gain,pan,mute}", "/aux/3/pan"),
        Ok(false)
    );
    assert_eq!(osc_address_matches("/{a,{b,c}}/end", "/c/end"), Ok(true));

    let many_stars = format!("{}{}z", "/", "*".repeat(64));
    let long_addr = format!("/{}", "a".repeat(256));
    assert_eq!(osc_address_matches(&many_stars, &long_addr), Ok(false));

    let exp_pattern = format!("/{}{}", "{a,aa}".repeat(24), "b");
    let exp_addr = format!("/{}", "a".repeat(48));
    assert_eq!(osc_address_matches(&exp_pattern, &exp_addr), Ok(false));

    assert_eq!(
        OscAddressMatcher::compile("").err(),
        Some(OscPatternError::EmptyPattern)
    );
    assert_eq!(
        OscAddressMatcher::compile("track/1").err(),
        Some(OscPatternError::MissingLeadingSlash)
    );
    assert_eq!(
        OscAddressMatcher::compile("/[a-z").err(),
        Some(OscPatternError::UnclosedCharClass(1))
    );
    assert_eq!(
        OscAddressMatcher::compile("/[]").err(),
        Some(OscPatternError::EmptyCharClass(1))
    );
    assert_eq!(
        OscAddressMatcher::compile("/[z-a]").err(),
        Some(OscPatternError::InvalidCharRange {
            start: 'z',
            end: 'a'
        })
    );
    assert_eq!(
        OscAddressMatcher::compile("/{a,b").err(),
        Some(OscPatternError::UnclosedBraceGroup(1))
    );
    assert_eq!(
        OscAddressMatcher::compile("/a}").err(),
        Some(OscPatternError::UnmatchedClosingBrace(2))
    );
}

#[test]
fn deterministic_malformed_fuzz_zero_panic() {
    let mut seed = 0x5EED_CAFE_1234_5678u64;
    let mut next_u8 = || -> u8 {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 32) as u8
    };

    for case in 0..400usize {
        let len = (case % 64) + 1;
        let mut buf = Vec::with_capacity(len);
        for _ in 0..len {
            buf.push(next_u8());
        }
        let _ = decode_mcu_message(&buf);
        let _ = decode_mcu_stream(&buf);
        let _ = decode_osc_packet(&buf);
    }

    let valid_osc = encode_osc_packet(&OscPacket::Bundle(OscBundle::new(
        OscTimetag::IMMEDIATE,
        vec![OscPacket::Message(OscMessage::new(
            "/fuzz/target",
            vec![
                OscArg::Int32(99),
                OscArg::String(String::from("abc")),
                OscArg::Blob(vec![1, 2, 3]),
            ],
        ))],
    )))
    .expect("valid osc");

    for trunc_len in 0..valid_osc.len() {
        let res = decode_osc_packet(&valid_osc[..trunc_len]);
        if trunc_len == 16 {
            assert_eq!(
                res,
                Ok(OscPacket::Bundle(OscBundle::new(
                    OscTimetag::IMMEDIATE,
                    Vec::new()
                )))
            );
        } else {
            assert!(res.is_err(), "expected error at trunc_len={trunc_len}");
        }
    }
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("mcu_osc_protocol");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let star_slash = concat!("*", "/");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(
            !content.contains(star_slash),
            "block comment end in {:?}",
            path
        );
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden macro_t in {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden macro_ui in {:?}",
                path
            );
        }
    }
    assert!(checked_files >= 6, "expected at least 6 .rs files");
}
