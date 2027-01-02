use super::*;

#[test]
fn smpte_frame_rates_metadata_and_roundtrip() {
    let rates = [
        SmpteFrameRate::Fps23_976,
        SmpteFrameRate::Fps24,
        SmpteFrameRate::Fps25,
        SmpteFrameRate::Fps29_97Nd,
        SmpteFrameRate::Fps29_97Df,
        SmpteFrameRate::Fps30,
    ];
    for rate in rates {
        assert!(!rate.label().is_empty());
        let (num, den) = rate.exact_rational();
        assert!(num > 0 && den > 0);
        assert!(rate.nominal_fps() >= 24);
        assert!(rate.frames_per_day() > 0);
        let tc = SmpteTimecode::new(rate, 1, 2, 3, 4);
        assert!(tc.is_ok());
        if let Ok(valid) = tc {
            let idx = valid.to_frame_index();
            assert!(idx.is_ok());
            if let Ok(frame_idx) = idx {
                let back = SmpteTimecode::from_frame_index(rate, frame_idx);
                assert_eq!(back, Ok(valid));
                let sample = valid.to_sample_pos(48_000);
                assert!(sample.is_ok());
                if let Ok(s) = sample {
                    let from_s = SmpteTimecode::from_sample_pos(rate, s, 48_000);
                    assert_eq!(from_s, Ok(valid));
                }
            }
        }
    }
    assert_eq!(
        SmpteFrameRate::from_mtc_rate_bits(SmpteFrameRate::Fps29_97Df.mtc_rate_bits()),
        Ok(SmpteFrameRate::Fps29_97Df)
    );
    assert_eq!(
        SmpteFrameRate::from_mtc_rate_bits(SmpteFrameRate::Fps25.mtc_rate_bits()),
        Ok(SmpteFrameRate::Fps25)
    );
}

#[test]
fn drop_frame_29_97_skips_00_and_01_on_non_tenth_minutes() {
    let before_drop = SmpteTimecode::new(SmpteFrameRate::Fps29_97Df, 0, 0, 59, 29);
    let after_drop = SmpteTimecode::new(SmpteFrameRate::Fps29_97Df, 0, 1, 0, 2);
    assert_eq!(
        before_drop.as_ref().map(|tc| tc.to_frame_index()),
        Ok(Ok(1_799))
    );
    assert_eq!(
        after_drop.as_ref().map(|tc| tc.to_frame_index()),
        Ok(Ok(1_800))
    );
    assert_eq!(
        SmpteTimecode::from_frame_index(SmpteFrameRate::Fps29_97Df, 1_800),
        after_drop
    );

    let tenth_min = SmpteTimecode::new(SmpteFrameRate::Fps29_97Df, 0, 10, 0, 0);
    assert!(tenth_min.is_ok());
    if let Ok(tc) = tenth_min {
        assert_eq!(tc.to_frame_index(), Ok(17_982));
        assert_eq!(
            SmpteTimecode::from_frame_index(SmpteFrameRate::Fps29_97Df, 17_982),
            Ok(tc)
        );
        assert_eq!(tc.format_smpte(), "00:10:00;00");
    }

    let illegal_00 = SmpteTimecode::new(SmpteFrameRate::Fps29_97Df, 0, 1, 0, 0);
    let illegal_01 = SmpteTimecode::new(SmpteFrameRate::Fps29_97Df, 0, 9, 0, 1);
    assert!(matches!(
        illegal_00,
        Err(TimecodeError::DroppedFrameIllegal { .. })
    ));
    assert!(matches!(
        illegal_01,
        Err(TimecodeError::DroppedFrameIllegal { .. })
    ));
}

#[test]
fn timecode_validation_and_chinese_errors() {
    let err_h = SmpteTimecode::new(SmpteFrameRate::Fps24, 24, 0, 0, 0);
    let err_m = SmpteTimecode::new(SmpteFrameRate::Fps24, 0, 60, 0, 0);
    let err_s = SmpteTimecode::new(SmpteFrameRate::Fps24, 0, 0, 60, 0);
    let err_f = SmpteTimecode::new(SmpteFrameRate::Fps24, 0, 0, 0, 24);
    let err_sr = frame_to_sample(SmpteFrameRate::Fps24, 10, 0);
    let err_sr2 = sample_to_frame(SmpteFrameRate::Fps24, 100, 0);

    assert!(err_h.is_err());
    assert!(err_m.is_err());
    assert!(err_s.is_err());
    assert!(err_f.is_err());
    assert!(err_sr.is_err());
    assert!(err_sr2.is_err());

    if let Err(e) = err_h {
        assert!(e.to_string().contains("小时"));
    }
    if let Err(e) = err_m {
        assert!(e.to_string().contains("分钟"));
    }
    if let Err(e) = err_s {
        assert!(e.to_string().contains("秒"));
    }
    if let Err(e) = err_f {
        assert!(e.to_string().contains("帧"));
    }
    if let Err(e) = err_sr {
        assert!(e.to_string().contains("采样率"));
    }
}

#[test]
fn mtc_quarter_frame_reassembly_forward_and_reset() {
    let tc = SmpteTimecode::new(SmpteFrameRate::Fps29_97Df, 1, 15, 22, 18);
    assert!(tc.is_ok());
    let tc = match tc {
        Ok(v) => v,
        Err(_) => return,
    };
    let qfs = encode_mtc_quarter_frames(tc);
    assert!(qfs.is_ok());
    let qfs = match qfs {
        Ok(v) => v,
        Err(_) => return,
    };

    let mut assembler = MtcAssembler::new(false);
    for (idx, qf) in qfs.iter().enumerate() {
        let byte = qf.to_data_byte();
        let parsed = MtcQuarterFrame::from_data_byte(byte);
        assert_eq!(parsed, *qf);
        let res = assembler.push_quarter_frame(parsed);
        assert!(res.is_ok());
        if let Ok(r) = res {
            if idx < 7 {
                assert!(matches!(r, MtcAssemblyResult::Incomplete { .. }));
            } else {
                assert_eq!(r, MtcAssemblyResult::Completed(tc));
            }
        }
    }
    assert_eq!(assembler.completed_count(), 1);

    let jump = assembler.push_quarter_frame(qfs[3]);
    assert!(matches!(
        jump,
        Ok(MtcAssemblyResult::SequenceReset {
            expected_piece: 0,
            actual_piece: 3,
            ..
        })
    ));
    assert_eq!(assembler.reset_count(), 1);

    let mut offset_assembler = MtcAssembler::new(true);
    for (idx, qf) in qfs.iter().enumerate() {
        let res = offset_assembler.push_quarter_frame(*qf);
        if idx == 7 {
            let expected = SmpteTimecode::new(SmpteFrameRate::Fps29_97Df, 1, 15, 22, 20);
            assert_eq!(
                res.ok().and_then(|v| match v {
                    MtcAssemblyResult::Completed(c) => Some(c),
                    _ => None,
                }),
                expected.ok()
            );
        }
    }
}

#[test]
fn ltc_biphase_mark_decode_forward_and_reverse() {
    let config = LtcDecoderConfig {
        sample_rate_hz: 48_000,
        rate: SmpteFrameRate::Fps25,
        tolerance_ratio: 0.25,
    };
    let mut decoder = match LtcBiphaseDecoder::new(config) {
        Ok(d) => d,
        Err(_) => return,
    };

    let tc = match SmpteTimecode::new(SmpteFrameRate::Fps25, 10, 20, 30, 12) {
        Ok(v) => v,
        Err(_) => return,
    };
    let frame = LtcFrameData {
        timecode: tc,
        user_bits: [1, 2, 3, 4, 5, 6, 7, 8],
        drop_frame_flag: false,
        color_frame_flag: true,
        reverse: false,
    };
    let word = match encode_ltc_frame_bits(&frame) {
        Ok(w) => w,
        Err(_) => return,
    };

    let mut decoded_fwd = None;
    for i in 0..80 {
        let bit = ((word >> i) & 1) != 0;
        let step = if bit {
            let first = decoder.push_transition(12);
            assert_eq!(first, Ok(None));
            decoder.push_transition(12)
        } else {
            decoder.push_transition(24)
        };
        assert!(step.is_ok());
        if let Ok(Some(d)) = step {
            decoded_fwd = Some(d);
        }
    }
    assert_eq!(decoded_fwd, Some(frame));
    assert_eq!(decoder.decoded_frames(), 1);

    let rev_frame = LtcFrameData {
        reverse: true,
        ..frame
    };
    let rev_word = match encode_ltc_frame_bits(&rev_frame) {
        Ok(w) => w,
        Err(_) => return,
    };
    let mut decoded_rev = None;
    for i in 0..80 {
        let bit = ((rev_word >> i) & 1) != 0;
        let step = decoder.push_bit(bit);
        assert!(step.is_ok());
        if let Ok(Some(d)) = step {
            decoded_rev = Some(d);
        }
    }
    assert_eq!(decoded_rev, Some(rev_frame));
    assert_eq!(decoder.decoded_frames(), 2);

    let bad = decoder.push_transition(2);
    assert!(matches!(bad, Err(TimecodeError::InvalidTransition(2))));
    assert!(decoder.invalid_transitions() >= 1);
}

#[test]
fn flywheel_hold_slew_relock_and_unlock_policy() {
    let config = ChaseSyncConfig {
        rate: SmpteFrameRate::Fps29_97Df,
        sample_rate_hz: 48_000,
        flywheel_frames: 3,
        relock_tolerance_frames: 2,
        lock_confirm_frames: 2,
    };
    let mut engine = match ChaseSyncEngine::new(config) {
        Ok(e) => e,
        Err(_) => return,
    };

    assert_eq!(engine.on_dropout_frame(), Ok(ChaseAction::HoldIdle));

    let f0 = match SmpteTimecode::new(SmpteFrameRate::Fps29_97Df, 0, 0, 59, 28) {
        Ok(v) => v,
        Err(_) => return,
    };
    let f1 = match SmpteTimecode::new(SmpteFrameRate::Fps29_97Df, 0, 0, 59, 29) {
        Ok(v) => v,
        Err(_) => return,
    };
    let f2 = match SmpteTimecode::new(SmpteFrameRate::Fps29_97Df, 0, 1, 0, 2) {
        Ok(v) => v,
        Err(_) => return,
    };

    assert_eq!(
        engine.on_external_timecode(ChaseSourceKind::Ltc, f0),
        Ok(ChaseAction::WaitLock {
            consecutive_frames: 1
        })
    );
    let lock_res = engine.on_external_timecode(ChaseSourceKind::Ltc, f1);
    assert!(matches!(lock_res, Ok(ChaseAction::TrackNominal { .. })));

    let track_df = engine.on_external_timecode(ChaseSourceKind::Mtc, f2);
    assert!(matches!(
        track_df,
        Ok(ChaseAction::TrackNominal {
            frame_index: 1_800,
            ..
        })
    ));

    let fw1 = engine.on_dropout_frame();
    assert_eq!(
        fw1,
        Ok(ChaseAction::FlywheelAdvance {
            extrapolated_frame: 1_801,
            missing_frames: 1,
            remaining_frames: 2
        })
    );
    let fw2 = engine.on_dropout_frame();
    assert_eq!(
        fw2,
        Ok(ChaseAction::FlywheelAdvance {
            extrapolated_frame: 1_802,
            missing_frames: 2,
            remaining_frames: 1
        })
    );

    let f_slew = match SmpteTimecode::from_frame_index(SmpteFrameRate::Fps29_97Df, 1_804) {
        Ok(v) => v,
        Err(_) => return,
    };
    let slew = engine.on_external_timecode(ChaseSourceKind::Ltc, f_slew);
    assert_eq!(
        slew,
        Ok(ChaseAction::SlewTrim {
            target_frame: 1_804,
            error_frames: 1
        })
    );

    let f_jump = match SmpteTimecode::from_frame_index(SmpteFrameRate::Fps29_97Df, 1_820) {
        Ok(v) => v,
        Err(_) => return,
    };
    let relock = engine.on_external_timecode(ChaseSourceKind::Ltc, f_jump);
    assert!(matches!(
        relock,
        Ok(ChaseAction::LocateAndRelock {
            target_frame: 1_820,
            error_frames: 15,
            ..
        })
    ));

    let relock_drop = engine.on_dropout_frame();
    assert!(matches!(relock_drop, Ok(ChaseAction::DropUnlock { .. })));

    let snap = engine.snapshot();
    assert_eq!(snap.state, ChaseLockState::Unlocked);
    assert_eq!(snap.total_relocks, 1);
    assert_eq!(snap.total_unlocks, 1);
    assert!(snap.observed_sources.contains(&ChaseSourceKind::Ltc));
    assert!(snap.observed_sources.contains(&ChaseSourceKind::Mtc));

    engine.reset();
    let after_reset = engine.snapshot();
    assert_eq!(after_reset.state, ChaseLockState::Idle);
    assert_eq!(after_reset.total_relocks, 0);
}
