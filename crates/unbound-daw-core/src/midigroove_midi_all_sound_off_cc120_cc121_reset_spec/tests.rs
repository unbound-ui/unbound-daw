use super::{
    ChannelModeCommand, MidiModeMessage, MidiPanicResetEngine, PanicResetError, PedalReleaseOrder,
    ResetAllControllersPolicy, VoiceState, is_mix_preserved_controller,
};

#[test]
fn wire_bytes_roundtrip_and_strict_mode_validation() {
    let msg = MidiModeMessage::new(3, 120, 0, 100).ok();
    assert!(msg.is_some());
    if let Some(m) = msg {
        let bytes = m.to_wire_bytes();
        assert_eq!(bytes, [0xB3, 120, 0]);
        let decoded = MidiModeMessage::from_wire_bytes(bytes, 100);
        assert_eq!(decoded, Ok(m));
    }

    let bad_status = MidiModeMessage::from_wire_bytes([0x90, 60, 100], 0);
    assert_eq!(bad_status, Err(PanicResetError::InvalidWireStatus(0x90)));

    let mut engine = MidiPanicResetEngine::new(ResetAllControllersPolicy::rp015_strict()).ok();
    if let Some(ref mut e) = engine {
        let bad_val = MidiModeMessage::new(0, 121, 1, 10);
        if let Ok(m) = bad_val {
            let res = e.apply_raw_mode_message(m);
            assert_eq!(
                res,
                Err(PanicResetError::InvalidChannelModeValue { cc: 121, value: 1 })
            );
        }
        let err_text = format!("{}", PanicResetError::UnsupportedModeCc(122));
        assert!(err_text.contains("CC122"));
    }
}

#[test]
fn cc120_hard_cuts_all_voices_including_sustained_and_keeps_controllers() {
    let mut engine = match MidiPanicResetEngine::new(ResetAllControllersPolicy::rp015_strict()) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    assert!(engine.set_controller(0, 1, 90, 10).is_ok());
    assert!(engine.set_controller(0, 64, 127, 12).is_ok());
    assert!(engine.note_on(0, 60, 100, 14).is_ok());
    assert!(engine.note_on(0, 64, 110, 16).is_ok());
    assert!(engine.note_off(0, 60, 20).is_ok());

    let state_before = match engine.channel_state(0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "读取通道状态失败: {}", e);
            return;
        }
    };
    assert_eq!(
        state_before.voices.get(&60).map(|v| v.state),
        Some(VoiceState::SustainedByDamper)
    );

    let outcome = match engine.apply_cc120_all_sound_off(0, 30) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "执行 CC120 失败: {}", e);
            return;
        }
    };
    assert_eq!(outcome.command, ChannelModeCommand::AllSoundOff);
    assert!(outcome.silenced_voices.contains(&60));
    assert!(outcome.silenced_voices.contains(&64));
    assert!(outcome.released_pedals.is_empty());
    assert!(outcome.reset_controllers.is_empty());

    let state_after = match engine.channel_state(0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "读取通道状态失败: {}", e);
            return;
        }
    };
    assert_eq!(state_after.active_voice_count(), 0);
    assert_eq!(state_after.hard_muted_voices_count, 2);
    assert_eq!(state_after.controller_value(1), 90);
    assert!(state_after.pedals.is_sustain_engaged());
}

#[test]
fn cc121_resets_expression_mod_pedals_rpn_and_preserves_mix_controllers() {
    let mut engine = match MidiPanicResetEngine::new(ResetAllControllersPolicy::rp015_strict()) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    assert!(engine.set_controller(1, 7, 82, 1).is_ok());
    assert!(engine.set_controller(1, 10, 40, 2).is_ok());
    assert!(engine.set_controller(1, 91, 55, 3).is_ok());
    assert!(engine.set_controller(1, 93, 25, 4).is_ok());
    assert!(engine.set_controller(1, 0, 5, 5).is_ok());
    assert!(engine.set_controller(1, 32, 2, 6).is_ok());
    assert!(engine.set_controller(1, 1, 77, 7).is_ok());
    assert!(engine.set_controller(1, 11, 60, 8).is_ok());
    assert!(engine.set_controller(1, 64, 127, 9).is_ok());
    assert!(engine.set_controller(1, 67, 100, 10).is_ok());
    assert!(engine.set_pitch_bend(1, 4096, 11).is_ok());
    assert!(engine.set_channel_pressure(1, 88, 12).is_ok());
    assert!(engine.set_poly_pressure(1, 62, 70, 13).is_ok());
    assert!(engine.select_rpn(1, 0, 0, 14).is_ok());
    assert!(engine.note_on(1, 62, 95, 15).is_ok());
    assert!(engine.note_off(1, 62, 16).is_ok());

    let outcome = match engine.apply_cc121_reset_all_controllers(1, 20) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "执行 CC121 失败: {}", e);
            return;
        }
    };
    assert_eq!(outcome.command, ChannelModeCommand::ResetAllControllers);
    assert!(outcome.released_pedals.contains(&64));
    assert!(outcome.released_pedals.contains(&67));
    assert!(outcome.silenced_voices.contains(&62));
    assert!(is_mix_preserved_controller(7));
    assert!(is_mix_preserved_controller(10));
    assert!(is_mix_preserved_controller(91));

    let state = match engine.channel_state(1) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "读取通道状态失败: {}", e);
            return;
        }
    };
    assert_eq!(state.controller_value(7), 82);
    assert_eq!(state.controller_value(10), 40);
    assert_eq!(state.controller_value(91), 55);
    assert_eq!(state.controller_value(93), 25);
    assert_eq!(state.controller_value(0), 5);
    assert_eq!(state.controller_value(32), 2);
    assert_eq!(state.controller_value(1), 0);
    assert_eq!(state.controller_value(11), 127);
    assert_eq!(state.controller_value(64), 0);
    assert_eq!(state.controller_value(67), 0);
    assert_eq!(state.pitch_bend, 0);
    assert_eq!(state.channel_pressure, 0);
    assert!(state.poly_pressure.is_empty());
    assert_eq!(state.selected_rpn, None);
    assert_eq!(state.selected_nrpn, None);
    assert_eq!(state.active_voice_count(), 0);
}

#[test]
fn cc123_respects_sustain_and_sostenuto_until_pedal_release() {
    let mut engine = match MidiPanicResetEngine::new(ResetAllControllersPolicy::rp015_strict()) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    assert!(engine.note_on(2, 48, 100, 10).is_ok());
    assert!(engine.set_controller(2, 66, 127, 12).is_ok());
    assert!(engine.note_on(2, 60, 100, 14).is_ok());

    let outcome = match engine.apply_cc123_all_notes_off(2, 20) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "执行 CC123 失败: {}", e);
            return;
        }
    };
    assert!(outcome.sustained_kept_voices.contains(&48));
    assert!(outcome.silenced_voices.contains(&60));

    let released = match engine.set_controller(2, 66, 0, 30) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "释放延音踏板失败: {}", e);
            return;
        }
    };
    assert!(released.contains(&48));
    assert_eq!(
        engine.channel_state(2).map(|s| s.active_voice_count()),
        Ok(0)
    );
}

#[test]
fn emergency_panic_and_transport_stop_produce_deterministic_reports() {
    let mut e1 = match MidiPanicResetEngine::new(ResetAllControllersPolicy::rp015_strict()) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let mut e2 = e1.clone();

    for engine in [&mut e1, &mut e2] {
        assert!(engine.set_controller(0, 64, 127, 1).is_ok());
        assert!(engine.note_on(0, 60, 100, 2).is_ok());
        assert!(engine.note_on(4, 67, 90, 3).is_ok());
    }

    let r1 = e1.plan_emergency_panic(&[4, 0, 0], 10, PedalReleaseOrder::BeforeNotesOff);
    let r2 = e2.plan_emergency_panic(&[0, 4], 10, PedalReleaseOrder::BeforeNotesOff);
    assert!(r1.is_ok());
    assert!(r2.is_ok());
    if let (Ok(a), Ok(b)) = (r1, r2) {
        assert_eq!(a.digest_hex, b.digest_hex);
        assert_eq!(a.total_hard_cut, 2);
        assert_eq!(a.total_pedals_released, 1);
        assert_eq!(e1.state_fingerprint(), e2.state_fingerprint());
    }

    let mut stop_engine = match MidiPanicResetEngine::new(ResetAllControllersPolicy::rp015_strict())
    {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert!(stop_engine.set_controller(0, 1, 64, 1).is_ok());
    assert!(stop_engine.set_controller(0, 64, 127, 2).is_ok());
    assert!(stop_engine.note_on(0, 60, 100, 3).is_ok());
    let stop_report = stop_engine.plan_transport_stop(&[0], 10);
    assert!(stop_report.is_ok());
    if let Ok(rep) = stop_report {
        assert_eq!(rep.total_hard_cut, 0);
        assert_eq!(rep.total_pedals_released, 1);
        assert_eq!(rep.total_graceful_release, 1);
        assert_eq!(
            stop_engine.channel_state(0).map(|s| s.controller_value(1)),
            Ok(64)
        );
    }
}

#[test]
fn validates_boundaries_and_caps_audit_log() {
    let mut policy = ResetAllControllersPolicy::rp015_strict();
    policy.max_audit_entries = 2;
    let mut engine = match MidiPanicResetEngine::new(policy) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    assert_eq!(
        engine.note_on(16, 60, 100, 1),
        Err(PanicResetError::InvalidChannel(16))
    );
    assert_eq!(
        engine.note_on(0, 128, 100, 1),
        Err(PanicResetError::InvalidNoteNumber(128))
    );
    assert_eq!(
        engine.set_pitch_bend(0, 9000, 1),
        Err(PanicResetError::InvalidPitchBend(9000))
    );
    assert_eq!(
        engine.plan_emergency_panic(&[], 1, PedalReleaseOrder::AfterNotesOff),
        Err(PanicResetError::EmptyChannelScope)
    );

    assert!(engine.apply_cc120_all_sound_off(0, 5).is_ok());
    assert!(engine.apply_cc123_all_notes_off(0, 6).is_ok());
    assert!(engine.apply_cc121_reset_all_controllers(0, 7).is_ok());
    assert_eq!(engine.audit_log().len(), 2);
    assert_eq!(engine.audit_log()[0].sequence, 2);
    assert_eq!(engine.audit_log()[1].sequence, 3);

    assert_eq!(
        engine.apply_cc120_all_sound_off(0, 4),
        Err(PanicResetError::InvalidTimestampOrder {
            previous_tick: 7,
            current_tick: 4,
        })
    );
}
