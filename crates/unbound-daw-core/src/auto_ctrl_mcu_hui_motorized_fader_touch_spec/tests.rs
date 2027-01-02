use super::{
    AutomationMode, AutomationWritePhase, ChannelAutomationEngine, ControlProtocol,
    ControlSurfaceCoordinator, DecodedFaderEvent, FaderDb, FaderError, FaderSmoother, FaderTaper,
    FaderTarget, GlideCurve, HuiCodec, McuCodec, MidiMessage, MotorProtectionConfig,
    MotorSuppressionReason, PhysicalStripRef, SurfaceTopology, SurfaceUnitDescriptor,
    SurfaceUnitRole, TouchState, encode_motor_messages,
};
use std::collections::BTreeMap;

fn dual_topology(total_tracks: usize) -> Result<SurfaceTopology, FaderError> {
    SurfaceTopology::new(
        vec![
            SurfaceUnitDescriptor {
                unit_index: 0,
                role: SurfaceUnitRole::Main,
                protocol: ControlProtocol::Mcu,
                has_master_fader: true,
                label: String::from("主控台 MCU"),
            },
            SurfaceUnitDescriptor {
                unit_index: 1,
                role: SurfaceUnitRole::Extender,
                protocol: ControlProtocol::Hui,
                has_master_fader: false,
                label: String::from("扩展台 HUI-1"),
            },
        ],
        total_tracks,
        Some(total_tracks - 1),
    )
}

#[test]
fn test_mcu_14bit_pitch_bend_and_touch_roundtrip() {
    for ch in 0..8u8 {
        let target = FaderTarget::ChannelStrip(ch);
        for &raw in &[0u16, 1, 127, 128, 8192, 12288, 16383] {
            let enc = McuCodec::encode_fader(target, raw);
            assert!(enc.is_ok());
            if let Ok(msg) = enc {
                assert_eq!(msg.status, 0xE0 | ch);
                assert_eq!(
                    McuCodec::decode(msg),
                    Ok(Some(DecodedFaderEvent::FaderMoved {
                        target,
                        raw_14bit: raw,
                    }))
                );
            }
        }
        if let Ok(msg) = McuCodec::encode_touch(target, TouchState::Touched) {
            assert_eq!(msg.to_bytes(), [0x90, 104 + ch, 0x7F]);
            assert_eq!(
                McuCodec::decode(msg),
                Ok(Some(DecodedFaderEvent::TouchChanged {
                    target,
                    state: TouchState::Touched,
                }))
            );
        }
        if let Ok(msg) = McuCodec::encode_touch(target, TouchState::Released) {
            assert_eq!(msg.to_bytes(), [0x90, 104 + ch, 0x00]);
            assert_eq!(
                McuCodec::decode(msg),
                Ok(Some(DecodedFaderEvent::TouchChanged {
                    target,
                    state: TouchState::Released,
                }))
            );
        }
    }
    if let Ok(msg) = McuCodec::encode_fader(FaderTarget::Master, 12288) {
        assert_eq!(msg.status, 0xE8);
        assert_eq!(
            McuCodec::decode(msg),
            Ok(Some(DecodedFaderEvent::FaderMoved {
                target: FaderTarget::Master,
                raw_14bit: 12288,
            }))
        );
    }
    if let Ok(msg) = MidiMessage::note_off(0, 112, 0) {
        assert_eq!(
            McuCodec::decode(msg),
            Ok(Some(DecodedFaderEvent::TouchChanged {
                target: FaderTarget::Master,
                state: TouchState::Released,
            }))
        );
    }
}

#[test]
fn test_hui_dual_cc_and_zone_touch_roundtrip() {
    let mut codec = HuiCodec::default();
    if let Ok([msb, lsb]) = HuiCodec::encode_fader(3, 13_456) {
        assert_eq!(msb.data1, 0x03);
        assert_eq!(lsb.data1, 0x23);
        assert_eq!(codec.decode(msb), Ok(None));
        assert_eq!(
            codec.decode(lsb),
            Ok(Some(DecodedFaderEvent::FaderMoved {
                target: FaderTarget::ChannelStrip(3),
                raw_14bit: 13_456,
            }))
        );
    }
    if let Ok([z, p]) = HuiCodec::encode_touch(5, TouchState::Touched) {
        assert_eq!(codec.decode(z), Ok(None));
        assert_eq!(
            codec.decode(p),
            Ok(Some(DecodedFaderEvent::TouchChanged {
                target: FaderTarget::ChannelStrip(5),
                state: TouchState::Touched,
            }))
        );
    }
    if let Ok([z, p]) = HuiCodec::encode_touch(5, TouchState::Released) {
        assert_eq!(codec.decode(z), Ok(None));
        assert_eq!(
            codec.decode(p),
            Ok(Some(DecodedFaderEvent::TouchChanged {
                target: FaderTarget::ChannelStrip(5),
                state: TouchState::Released,
            }))
        );
    }
    codec.reset();
    assert!(MidiMessage::from_bytes([0x10, 0x00, 0x00]).is_err());
}

#[test]
fn test_logarithmic_db_taper_monotonic_and_roundtrip() {
    let taper = FaderTaper::standard_mcu_hui();
    assert_eq!(taper.unity_raw(), 12_287);
    assert_eq!(taper.raw_to_db(0), Ok(FaderDb::NegInf));
    assert_eq!(taper.raw_to_db(16), Ok(FaderDb::NegInf));
    assert_eq!(taper.db_to_raw(FaderDb::NegInf), Ok(0));
    assert!(
        matches!(taper.raw_to_db(16_383), Ok(FaderDb::Decibels(v)) if (v - 10.0).abs() < 1.0e-4)
    );

    let mut prev = -1000.0;
    for raw in (32..=16_383).step_by(256) {
        if let Ok(FaderDb::Decibels(db)) = taper.raw_to_db(raw) {
            assert!(db > prev);
            prev = db;
            if let Ok(back) = taper.db_to_raw(FaderDb::Decibels(db)) {
                assert!(back.abs_diff(raw) <= 2);
            }
        }
    }
    assert!((FaderDb::Decibels(0.0).to_linear_gain() - 1.0).abs() < 1.0e-9);
    assert!((FaderDb::NegInf.to_linear_gain()).abs() < 1.0e-9);
}

#[test]
fn test_touch_mode_write_and_smooth_return_to_automation() {
    let taper = FaderTaper::standard_mcu_hui();
    if let Ok(mut eng) =
        ChannelAutomationEngine::new(0, 12_287, taper, MotorProtectionConfig::default())
    {
        eng.set_mode(AutomationMode::Touch, 0);
        eng.set_transport_playing(true);
        assert!(matches!(
            eng.on_touch_changed(TouchState::Touched, 12_287, 20),
            Ok(s) if s.phase == AutomationWritePhase::Writing
                && s.suppression == MotorSuppressionReason::UserTouching
                && s.motor_target_raw.is_none()
        ));
        assert!(matches!(
            eng.on_fader_input(14_000, 12_287, 40),
            Ok(s) if s.write_automation_raw == Some(14_000) && s.effective_raw == 14_000
        ));
        assert!(matches!(
            eng.on_touch_changed(TouchState::Released, 12_287, 100),
            Ok(s) if s.phase == AutomationWritePhase::ReturningToAutomation
                && s.suppression == MotorSuppressionReason::TouchReleaseDebounce
        ));
        assert!(matches!(
            eng.on_playback_tick(12_287, 240),
            Ok(s) if s.effective_raw < 14_000 && s.effective_raw > 12_287 && s.motor_target_raw.is_some()
        ));
        assert!(matches!(
            eng.on_playback_tick(12_287, 400),
            Ok(s) if s.effective_raw == 12_287 && s.phase == AutomationWritePhase::Idle
        ));
    }
}

#[test]
fn test_latch_mode_holds_value_until_stop_or_clear() {
    let taper = FaderTaper::standard_mcu_hui();
    if let Ok(mut eng) =
        ChannelAutomationEngine::new(1, 10_000, taper, MotorProtectionConfig::default())
    {
        eng.set_mode(AutomationMode::Latch, 0);
        eng.set_transport_playing(true);
        assert!(
            eng.on_touch_changed(TouchState::Touched, 10_000, 20)
                .is_ok()
        );
        assert!(eng.on_fader_input(13_500, 10_000, 30).is_ok());
        assert!(matches!(
            eng.on_touch_changed(TouchState::Released, 10_000, 50),
            Ok(s) if s.phase == AutomationWritePhase::Latched
        ));
        assert!(matches!(
            eng.on_playback_tick(9_000, 200),
            Ok(s) if s.effective_raw == 13_500 && s.write_automation_raw == Some(13_500)
        ));
        assert!(eng.clear_latch(9_000, 250).is_ok());
        assert_eq!(eng.phase, AutomationWritePhase::ReturningToAutomation);
        eng.set_transport_playing(false);
        assert_eq!(eng.phase, AutomationWritePhase::Idle);
    }
}

#[test]
fn test_trim_mode_applies_relative_db_offset_over_playback() {
    let taper = FaderTaper::standard_mcu_hui();
    let unity = taper.unity_raw();
    if let Ok(mut eng) =
        ChannelAutomationEngine::new(2, unity, taper, MotorProtectionConfig::default())
    {
        eng.set_mode(AutomationMode::Trim, 0);
        eng.set_transport_playing(true);
        assert!(eng.on_touch_changed(TouchState::Touched, unity, 20).is_ok());
        if let Ok(plus_3) = taper.db_to_raw(FaderDb::Decibels(3.0)) {
            assert!(eng.on_fader_input(plus_3, unity, 30).is_ok());
            assert!((eng.trim_offset_db - 3.0).abs() < 0.05);
        }
        if let Ok(minus_6) = taper.db_to_raw(FaderDb::Decibels(-6.0)) {
            assert!(matches!(
                eng.on_playback_tick(minus_6, 120),
                Ok(s) if matches!(s.effective_db, FaderDb::Decibels(db) if (db + 3.0).abs() < 0.1)
                    && s.write_automation_raw.is_some()
            ));
        }
    }
}

#[test]
fn test_write_mode_overwrites_without_touch_and_suppresses_motor() {
    let taper = FaderTaper::standard_mcu_hui();
    if let Ok(mut eng) =
        ChannelAutomationEngine::new(3, 12_000, taper, MotorProtectionConfig::default())
    {
        eng.set_mode(AutomationMode::Write, 0);
        eng.set_transport_playing(true);
        assert!(matches!(
            eng.on_playback_tick(6_000, 100),
            Ok(s) if s.effective_raw == 12_000
                && s.write_automation_raw == Some(12_000)
                && s.motor_target_raw.is_none()
                && s.suppression == MotorSuppressionReason::ActiveWritePass
        ));
    }
}

#[test]
fn test_motor_suppression_echo_loop_and_resistance_protection() {
    let taper = FaderTaper::standard_mcu_hui();
    if let Ok(mut eng) =
        ChannelAutomationEngine::new(4, 10_000, taper, MotorProtectionConfig::default())
    {
        eng.record_motor_sent(10_500, 1_000);
        assert!(matches!(
            eng.on_fader_input(10_510, 10_500, 1_020),
            Ok(s) if s.suppression == MotorSuppressionReason::EchoGuardWindow
                && s.diagnostic.as_ref().is_some_and(|d| d.code == "ECHO_LOOP_SUPPRESSED")
        ));
        assert!(matches!(
            eng.on_fader_input(9_000, 10_500, 1_030),
            Ok(s) if s.suppression == MotorSuppressionReason::UserTouching
                && s.diagnostic.as_ref().is_some_and(|d| d.code == "MOTOR_RESISTANCE_DETECTED")
        ));
        assert!(matches!(
            eng.on_playback_tick(11_000, 1_004),
            Ok(s) if s.motor_target_raw.is_none() && s.suppression == MotorSuppressionReason::RateLimited
        ));
        assert!(matches!(
            eng.on_playback_tick(10_510, 1_050),
            Ok(s) if s.motor_target_raw.is_none() && s.suppression == MotorSuppressionReason::DeadbandFiltered
        ));
    }
}

#[test]
fn test_multi_extender_bank_shift_and_master_mapping() {
    if let Ok(mut topo) = dual_topology(24) {
        assert_eq!(topo.visible_strip_count(), 16);
        assert_eq!(topo.max_bank_offset(), 8);
        assert_eq!(
            topo.resolve_track_for_strip(0, FaderTarget::ChannelStrip(0)),
            Ok(Some(0))
        );
        assert_eq!(
            topo.resolve_track_for_strip(1, FaderTarget::ChannelStrip(7)),
            Ok(Some(15))
        );
        assert_eq!(
            topo.resolve_track_for_strip(0, FaderTarget::Master),
            Ok(Some(23))
        );

        assert_eq!(topo.shift_bank(1), 8);
        assert_eq!(
            topo.resolve_track_for_strip(0, FaderTarget::ChannelStrip(0)),
            Ok(Some(8))
        );
        assert_eq!(
            topo.resolve_track_for_strip(1, FaderTarget::ChannelStrip(7)),
            Ok(Some(23))
        );
        assert_eq!(
            topo.resolve_strip_for_track(23),
            Some(PhysicalStripRef {
                unit_index: 0,
                target: FaderTarget::Master,
            })
        );
        assert_eq!(
            topo.resolve_strip_for_track(9),
            Some(PhysicalStripRef {
                unit_index: 0,
                target: FaderTarget::ChannelStrip(1),
            })
        );
        assert_eq!(topo.shift_bank(-1), 0);
    }
}

#[test]
fn test_coordinator_end_to_end_mcu_and_hui_bank_refresh() {
    if let Ok(topo) = dual_topology(24) {
        if let Ok(mut coord) = ControlSurfaceCoordinator::new(
            topo,
            FaderTaper::standard_mcu_hui(),
            MotorProtectionConfig::default(),
        ) {
            coord.set_transport_playing(true);
            if let Ok(eng) = coord.track_engine_mut(0) {
                eng.set_mode(AutomationMode::Touch, 0);
            }
            let mut playback = BTreeMap::new();
            for t in 0..24 {
                playback.insert(t, 4_000 + (t as u16) * 400);
            }
            if let Ok(msg) =
                McuCodec::encode_touch(FaderTarget::ChannelStrip(0), TouchState::Touched)
            {
                assert!(matches!(
                    coord.process_incoming_midi(0, msg, &playback, 50),
                    Ok(Some(s)) if s.suppression == MotorSuppressionReason::UserTouching
                ));
            }
            if let Ok(outputs) = coord.sync_visible(&playback, 100, false) {
                assert!(
                    !outputs
                        .iter()
                        .any(|o| o.unit_index == 0 && o.target == FaderTarget::ChannelStrip(0))
                );
                assert!(
                    outputs
                        .iter()
                        .any(|o| o.unit_index == 1 && o.messages.len() == 2)
                );
                assert!(
                    outputs
                        .iter()
                        .any(|o| o.unit_index == 0 && o.target == FaderTarget::Master)
                );
            }
            assert!(
                matches!(coord.shift_bank_and_refresh(1, &playback, 200), Ok(v) if !v.is_empty())
            );
            assert_eq!(coord.topology.bank_offset, 8);
            assert!(coord.return_all_visible_to_unity(300).is_ok());
            assert!(coord.shift_bank_and_refresh(-1, &playback, 400).is_ok());
            assert!(!coord.diagnostics.is_empty());
        }
    }
}

#[test]
fn test_fader_smoother_curves_converge() {
    for curve in [
        GlideCurve::Linear,
        GlideCurve::EaseOutCubic,
        GlideCurve::SCurve,
    ] {
        let mut smoother = FaderSmoother::default();
        assert!(smoother.start_glide(2_000, 12_287, 100, 200, curve).is_ok());
        assert!(smoother.is_active());
        assert!(matches!(smoother.sample(200), Some(v) if v > 2_000 && v < 12_287));
        assert_eq!(smoother.sample(300), Some(12_287));
        assert!(!smoother.is_active());
    }
}

#[test]
fn test_chinese_error_and_diagnostic_messages() {
    let errors = [
        FaderError::OutOfRange("通道索引", 12, "0..=8"),
        FaderError::InvalidMidiFrame(0x10, 0x80, 0x00),
        FaderError::InvalidDbValue(f64::NAN),
        FaderError::InvalidConfig(String::from("配置越界")),
        FaderError::UnsupportedProtocol(ControlProtocol::Hui, "不支持主控推子"),
    ];
    for err in &errors {
        assert!(
            err.to_string()
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
    assert!(encode_motor_messages(ControlProtocol::Hui, FaderTarget::Master, 8_192).is_err());
    assert!(
        FaderTaper {
            min_db: 5.0,
            ..FaderTaper::standard_mcu_hui()
        }
        .validate()
        .is_err()
    );
    assert!(
        MotorSuppressionReason::UserTouching
            .description()
            .contains("打手")
    );
    assert!(AutomationMode::Touch.display_name().contains("触摸"));
}
