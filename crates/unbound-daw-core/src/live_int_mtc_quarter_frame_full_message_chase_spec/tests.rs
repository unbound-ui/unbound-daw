use super::{
    MtcChaseConfig, MtcChaseDecoder, MtcChaseError, MtcChaseEvent, MtcChaseState, MtcDirection,
    SmpteFrameRate, SmpteTimecode, encode_full_message, encode_quarter_frames,
};

#[test]
fn forward_quarter_frame_reassembly_and_two_frame_compensation() {
    let tc = SmpteTimecode::new(1, 2, 3, 28, SmpteFrameRate::Fps30NonDrop);
    assert!(tc.is_ok());
    let tc = match tc {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let qfs = match encode_quarter_frames(tc) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut decoder = match MtcChaseDecoder::new(MtcChaseConfig::default()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let mut assembled = None;
    for byte in qfs {
        match decoder.ingest_quarter_frame(0xF1, byte) {
            Ok(MtcChaseEvent::QuarterFrameAssembled {
                raw_timecode,
                compensated_timecode,
                direction,
                state,
            }) => {
                assembled = Some((raw_timecode, compensated_timecode, direction, state));
            }
            Ok(_) => {}
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        }
    }

    let Some((raw, comp, dir, state)) = assembled else {
        assert!(false, "未完成 8 帧重组");
        return;
    };
    assert_eq!(raw, tc);
    assert_eq!(comp.hours, 1);
    assert_eq!(comp.minutes, 2);
    assert_eq!(comp.seconds, 4);
    assert_eq!(comp.frames, 0);
    assert_eq!(dir, MtcDirection::Forward);
    assert_eq!(state, MtcChaseState::Locked);
}

#[test]
fn reverse_quarter_frame_direction_detection_and_negative_compensation() {
    let tc = match SmpteTimecode::new(0, 10, 0, 1, SmpteFrameRate::Fps25) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let qfs = match encode_quarter_frames(tc) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut decoder = match MtcChaseDecoder::new(MtcChaseConfig::default()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let mut result = None;
    for byte in qfs.into_iter().rev() {
        match decoder.ingest_quarter_frame(0xF1, byte) {
            Ok(event @ MtcChaseEvent::QuarterFrameAssembled { .. }) => result = Some(event),
            Ok(_) => {}
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        }
    }

    match result {
        Some(MtcChaseEvent::QuarterFrameAssembled {
            raw_timecode,
            compensated_timecode,
            direction,
            state,
        }) => {
            assert_eq!(raw_timecode, tc);
            assert_eq!(compensated_timecode.hours, 0);
            assert_eq!(compensated_timecode.minutes, 9);
            assert_eq!(compensated_timecode.seconds, 59);
            assert_eq!(compensated_timecode.frames, 24);
            assert_eq!(direction, MtcDirection::Reverse);
            assert_eq!(state, MtcChaseState::Locked);
        }
        other => assert!(false, "非预期事件: {other:?}"),
    }
}

#[test]
fn full_message_sysex_performs_silent_locate_across_all_frame_rates() {
    let cases = [
        (0, 0, 0, 0, SmpteFrameRate::Fps24),
        (12, 34, 56, 24, SmpteFrameRate::Fps25),
        (1, 0, 0, 0, SmpteFrameRate::Fps30Drop),
        (1, 1, 0, 2, SmpteFrameRate::Fps30Drop),
        (23, 59, 59, 29, SmpteFrameRate::Fps30NonDrop),
    ];
    let mut decoder = match MtcChaseDecoder::new(MtcChaseConfig {
        accepted_device_id: Some(0x12),
        compensation_frames: 2,
        flywheel_timeout_frames: 6,
        lock_confirm_cycles: 1,
    }) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    for (h, m, s, f, rate) in cases {
        let tc = match SmpteTimecode::new(h, m, s, f, rate) {
            Ok(value) => value,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        let sysex = match encode_full_message(tc, 0x7F) {
            Ok(value) => value,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        match decoder.ingest_full_message(&sysex) {
            Ok(MtcChaseEvent::FullMessageLocated {
                timecode,
                silent_locate,
            }) => {
                assert_eq!(timecode, tc);
                assert!(silent_locate);
                assert_eq!(decoder.state(), MtcChaseState::Located);
            }
            other => assert!(false, "全帧定位失败: {other:?}"),
        }
    }

    let wrong_device = match SmpteTimecode::new(0, 1, 2, 3, SmpteFrameRate::Fps24) {
        Ok(value) => match encode_full_message(value, 0x33) {
            Ok(msg) => msg,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        },
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(
        decoder.ingest_full_message(&wrong_device),
        Err(MtcChaseError::DeviceIdMismatch {
            configured: 0x12,
            actual: 0x33,
        })
    );
}

#[test]
fn drop_frame_arithmetic_skips_frames_zero_and_one_on_non_tenth_minutes() {
    let tc = match SmpteTimecode::new(0, 0, 59, 29, SmpteFrameRate::Fps30Drop) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let next = match tc.offset_frames(1) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(next.minutes, 1);
    assert_eq!(next.seconds, 0);
    assert_eq!(next.frames, 2);
    assert_eq!(next.format_label(), "00:01:00;02");

    let tenth = match SmpteTimecode::new(0, 9, 59, 29, SmpteFrameRate::Fps30Drop) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let tenth_next = match tenth.offset_frames(1) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(tenth_next.minutes, 10);
    assert_eq!(tenth_next.seconds, 0);
    assert_eq!(tenth_next.frames, 0);

    assert_eq!(
        SmpteTimecode::new(0, 1, 0, 0, SmpteFrameRate::Fps30Drop),
        Err(MtcChaseError::InvalidDropFramePosition {
            minutes: 1,
            seconds: 0,
            frames: 0,
        })
    );
}

#[test]
fn flywheel_tracks_missing_frames_and_falls_back_on_loss_of_lock() {
    let tc = match SmpteTimecode::new(0, 5, 0, 10, SmpteFrameRate::Fps24) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let qfs = match encode_quarter_frames(tc) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut decoder = match MtcChaseDecoder::new(MtcChaseConfig {
        accepted_device_id: None,
        compensation_frames: 2,
        flywheel_timeout_frames: 3,
        lock_confirm_cycles: 1,
    }) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    for byte in qfs {
        assert!(decoder.ingest_quarter_frame(0xF1, byte).is_ok());
    }
    assert_eq!(decoder.state(), MtcChaseState::Locked);

    match decoder.advance_missing_frame() {
        Ok(Some(MtcChaseEvent::FlywheelEntered {
            predicted_timecode,
            missed_frames,
        })) => {
            assert_eq!(missed_frames, 1);
            assert_eq!(predicted_timecode.frames, 13);
            assert_eq!(decoder.state(), MtcChaseState::Flywheeling);
        }
        other => assert!(false, "未进入飞轮状态: {other:?}"),
    }

    assert!(decoder.advance_missing_frame().is_ok());
    assert!(decoder.advance_missing_frame().is_ok());
    assert_eq!(decoder.state(), MtcChaseState::Flywheeling);

    match decoder.advance_missing_frame() {
        Ok(Some(MtcChaseEvent::LossOfLock {
            missed_frames,
            reason,
            ..
        })) => {
            assert_eq!(missed_frames, 4);
            assert!(reason.contains("失锁"));
            assert_eq!(decoder.state(), MtcChaseState::LossOfLockFallback);
        }
        other => assert!(false, "未触发失锁回退: {other:?}"),
    }

    let snap = decoder.snapshot();
    assert_eq!(snap.loss_of_lock_count, 1);
    assert_eq!(snap.quarter_frame_count, 8);
    assert_eq!(snap.piece_histogram.len(), 8);
}

#[test]
fn rejects_malformed_bytes_reserved_bits_and_tracks_out_of_order() {
    let mut decoder = match MtcChaseDecoder::new(MtcChaseConfig::default()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert_eq!(
        decoder.ingest_quarter_frame(0xF2, 0x00),
        Err(MtcChaseError::InvalidStatusByte { status: 0xF2 })
    );
    assert_eq!(
        decoder.ingest_quarter_frame(0xF1, 0x80),
        Err(MtcChaseError::InvalidDataByte { byte: 0x80 })
    );
    assert_eq!(
        decoder.ingest_quarter_frame(0xF1, 0x78),
        Err(MtcChaseError::InvalidReservedBits {
            piece: 7,
            value: 0x08,
        })
    );
    assert_eq!(
        decoder.ingest_full_message(&[0xF0, 0x7F, 0x7F, 0xF7]),
        Err(MtcChaseError::InvalidFullMessageLength { actual: 4 })
    );
    assert!(decoder.ingest_quarter_frame(0xF1, 0x00).is_ok());
    assert!(decoder.ingest_quarter_frame(0xF1, 0x30).is_ok());
    assert_eq!(decoder.snapshot().out_of_order_count, 1);
    assert_eq!(decoder.direction(), MtcDirection::Unknown);
    assert!(matches!(
        decoder.assemble_timecode(),
        Err(MtcChaseError::IncompleteQuarterFrameCycle { .. })
    ));
}
