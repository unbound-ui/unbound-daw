use super::{
    GuardIntervalSpec, HandshakePhase, ResetHandshakeController, ResetHandshakePlan,
    ResetSpecError, ResetStandard, SoundModuleState, build_channel_cleanup_messages,
    build_default_reset_frame, build_reset_frame, min_guard_interval_ms, parse_reset_frame,
    roland_checksum,
};

#[test]
fn builds_canonical_gm1_gm2_gmoff_frames() {
    let gm1 = build_default_reset_frame(ResetStandard::Gm1On);
    assert_eq!(
        gm1.map(|f| f.bytes),
        Ok(vec![0xF0, 0x7E, 0x7F, 0x09, 0x01, 0xF7])
    );

    let gm2 = build_default_reset_frame(ResetStandard::Gm2On);
    assert_eq!(
        gm2.map(|f| f.bytes),
        Ok(vec![0xF0, 0x7E, 0x7F, 0x09, 0x03, 0xF7])
    );

    let gm_off = build_default_reset_frame(ResetStandard::GmOff);
    assert_eq!(
        gm_off.map(|f| f.bytes),
        Ok(vec![0xF0, 0x7E, 0x7F, 0x09, 0x02, 0xF7])
    );
}

#[test]
fn builds_canonical_roland_gs_reset_with_checksum() {
    let payload = [0x40, 0x00, 0x7F, 0x00];
    assert_eq!(roland_checksum(&payload), 0x41);

    let gs = build_default_reset_frame(ResetStandard::RolandGsReset);
    assert_eq!(
        gs.map(|f| f.bytes),
        Ok(vec![
            0xF0, 0x41, 0x10, 0x42, 0x12, 0x40, 0x00, 0x7F, 0x00, 0x41, 0xF7
        ])
    );
}

#[test]
fn builds_canonical_yamaha_xg_system_on() {
    let xg = build_default_reset_frame(ResetStandard::YamahaXgOn);
    assert_eq!(
        xg.map(|f| f.bytes),
        Ok(vec![0xF0, 0x43, 0x10, 0x4C, 0x00, 0x00, 0x7E, 0x00, 0xF7])
    );

    let guard = GuardIntervalSpec::standard_default();
    let xg_dev3 = build_reset_frame(ResetStandard::YamahaXgOn, 0x03, &guard);
    assert_eq!(
        xg_dev3.map(|f| f.bytes),
        Ok(vec![0xF0, 0x43, 0x13, 0x4C, 0x00, 0x00, 0x7E, 0x00, 0xF7])
    );
}

#[test]
fn rejects_invalid_device_ids() {
    let guard = GuardIntervalSpec::standard_default();
    assert_eq!(
        build_reset_frame(ResetStandard::Gm1On, 0x80, &guard),
        Err(ResetSpecError::InvalidDeviceId {
            standard: ResetStandard::Gm1On,
            device_id: 0x80,
        })
    );
    assert_eq!(
        build_reset_frame(ResetStandard::YamahaXgOn, 0x10, &guard),
        Err(ResetSpecError::InvalidDeviceId {
            standard: ResetStandard::YamahaXgOn,
            device_id: 0x10,
        })
    );
}

#[test]
fn guard_interval_enforces_50ms_floor_and_sample_calc() {
    assert_eq!(min_guard_interval_ms(), 50);
    assert_eq!(
        GuardIntervalSpec::new(49),
        Err(ResetSpecError::GuardIntervalTooShort {
            requested_ms: 49,
            minimum_ms: 50,
        })
    );
    let spec = GuardIntervalSpec::new(50);
    assert!(spec.is_ok());
    if let Ok(guard) = spec {
        assert_eq!(guard.to_samples_ceil(48_000), Ok(2_400));
        assert_eq!(guard.to_samples_ceil(44_100), Ok(2_205));
        assert_eq!(guard.to_samples_ceil(22_050), Ok(1_103));
        assert_eq!(guard.to_microseconds(), Ok(50_000));
        assert_eq!(
            guard.to_samples_ceil(0),
            Err(ResetSpecError::InvalidSampleRate { sample_rate_hz: 0 })
        );
    }
}

#[test]
fn parses_and_validates_sysex_frames() {
    let standards = [
        ResetStandard::Gm1On,
        ResetStandard::Gm2On,
        ResetStandard::GmOff,
        ResetStandard::RolandGsReset,
        ResetStandard::YamahaXgOn,
    ];
    for standard in standards {
        let built = build_default_reset_frame(standard);
        assert!(built.is_ok());
        if let Ok(frame) = built {
            assert_eq!(
                parse_reset_frame(&frame.bytes),
                Ok((standard, standard.default_device_id()))
            );
        }
    }

    assert_eq!(parse_reset_frame(&[]), Err(ResetSpecError::EmptyFrame));
    assert_eq!(
        parse_reset_frame(&[0xF0, 0x7E, 0x7F]),
        Err(ResetSpecError::InvalidFrameBoundary)
    );
    assert_eq!(
        parse_reset_frame(&[0xF0, 0x7E, 0x80, 0x09, 0x01, 0xF7]),
        Err(ResetSpecError::InvalidDataByte {
            index: 2,
            byte: 0x80,
        })
    );
    assert_eq!(
        parse_reset_frame(&[
            0xF0, 0x41, 0x10, 0x42, 0x12, 0x40, 0x00, 0x7F, 0x00, 0x40, 0xF7
        ]),
        Err(ResetSpecError::ChecksumMismatch {
            expected: 0x41,
            actual: 0x40,
        })
    );
}

#[test]
fn full_handshake_lifecycle_enforces_guard_and_zeroes_state() {
    let plan = ResetHandshakePlan::single_default(ResetStandard::Gm2On);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.total_guard_duration_ms(), Ok(50));
        let mut ctrl = ResetHandshakeController::new(plan);

        if let Some(ch0) = ctrl.state_mut().channels.get_mut(&0) {
            ch0.active_notes.insert(60);
            ch0.sustain_cc64 = 127;
            ch0.program = 19;
        }
        assert!(!ctrl.can_admit_channel_message(0));

        assert!(ctrl.start(100).is_ok());
        assert_eq!(ctrl.phase(), HandshakePhase::SendingFrame { index: 0 });
        assert_eq!(
            ctrl.mark_frame_sent(102),
            Ok(HandshakePhase::GuardWaiting {
                index: 0,
                started_at_ms: 102,
                ends_at_ms: 152,
            })
        );
        assert_eq!(
            ctrl.poll_guard(151),
            Err(ResetSpecError::GuardWindowActive {
                now_ms: 151,
                ends_at_ms: 152,
            })
        );
        assert!(!ctrl.can_admit_channel_message(151));
        assert_eq!(
            ctrl.poll_guard(150),
            Err(ResetSpecError::ClockRegression {
                previous_ms: 151,
                current_ms: 150,
            })
        );
        assert_eq!(ctrl.poll_guard(152), Ok(HandshakePhase::ClearingState));
        assert_eq!(ctrl.complete_state_clear(155), Ok(()));
        assert_eq!(ctrl.phase(), HandshakePhase::Ready);
        assert!(ctrl.can_admit_channel_message(155));

        assert_eq!(ctrl.state().reset_count, 1);
        assert_eq!(ctrl.state().active_standard, Some(ResetStandard::Gm2On));
        assert_eq!(ctrl.state().channels.get(&9).map(|c| c.bank_msb), Some(120));
        assert_eq!(ctrl.state().channels.get(&0).map(|c| c.program), Some(0));
        assert_eq!(
            ctrl.state().channels.get(&0).map(|c| c.active_notes.len()),
            Some(0)
        );
    }
}

#[test]
fn multi_frame_cascade_waits_guard_between_each_frame() {
    let gs = build_default_reset_frame(ResetStandard::RolandGsReset);
    let gm2 = build_default_reset_frame(ResetStandard::Gm2On);
    assert!(gs.is_ok() && gm2.is_ok());
    if let (Ok(gs_frame), Ok(gm2_frame)) = (gs, gm2) {
        let plan = ResetHandshakePlan::new(vec![gs_frame, gm2_frame]);
        assert!(plan.is_ok());
        if let Ok(plan) = plan {
            assert_eq!(plan.total_guard_duration_ms(), Ok(100));
            let mut ctrl = ResetHandshakeController::new(plan);
            assert!(ctrl.start(0).is_ok());
            assert!(ctrl.mark_frame_sent(0).is_ok());
            assert_eq!(
                ctrl.poll_guard(50),
                Ok(HandshakePhase::SendingFrame { index: 1 })
            );
            assert!(ctrl.current_frame().is_some());
            assert!(ctrl.mark_frame_sent(50).is_ok());
            assert_eq!(ctrl.poll_guard(100), Ok(HandshakePhase::ClearingState));
            assert_eq!(ctrl.complete_state_clear(101), Ok(()));
            assert_eq!(ctrl.state().history.len(), 1);
        }
    }
}

#[test]
fn cleanup_messages_and_verification_detect_dirty_state() {
    let msgs = build_channel_cleanup_messages(5);
    assert_eq!(
        msgs,
        Ok(vec![[0xB5, 120, 0], [0xB5, 123, 0], [0xB5, 121, 0]])
    );
    assert_eq!(
        build_channel_cleanup_messages(16),
        Err(ResetSpecError::InvalidChannel { channel: 16 })
    );

    let mut state = SoundModuleState::new_uninitialized();
    assert_eq!(state.verify_zeroed(ResetStandard::Gm1On), Ok(()));
    if let Some(ch3) = state.channels.get_mut(&3) {
        ch3.active_notes.insert(64);
    }
    assert_eq!(
        state.verify_zeroed(ResetStandard::Gm1On),
        Err(ResetSpecError::StateVerificationFailed {
            channel: 3,
            reason: "存在未释放的活动音符",
        })
    );
}

#[test]
fn error_display_messages_are_chinese() {
    let err = ResetSpecError::GuardIntervalTooShort {
        requested_ms: 10,
        minimum_ms: 50,
    };
    let text = format!("{}", err);
    assert!(text.contains("保护间隔过短"));
    assert!(text.contains("50 ms"));
}
