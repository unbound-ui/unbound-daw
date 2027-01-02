use super::{
    AlertSeverity, FlywheelConfig, MtcFlywheelEngine, MtcSpecError, QuarterFrameDirection,
    QuarterFrameReassembler, SmpteFrameRate, SmpteTimecode, SyncLockState, encode_full_frame_sysex,
    encode_quarter_frame_sequence, parse_full_frame_sysex,
};

fn must_tc(h: u8, m: u8, s: u8, f: u8, rate: SmpteFrameRate) -> SmpteTimecode {
    match SmpteTimecode::new(h, m, s, f, rate) {
        Ok(tc) => tc,
        Err(err) => {
            assert!(false, "{err}");
            SmpteTimecode {
                hours: 0,
                minutes: 0,
                seconds: 0,
                frames: 0,
                rate,
            }
        }
    }
}

#[test]
fn frame_rate_bits_roundtrip() {
    let rates = [
        (0b00, SmpteFrameRate::Fps24, 24, false),
        (0b01, SmpteFrameRate::Fps25, 25, false),
        (0b10, SmpteFrameRate::Fps2997Drop, 30, true),
        (0b11, SmpteFrameRate::Fps30NonDrop, 30, false),
    ];
    for (bits, rate, nominal, drop) in rates {
        assert_eq!(SmpteFrameRate::from_rate_bits(bits), Ok(rate));
        assert_eq!(rate.rate_bits(), bits);
        assert_eq!(rate.nominal_fps(), nominal);
        assert_eq!(rate.is_drop_frame(), drop);
    }
    assert!(matches!(
        SmpteFrameRate::from_rate_bits(4),
        Err(MtcSpecError::InvalidRateBits { bits: 4 })
    ));
}

#[test]
fn drop_frame_validation_and_index_math() {
    assert!(matches!(
        SmpteTimecode::new(0, 1, 0, 0, SmpteFrameRate::Fps2997Drop),
        Err(MtcSpecError::DroppedFrameViolation {
            minutes: 1,
            seconds: 0,
            frames: 0
        })
    ));
    assert!(matches!(
        SmpteTimecode::new(0, 1, 0, 1, SmpteFrameRate::Fps2997Drop),
        Err(MtcSpecError::DroppedFrameViolation {
            minutes: 1,
            seconds: 0,
            frames: 1
        })
    ));
    let before_drop = must_tc(0, 0, 59, 29, SmpteFrameRate::Fps2997Drop);
    let after_drop = must_tc(0, 1, 0, 2, SmpteFrameRate::Fps2997Drop);
    assert_eq!(before_drop.advance_frames(1), Ok(after_drop));
    assert_eq!(after_drop.format_display(), "00:01:00;02");

    let tenth_minute = must_tc(0, 10, 0, 0, SmpteFrameRate::Fps2997Drop);
    let tenth_idx = match tenth_minute.to_frame_index() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            0
        }
    };
    assert_eq!(tenth_idx, 17_982);
    assert_eq!(
        SmpteTimecode::from_frame_index(17_982, SmpteFrameRate::Fps2997Drop),
        Ok(tenth_minute)
    );
}

#[test]
fn quarter_frame_forward_and_reverse_reassembly() {
    let tc = must_tc(12, 34, 56, 18, SmpteFrameRate::Fps25);
    let seq = match encode_quarter_frame_sequence(&tc) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            [(0xF1, 0); 8]
        }
    };
    let mut reasm = QuarterFrameReassembler::new();
    let mut result = None;
    for (status, data) in seq {
        match reasm.push_bytes(status, data) {
            Ok(Some(decoded)) => result = Some(decoded),
            Ok(None) => {}
            Err(err) => assert!(false, "{err}"),
        }
    }
    assert_eq!(result, Some(tc));
    assert_eq!(reasm.direction(), QuarterFrameDirection::Forward);
    assert_eq!(reasm.completed_cycles(), 1);

    let mut rev_reasm = QuarterFrameReassembler::new();
    let mut rev_result = None;
    for (status, data) in seq.into_iter().rev() {
        match rev_reasm.push_bytes(status, data) {
            Ok(Some(decoded)) => rev_result = Some(decoded),
            Ok(None) => {}
            Err(err) => assert!(false, "{err}"),
        }
    }
    assert_eq!(rev_result, Some(tc));
    assert_eq!(rev_reasm.direction(), QuarterFrameDirection::Reverse);
    assert_eq!(rev_reasm.completed_cycles(), 1);
}

#[test]
fn quarter_frame_out_of_order_resets_window() {
    let tc = must_tc(1, 2, 3, 4, SmpteFrameRate::Fps30NonDrop);
    let seq = match encode_quarter_frame_sequence(&tc) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            [(0xF1, 0); 8]
        }
    };
    let mut reasm = QuarterFrameReassembler::new();
    assert_eq!(reasm.push_bytes(seq[0].0, seq[0].1), Ok(None));
    assert_eq!(reasm.push_bytes(seq[3].0, seq[3].1), Ok(None));
    assert_eq!(reasm.out_of_order_count(), 1);
    assert_eq!(reasm.direction(), QuarterFrameDirection::Unknown);
}

#[test]
fn full_frame_sysex_roundtrip_and_errors() {
    let tc = must_tc(23, 59, 59, 23, SmpteFrameRate::Fps24);
    let encoded = match encode_full_frame_sysex(0x7F, &tc) {
        Ok(buf) => buf,
        Err(err) => {
            assert!(false, "{err}");
            [0; 10]
        }
    };
    assert_eq!(parse_full_frame_sysex(&encoded), Ok((0x7F, tc)));

    assert!(matches!(
        parse_full_frame_sysex(&[0xF0, 0x7F]),
        Err(MtcSpecError::InvalidSysExLength { actual: 2 })
    ));
    let mut bad_end = encoded;
    bad_end[9] = 0x00;
    assert!(matches!(
        parse_full_frame_sysex(&bad_end),
        Err(MtcSpecError::InvalidSysExTerminator { actual: 0x00 })
    ));
}

#[test]
fn flywheel_lock_dropout_recovery_and_expire() {
    let config = FlywheelConfig {
        expected_rate: SmpteFrameRate::Fps2997Drop,
        max_flywheel_frames: 6,
        lock_confirm_cycles: 2,
        mismatch_alert_threshold: 2,
        reject_on_rate_mismatch: true,
    };
    let mut engine = match MtcFlywheelEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(engine.state(), SyncLockState::Unlocked);

    let tc1 = must_tc(0, 0, 59, 28, SmpteFrameRate::Fps2997Drop);
    let sysex1 = match encode_full_frame_sysex(0x7F, &tc1) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(engine.ingest_full_frame_sysex(&sysex1).is_ok());
    assert_eq!(engine.state(), SyncLockState::Acquiring);

    let tc2 = must_tc(0, 0, 59, 29, SmpteFrameRate::Fps2997Drop);
    let seq2 = match encode_quarter_frame_sequence(&tc2) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    for (st, dt) in seq2 {
        assert!(engine.ingest_quarter_frame(st, dt).is_ok());
    }
    assert_eq!(engine.state(), SyncLockState::Locked);

    assert_eq!(
        engine.on_tick_missing_signal(3),
        Ok(SyncLockState::Flywheeling)
    );
    assert_eq!(
        engine.current_timecode(),
        Some(must_tc(0, 1, 0, 4, SmpteFrameRate::Fps2997Drop))
    );
    let snap = engine.diagnostics_snapshot();
    assert_eq!(snap.flywheel_frames_used, 3);
    assert_eq!(snap.flywheel_frames_remaining, 3);
    assert!(snap.active_alerts.contains("FLYWHEEL_ACTIVE"));

    assert_eq!(
        engine.on_tick_missing_signal(4),
        Ok(SyncLockState::HoldoverExpired)
    );
    assert!(
        engine
            .diagnostics_snapshot()
            .active_alerts
            .contains("FLYWHEEL_EXPIRED")
    );
}

#[test]
fn frame_rate_mismatch_alert_escalation_and_chinese_errors() {
    let config = FlywheelConfig {
        expected_rate: SmpteFrameRate::Fps2997Drop,
        max_flywheel_frames: 10,
        lock_confirm_cycles: 1,
        mismatch_alert_threshold: 2,
        reject_on_rate_mismatch: true,
    };
    let mut engine = match MtcFlywheelEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let wrong_tc = must_tc(0, 1, 0, 0, SmpteFrameRate::Fps25);
    let wrong_sysex = match encode_full_frame_sysex(0x7F, &wrong_tc) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let err1 = engine.ingest_full_frame_sysex(&wrong_sysex);
    assert!(matches!(
        err1,
        Err(MtcSpecError::FrameRateMismatch {
            expected: SmpteFrameRate::Fps2997Drop,
            received: SmpteFrameRate::Fps25
        })
    ));
    if let Err(e) = err1 {
        assert!(e.message_zh().contains("帧率失配"));
    }
    assert_eq!(
        engine.last_mismatch_alert().map(|a| a.severity),
        Some(AlertSeverity::Warning)
    );

    assert!(engine.ingest_full_frame_sysex(&wrong_sysex).is_err());
    assert_eq!(
        engine.last_mismatch_alert().map(|a| a.severity),
        Some(AlertSeverity::Critical)
    );
    assert!(
        engine
            .diagnostics_snapshot()
            .active_alerts
            .contains("FRAME_RATE_MISMATCH")
    );
}
