pub mod calibration;
pub mod feedback_fsm;
pub mod hui_codec;
pub mod mcu_codec;
pub mod osc_codec;
pub mod persistence;
pub mod types;

pub use calibration::{
    MCU_DEFAULT_UNITY_RAW, MCU_FADER_MAX_RAW, UNITY_NORMALIZED, normalized_to_raw,
    raw_to_normalized, validate_curve, within_deadband,
};
pub use feedback_fsm::BidirectionalSurfaceFsm;
pub use hui_codec::{
    HUI_PING_ACK_FRAME, HUI_PING_FRAME, HUI_SYSEX_PREFIX, HuiDecoderState, decode_hui_midi_bytes,
    encode_hui_fader_9bit, encode_hui_handshake_ack, encode_hui_led, encode_hui_ping,
};
pub use mcu_codec::{
    MCU_MAX_STRIPS, MCU_SCRIBBLE_LEN, MCU_STRIP_CHARS, MCU_SYSEX_HEADER,
    build_scribble_diff_frames, decode_mcu_midi_bytes, encode_led_note, encode_pitch_bend_fader,
    format_scribble_7chars,
};
pub use osc_codec::{
    decode_osc_datagram, encode_osc_bundle, encode_osc_message_f32, encode_osc_message_i32,
    encode_osc_message_str,
};
pub use persistence::{export_config_json, import_config_json};
pub use types::{
    FaderCalibrationCurve, HARDWARE_SURFACE_PROTOCOL_EXTRA_KEY, SurfaceControlTarget,
    SurfaceInboundEvent, SurfaceOutboundFrame, SurfaceProtocolConfig, SurfaceProtocolError,
    SurfaceProtocolKind,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn mcu_14bit_calibration_round_trip_within_one_lsb() {
        let curve = FaderCalibrationCurve::default();
        for raw in (0..=MCU_FADER_MAX_RAW).step_by(31) {
            let norm = raw_to_normalized(&curve, raw).unwrap();
            let decoded = normalized_to_raw(&curve, norm).unwrap();
            assert!(
                raw.abs_diff(decoded) <= 1,
                "raw={raw} norm={norm} decoded={decoded}"
            );
        }
    }

    #[test]
    fn mcu_unity_0db_calibration_point_precision() {
        let curve = FaderCalibrationCurve {
            raw_min: 0,
            raw_unity_0db: 12288,
            raw_max: 16383,
            deadband_raw: 2,
            taper_exponent: 1.4,
        };
        let norm = raw_to_normalized(&curve, 12288).unwrap();
        assert!((norm - UNITY_NORMALIZED).abs() < 1e-4);
        assert_eq!(normalized_to_raw(&curve, UNITY_NORMALIZED).unwrap(), 12288);
    }

    #[test]
    fn calibration_rejects_invalid_bounds_and_exponent() {
        let bad_order = FaderCalibrationCurve {
            raw_min: 1000,
            raw_unity_0db: 1000,
            raw_max: 16383,
            deadband_raw: 0,
            taper_exponent: 1.0,
        };
        assert_eq!(
            validate_curve(&bad_order),
            Err(SurfaceProtocolError::CalibrationOutOfRange)
        );
        let bad_max = FaderCalibrationCurve {
            raw_max: 20000,
            ..FaderCalibrationCurve::default()
        };
        assert_eq!(
            validate_curve(&bad_max),
            Err(SurfaceProtocolError::CalibrationOutOfRange)
        );
        let bad_exp = FaderCalibrationCurve {
            taper_exponent: f32::NAN,
            ..FaderCalibrationCurve::default()
        };
        assert_eq!(
            validate_curve(&bad_exp),
            Err(SurfaceProtocolError::CalibrationOutOfRange)
        );
    }

    #[test]
    fn mcu_scribble_strip_emits_minimal_incremental_diff() {
        let mut fsm = BidirectionalSurfaceFsm::new(SurfaceProtocolConfig::default()).unwrap();
        let first = fsm.sync_scribble_strip(2, "VOCAL  ", "-3.2dB ");
        assert_eq!(first.len(), 2);
        let repeat = fsm.sync_scribble_strip(2, "VOCAL  ", "-3.2dB ");
        assert!(repeat.is_empty());
        let diff = fsm.sync_scribble_strip(2, "VOCAL  ", "-2.2dB ");
        assert_eq!(diff.len(), 1);
        match &diff[0] {
            SurfaceOutboundFrame::MidiSysEx(bytes) => {
                assert!(bytes.starts_with(&MCU_SYSEX_HEADER));
                assert_eq!(bytes[6], 56 + 14 + 1);
                assert_eq!(bytes[7], b'2');
                assert_eq!(*bytes.last().unwrap(), 0xF7);
            }
            other => panic!("expected sysex, got {other:?}"),
        }
    }

    #[test]
    fn mcu_pitch_bend_encode_decode_stream() {
        let mut cals = BTreeMap::new();
        cals.insert(0, FaderCalibrationCurve::default());
        let frame = encode_pitch_bend_fader(0, 12288).unwrap();
        let SurfaceOutboundFrame::MidiShort(bytes) = frame else {
            panic!("expected short midi");
        };
        let events = decode_mcu_midi_bytes(&bytes, &cals).unwrap();
        assert_eq!(events.len(), 1);
        match &events[0] {
            SurfaceInboundEvent::FaderMoved {
                strip_index,
                raw_14bit,
                normalized,
            } => {
                assert_eq!(*strip_index, 0);
                assert_eq!(*raw_14bit, 12288);
                assert!((*normalized - 0.75).abs() < 1e-4);
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }

    #[test]
    fn mcu_decoder_handles_vpot_and_truncated_sysex() {
        let cals = BTreeMap::new();
        let events = decode_mcu_midi_bytes(&[0xB0, 0x12, 0x43], &cals).unwrap();
        assert_eq!(
            events,
            vec![SurfaceInboundEvent::EncoderTurned {
                strip_index: 2,
                delta_ticks: -3
            }]
        );
        assert_eq!(
            decode_mcu_midi_bytes(&[0xF0, 0x00, 0x00, 0x66], &cals),
            Err(SurfaceProtocolError::TruncatedSysEx)
        );
    }

    #[test]
    fn hui_handshake_and_timeout_tracking() {
        let config = SurfaceProtocolConfig {
            protocol: SurfaceProtocolKind::ProToolsHui,
            hui_ping_interval_ms: 500,
            ..SurfaceProtocolConfig::default()
        };
        let mut fsm = BidirectionalSurfaceFsm::new(config).unwrap();
        assert!(!fsm.is_hui_online());
        let ack = encode_hui_handshake_ack();
        let SurfaceOutboundFrame::MidiSysEx(sysex) = ack else {
            panic!("expected hui sysex");
        };
        let events = fsm.ingest_midi_bytes(&sysex, 1000).unwrap();
        assert_eq!(
            events,
            vec![SurfaceInboundEvent::HuiPingAck { timestamp_ms: 1000 }]
        );
        assert!(fsm.is_hui_online());
        let _ = fsm.tick_heartbeat(2400);
        assert!(fsm.is_hui_online());
        let ping_frames = fsm.tick_heartbeat(2600);
        assert!(!fsm.is_hui_online());
        assert_eq!(
            ping_frames,
            vec![SurfaceOutboundFrame::MidiShort(HUI_PING_FRAME)]
        );
    }

    #[test]
    fn hui_9bit_fader_msb_lsb_round_trip() {
        let mut state = HuiDecoderState::default();
        let cals = BTreeMap::new();
        let encoded = encode_hui_fader_9bit(3, 10000).unwrap();
        let mut raw = Vec::new();
        for f in encoded {
            if let SurfaceOutboundFrame::MidiShort(b) = f {
                raw.extend_from_slice(&b);
            }
        }
        let events = decode_hui_midi_bytes(&mut state, &raw, 42, &cals).unwrap();
        assert_eq!(events.len(), 1);
        match &events[0] {
            SurfaceInboundEvent::FaderMoved {
                strip_index,
                raw_14bit,
                ..
            } => {
                assert_eq!(*strip_index, 3);
                assert_eq!(*raw_14bit, 10000);
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }

    #[test]
    fn hui_zone_port_valid_and_unsupported() {
        let mut state = HuiDecoderState::default();
        let cals = BTreeMap::new();
        let events =
            decode_hui_midi_bytes(&mut state, &[0xB0, 0x0F, 0x02, 0xB0, 0x2F, 0x42], 10, &cals)
                .unwrap();
        assert_eq!(
            events,
            vec![SurfaceInboundEvent::ButtonPressed {
                target: SurfaceControlTarget::TrackMuteLed { strip_index: 2 },
                pressed: true,
            }]
        );
        let err =
            decode_hui_midi_bytes(&mut state, &[0xB0, 0x0F, 0x7A, 0xB0, 0x2F, 0x49], 11, &cals);
        assert_eq!(
            err,
            Err(SurfaceProtocolError::UnsupportedHuiZone {
                zone: 0x7A,
                port: 0x09
            })
        );
    }

    #[test]
    fn hui_led_encoding_emits_zone_and_port() {
        let frames = encode_hui_led(SurfaceControlTarget::TransportPlay, true);
        assert_eq!(
            frames,
            vec![
                SurfaceOutboundFrame::MidiShort([0xB0, 0x0F, 0x0E]),
                SurfaceOutboundFrame::MidiShort([0xB0, 0x2F, 0x44]),
            ]
        );
    }

    #[test]
    fn osc_f32_i32_str_alignment_and_decode() {
        let SurfaceOutboundFrame::OscDatagram(f32_msg) =
            encode_osc_message_f32("/unbound/strip/1/fader", 0.625)
        else {
            panic!("expected osc datagram");
        };
        assert_eq!(f32_msg.len() % 4, 0);
        let events = decode_osc_datagram(&f32_msg, "/unbound").unwrap();
        assert_eq!(
            events,
            vec![SurfaceInboundEvent::OscParameterWrite {
                address: String::from("/unbound/strip/1/fader"),
                normalized: 0.625,
                bundle_timetag_ntp: None,
            }]
        );

        let SurfaceOutboundFrame::OscDatagram(i32_msg) =
            encode_osc_message_i32("/unbound/strip/2/fader", 8192)
        else {
            panic!("expected osc datagram");
        };
        let events_i = decode_osc_datagram(&i32_msg, "/unbound").unwrap();
        match &events_i[0] {
            SurfaceInboundEvent::OscParameterWrite { normalized, .. } => {
                assert!((*normalized - (8192.0 / 16383.0)).abs() < 1e-4);
            }
            other => panic!("unexpected: {other:?}"),
        }

        let SurfaceOutboundFrame::OscDatagram(str_msg) =
            encode_osc_message_str("/unbound/strip/0/fader", "0.5")
        else {
            panic!("expected osc datagram");
        };
        let events_s = decode_osc_datagram(&str_msg, "/unbound").unwrap();
        assert_eq!(
            events_s,
            vec![SurfaceInboundEvent::OscParameterWrite {
                address: String::from("/unbound/strip/0/fader"),
                normalized: 0.5,
                bundle_timetag_ntp: None,
            }]
        );
    }

    #[test]
    fn osc_nested_bundle_preserves_inner_timetag() {
        let SurfaceOutboundFrame::OscDatagram(m1) =
            encode_osc_message_f32("/unbound/strip/0/fader", 0.25)
        else {
            panic!("expected osc");
        };
        let SurfaceOutboundFrame::OscDatagram(m2) =
            encode_osc_message_f32("/unbound/strip/1/fader", 0.75)
        else {
            panic!("expected osc");
        };
        let SurfaceOutboundFrame::OscDatagram(inner) =
            encode_osc_bundle(0x1122_3344_5566_7788, &[m2])
        else {
            panic!("expected osc");
        };
        let SurfaceOutboundFrame::OscDatagram(outer) =
            encode_osc_bundle(0x0102_0304_0506_0708, &[m1, inner])
        else {
            panic!("expected osc");
        };
        let events = decode_osc_datagram(&outer, "/unbound").unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(
            events[0],
            SurfaceInboundEvent::OscParameterWrite {
                address: String::from("/unbound/strip/0/fader"),
                normalized: 0.25,
                bundle_timetag_ntp: Some(0x0102_0304_0506_0708),
            }
        );
        assert_eq!(
            events[1],
            SurfaceInboundEvent::OscParameterWrite {
                address: String::from("/unbound/strip/1/fader"),
                normalized: 0.75,
                bundle_timetag_ntp: Some(0x1122_3344_5566_7788),
            }
        );
    }

    #[test]
    fn osc_rejects_unaligned_and_unknown_type_tag() {
        assert_eq!(
            decode_osc_datagram(&[1, 2, 3], "/unbound"),
            Err(SurfaceProtocolError::InvalidOscAlignment { byte_len: 3 })
        );
        let mut bad = Vec::new();
        bad.extend_from_slice(b"/a\0\0,b\0\0\0\0\0\0");
        assert_eq!(
            decode_osc_datagram(&bad, ""),
            Err(SurfaceProtocolError::InvalidOscTypeTag(String::from("b")))
        );
    }

    #[test]
    fn fsm_touch_protection_suppresses_host_fader_writeback() {
        let mut fsm = BidirectionalSurfaceFsm::new(SurfaceProtocolConfig::default()).unwrap();
        fsm.ingest_midi_bytes(&[0x90, 0x69, 0x7F], 100).unwrap();
        assert!(fsm.is_strip_touched(1));
        assert!(fsm.sync_host_fader(1, 0.8, 110).is_empty());
        fsm.ingest_midi_bytes(&[0x90, 0x69, 0x00], 500).unwrap();
        assert!(!fsm.is_strip_touched(1));
        assert_eq!(fsm.sync_host_fader(1, 0.8, 510).len(), 1);
    }

    #[test]
    fn fsm_echo_suppression_window_blocks_recent_inbound() {
        let config = SurfaceProtocolConfig {
            echo_suppression_ms: 150,
            ..SurfaceProtocolConfig::default()
        };
        let mut fsm = BidirectionalSurfaceFsm::new(config).unwrap();
        let SurfaceOutboundFrame::MidiShort(bytes) = encode_pitch_bend_fader(0, 8000).unwrap()
        else {
            panic!("expected short midi");
        };
        fsm.ingest_midi_bytes(&bytes, 1000).unwrap();
        assert!(fsm.sync_host_fader(0, 0.4, 1100).is_empty());
        assert_eq!(fsm.sync_host_fader(0, 0.4, 1160).len(), 1);
    }

    #[test]
    fn fsm_osc_echo_suppression_and_deadband() {
        let mut cals = BTreeMap::new();
        cals.insert(
            0,
            FaderCalibrationCurve {
                raw_min: 0,
                raw_unity_0db: 12288,
                raw_max: 16383,
                deadband_raw: 16,
                taper_exponent: 1.0,
            },
        );
        let config = SurfaceProtocolConfig {
            protocol: SurfaceProtocolKind::OpenSoundControl11,
            echo_suppression_ms: 100,
            calibrations: cals,
            ..SurfaceProtocolConfig::default()
        };
        let mut fsm = BidirectionalSurfaceFsm::new(config).unwrap();
        let SurfaceOutboundFrame::OscDatagram(msg) =
            encode_osc_message_f32("/unbound/strip/0/fader", 0.5)
        else {
            panic!("expected osc");
        };
        fsm.ingest_osc_datagram(&msg, 200).unwrap();
        assert!(fsm.sync_host_fader(0, 0.6, 250).is_empty());
        assert_eq!(fsm.sync_host_fader(0, 0.6, 350).len(), 1);
        assert!(fsm.sync_host_fader(0, 0.6001, 500).is_empty());
    }

    #[test]
    fn fsm_sync_host_led_all_protocols() {
        let mut mcu = BidirectionalSurfaceFsm::new(SurfaceProtocolConfig::default()).unwrap();
        assert_eq!(
            mcu.sync_host_led(SurfaceControlTarget::TrackSoloLed { strip_index: 2 }, true),
            vec![SurfaceOutboundFrame::MidiShort([0x90, 0x0A, 0x7F])]
        );
        let mut hui = BidirectionalSurfaceFsm::new(SurfaceProtocolConfig {
            protocol: SurfaceProtocolKind::ProToolsHui,
            ..SurfaceProtocolConfig::default()
        })
        .unwrap();
        assert_eq!(
            hui.sync_host_led(SurfaceControlTarget::TrackMuteLed { strip_index: 1 }, false)
                .len(),
            2
        );
        let mut osc = BidirectionalSurfaceFsm::new(SurfaceProtocolConfig {
            protocol: SurfaceProtocolKind::OpenSoundControl11,
            ..SurfaceProtocolConfig::default()
        })
        .unwrap();
        assert_eq!(
            osc.sync_host_led(SurfaceControlTarget::TransportRecord, true)
                .len(),
            1
        );
    }

    #[test]
    fn deterministic_json_round_trip_for_extra_field() {
        let mut calibrations = BTreeMap::new();
        calibrations.insert(
            7,
            FaderCalibrationCurve {
                raw_min: 10,
                raw_unity_0db: 12000,
                raw_max: 16300,
                deadband_raw: 4,
                taper_exponent: 1.25,
            },
        );
        calibrations.insert(
            0,
            FaderCalibrationCurve {
                raw_min: 0,
                raw_unity_0db: 12288,
                raw_max: 16383,
                deadband_raw: 2,
                taper_exponent: 1.0,
            },
        );
        let config = SurfaceProtocolConfig {
            protocol: SurfaceProtocolKind::ProToolsHui,
            bank_size: 8,
            bank_offset: 16,
            echo_suppression_ms: 180,
            hui_ping_interval_ms: 750,
            osc_address_prefix: String::from("/studio/daw"),
            calibrations,
        };
        let fsm = BidirectionalSurfaceFsm::new(config.clone()).unwrap();
        let json1 = fsm.export_extra_field_json().unwrap();
        let parsed = BidirectionalSurfaceFsm::import_extra_field_json(&json1).unwrap();
        assert_eq!(parsed, config);
        let fsm2 = BidirectionalSurfaceFsm::new(parsed).unwrap();
        let json2 = fsm2.export_extra_field_json().unwrap();
        assert_eq!(json1, json2);
        assert_eq!(
            HARDWARE_SURFACE_PROTOCOL_EXTRA_KEY,
            "hardware_surface_protocol_v1"
        );
    }

    #[test]
    fn malformed_json_rejected_without_panic() {
        assert!(BidirectionalSurfaceFsm::import_extra_field_json("{bad").is_err());
        assert!(
            BidirectionalSurfaceFsm::import_extra_field_json(
                "{\"protocol\":\"unknown\",\"bank_size\":8,\"bank_offset\":0,\"echo_suppression_ms\":100,\"hui_ping_interval_ms\":1000,\"osc_address_prefix\":\"/a\",\"calibrations\":{}}"
            )
            .is_err()
        );
    }

    #[test]
    fn scribble_sanitizes_non_ascii_and_pads() {
        let formatted = format_scribble_7chars("A\nB");
        assert_eq!(formatted, *b"A?B    ");
        let truncated = format_scribble_7chars("123456789");
        assert_eq!(truncated, *b"1234567");
    }
}
