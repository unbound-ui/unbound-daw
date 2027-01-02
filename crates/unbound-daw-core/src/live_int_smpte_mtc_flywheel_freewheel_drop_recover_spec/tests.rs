use super::*;

fn lock_machine(
    frame_rate: SmpteFrameRate,
    acquire_frames: u32,
) -> (FlywheelStateMachine, f64, u64) {
    let config = FlywheelConfig {
        frame_rate,
        lock_acquire_frames: acquire_frames,
        ..FlywheelConfig::default()
    };
    let mut sm = match FlywheelStateMachine::new(config, TimecodeSourceKind::LtcAudio) {
        Ok(m) => m,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            loop {}
        }
    };
    let frame_us = frame_rate.frame_duration_us();
    let mut local_us = 0.0;
    let mut frame_idx = 0_u64;
    for i in 0..acquire_frames {
        local_us = i as f64 * frame_us;
        frame_idx = i as u64;
        let tc = match SmpteTimecode::from_total_frames(frame_idx, frame_rate) {
            Ok(v) => v,
            Err(err) => {
                assert_eq!(err.to_string(), "");
                loop {}
            }
        };
        let res = sm.ingest_frame(local_us, tc, TimecodeSourceKind::LtcAudio);
        assert!(res.is_ok());
    }
    assert_eq!(sm.active_state(), FlywheelState::Locked);
    (sm, local_us, frame_idx)
}

#[test]
fn timecode_validation_and_drop_frame_roundtrip() {
    assert!(SmpteTimecode::new(24, 0, 0, 0, SmpteFrameRate::Fps25).is_err());
    assert!(SmpteTimecode::new(0, 60, 0, 0, SmpteFrameRate::Fps25).is_err());
    assert!(SmpteTimecode::new(0, 0, 60, 0, SmpteFrameRate::Fps25).is_err());
    assert!(SmpteTimecode::new(0, 0, 0, 25, SmpteFrameRate::Fps25).is_err());
    assert!(SmpteTimecode::new(0, 1, 0, 0, SmpteFrameRate::Fps2997Drop).is_err());
    assert!(SmpteTimecode::new(0, 1, 0, 1, SmpteFrameRate::Fps2997Drop).is_err());
    assert!(SmpteTimecode::new(0, 10, 0, 0, SmpteFrameRate::Fps2997Drop).is_ok());

    for total in [0_u64, 1799, 1800, 1801, 17_981, 17_982, 17_983, 107_891] {
        let tc = SmpteTimecode::from_total_frames(total, SmpteFrameRate::Fps2997Drop);
        assert!(tc.is_ok());
        if let Ok(val) = tc {
            assert_eq!(val.to_total_frames(), total);
        }
    }
}

#[test]
fn acquire_lock_transition_and_drop_resets_acquire() {
    let config = FlywheelConfig {
        frame_rate: SmpteFrameRate::Fps25,
        lock_acquire_frames: 4,
        ..FlywheelConfig::default()
    };
    let mut sm = match FlywheelStateMachine::new(config, TimecodeSourceKind::MtcQuarterFrame) {
        Ok(m) => m,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            loop {}
        }
    };
    let frame_us = SmpteFrameRate::Fps25.frame_duration_us();
    let tc0 = SmpteTimecode::new(0, 0, 0, 0, SmpteFrameRate::Fps25);
    assert!(tc0.is_ok());
    if let Ok(tc) = tc0 {
        let out = sm.ingest_frame(0.0, tc, TimecodeSourceKind::MtcQuarterFrame);
        assert!(out.is_ok());
        assert_eq!(sm.active_state(), FlywheelState::Acquiring);
    }

    let drop_out = sm.advance_drop(frame_us);
    assert!(drop_out.is_ok());
    assert_eq!(sm.active_state(), FlywheelState::Unlocked);
    assert_eq!(sm.telemetry().consecutive_valid_frames, 0);
}

#[test]
fn freewheel_and_direct_relock_within_window() {
    let (mut sm, mut local_us, frame_idx) = lock_machine(SmpteFrameRate::Fps25, 4);
    let frame_us = SmpteFrameRate::Fps25.frame_duration_us();

    local_us += frame_us;
    let d1 = sm.advance_drop(local_us);
    assert!(d1.is_ok());
    assert_eq!(sm.active_state(), FlywheelState::Freewheeling);
    assert!(sm.active_state().is_playable());

    local_us += frame_us;
    let d2 = sm.advance_drop(local_us);
    assert!(d2.is_ok());
    assert_eq!(sm.active_state(), FlywheelState::Freewheeling);
    assert_eq!(sm.telemetry().freewheel_frames_elapsed, 2);

    local_us += frame_us;
    let recover_tc = SmpteTimecode::from_total_frames(frame_idx + 3, SmpteFrameRate::Fps25);
    assert!(recover_tc.is_ok());
    if let Ok(tc) = recover_tc {
        let rec = sm.ingest_frame(local_us, tc, TimecodeSourceKind::LtcAudio);
        assert!(rec.is_ok());
        assert_eq!(sm.active_state(), FlywheelState::Locked);
        assert_eq!(sm.telemetry().freewheel_frames_elapsed, 0);
    }
}

#[test]
fn freewheel_expiration_enters_faulted_until_reset() {
    let config = FlywheelConfig {
        frame_rate: SmpteFrameRate::Fps25,
        lock_acquire_frames: 2,
        max_freewheel_frames: 3,
        ..FlywheelConfig::default()
    };
    let mut sm = match FlywheelStateMachine::new(config, TimecodeSourceKind::LtcAudio) {
        Ok(m) => m,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            loop {}
        }
    };
    let frame_us = SmpteFrameRate::Fps25.frame_duration_us();
    for i in 0..2_u64 {
        let tc = SmpteTimecode::from_total_frames(i, SmpteFrameRate::Fps25);
        assert!(tc.is_ok());
        if let Ok(v) = tc {
            assert!(
                sm.ingest_frame(i as f64 * frame_us, v, TimecodeSourceKind::LtcAudio)
                    .is_ok()
            );
        }
    }
    assert_eq!(sm.active_state(), FlywheelState::Locked);

    let mut t = 2.0 * frame_us;
    for step in 1..=4 {
        let res = sm.advance_drop(t);
        assert!(res.is_ok());
        if step <= 3 {
            assert_eq!(sm.active_state(), FlywheelState::Freewheeling);
        } else {
            assert_eq!(sm.active_state(), FlywheelState::Faulted);
        }
        t += frame_us;
    }

    let blocked = sm.advance_drop(t);
    assert!(matches!(
        blocked,
        Err(FlywheelError::FaultRequiresReset { .. })
    ));

    assert!(sm.reset(t + frame_us).is_ok());
    assert_eq!(sm.active_state(), FlywheelState::Unlocked);
}

#[test]
fn drift_relock_converges_back_to_locked() {
    let config = FlywheelConfig {
        frame_rate: SmpteFrameRate::Fps25,
        lock_acquire_frames: 3,
        lock_window_us: 2_500.0,
        drift_threshold_us: 8_000.0,
        hard_jam_threshold_us: 250_000.0,
        relock_slew_ppm: 50_000.0,
        relock_settle_frames: 2,
        ..FlywheelConfig::default()
    };
    let mut sm = match FlywheelStateMachine::new(config, TimecodeSourceKind::LtcAudio) {
        Ok(m) => m,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            loop {}
        }
    };
    let frame_us = SmpteFrameRate::Fps25.frame_duration_us();
    for i in 0..3_u64 {
        let tc = SmpteTimecode::from_total_frames(i, SmpteFrameRate::Fps25);
        assert!(tc.is_ok());
        if let Ok(v) = tc {
            assert!(
                sm.ingest_frame(i as f64 * frame_us, v, TimecodeSourceKind::LtcAudio)
                    .is_ok()
            );
        }
    }
    assert_eq!(sm.active_state(), FlywheelState::Locked);

    let local_jump = 3.0 * frame_us - 12_000.0;
    let tc3 = SmpteTimecode::from_total_frames(3, SmpteFrameRate::Fps25);
    assert!(tc3.is_ok());
    if let Ok(v) = tc3 {
        let out = sm.ingest_frame(local_jump, v, TimecodeSourceKind::MtcFullFrame);
        assert!(out.is_ok());
        assert_eq!(sm.active_state(), FlywheelState::DriftRelocking);
        assert!(
            sm.seen_sources()
                .contains(&TimecodeSourceKind::MtcFullFrame)
        );
    }

    let mut t = local_jump;
    let mut next_frame = 4_u64;
    for _ in 0..20 {
        t += frame_us;
        let tc = SmpteTimecode::from_total_frames(next_frame, SmpteFrameRate::Fps25);
        assert!(tc.is_ok());
        if let Ok(v) = tc {
            assert!(
                sm.ingest_frame(t, v, TimecodeSourceKind::MtcFullFrame)
                    .is_ok()
            );
        }
        next_frame += 1;
        if sm.active_state() == FlywheelState::Locked {
            break;
        }
    }
    assert_eq!(sm.active_state(), FlywheelState::Locked);
    assert!(sm.telemetry().total_relocks >= 1);
}

#[test]
fn invalid_config_and_clock_errors_are_simplified_chinese() {
    let bad = FlywheelConfig {
        lock_acquire_frames: 1,
        ..FlywheelConfig::default()
    };
    let err = bad.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("连续帧数"));
    }

    let (mut sm, local_us, frame_idx) = lock_machine(SmpteFrameRate::Fps25, 2);
    let tc = SmpteTimecode::from_total_frames(frame_idx + 1, SmpteFrameRate::Fps25);
    assert!(tc.is_ok());
    if let Ok(v) = tc {
        let non_mono = sm.ingest_frame(local_us, v, TimecodeSourceKind::LtcAudio);
        assert!(matches!(
            non_mono,
            Err(FlywheelError::NonMonotonicLocalClock { .. })
        ));
        let non_finite = sm.ingest_frame(f64::NAN, v, TimecodeSourceKind::LtcAudio);
        assert!(matches!(
            non_finite,
            Err(FlywheelError::NonFiniteTimestamp { .. })
        ));
    }
}
