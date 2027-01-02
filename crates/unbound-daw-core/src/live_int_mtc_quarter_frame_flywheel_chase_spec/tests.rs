use super::*;

#[test]
fn smpte_timecode_roundtrip_and_drop_frame_validation() {
    for rate in [
        MtcFrameRate::Fps24,
        MtcFrameRate::Fps25,
        MtcFrameRate::Fps2997Drop,
        MtcFrameRate::Fps30NonDrop,
    ] {
        let decoded_rate = MtcFrameRate::from_code(rate.code());
        assert_eq!(decoded_rate, Ok(rate));
        assert!(!rate.label_zh().is_empty());

        for &frame_idx in &[0i64, 1, 29, 1_798, 1_800, 17_982, 50_000] {
            let tc = SmpteTimecode::from_total_frames(frame_idx, rate);
            assert!(tc.is_ok());
            if let Ok(tc_val) = tc {
                assert_eq!(tc_val.to_total_frames(), Ok(frame_idx));
                let us = tc_val.to_microseconds();
                assert!(us.is_ok());
                if let Ok(us_val) = us {
                    let back = SmpteTimecode::from_microseconds(us_val, rate);
                    assert_eq!(back, Ok(tc_val));
                }
            }
        }
    }

    let invalid_df = SmpteTimecode::new(0, 1, 0, 0, MtcFrameRate::Fps2997Drop);
    assert!(matches!(
        invalid_df,
        Err(MtcError::InvalidDropFrameTimecode {
            hours: 0,
            minutes: 1,
            seconds: 0,
            frames: 0
        })
    ));

    let valid_df_ten = SmpteTimecode::new(0, 10, 0, 0, MtcFrameRate::Fps2997Drop);
    assert!(valid_df_ten.is_ok());
    if let Ok(tc) = valid_df_ten {
        assert_eq!(tc.format_smpte(), "00:10:00;00");
    }

    let bad_rate = MtcFrameRate::from_code(4);
    assert!(matches!(
        bad_rate,
        Err(MtcError::InvalidFrameRateCode { code: 4 })
    ));
}

#[test]
fn quarter_frame_and_full_frame_sysex_codecs() {
    let tc = SmpteTimecode::new(1, 23, 45, 12, MtcFrameRate::Fps25);
    assert!(tc.is_ok());
    let tc = match tc {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let group = encode_timecode_to_quarter_frames(tc, 10_000, ChaseDirection::Forward);
    assert!(group.is_ok());
    let group = match group {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    for msg in group {
        let raw = encode_quarter_frame_bytes(msg);
        assert!(raw.is_ok());
        if let Ok([status, data]) = raw {
            let parsed = parse_quarter_frame_bytes(status, data, msg.timestamp_us);
            assert_eq!(parsed, Ok(msg));
        }
    }

    assert!(matches!(
        parse_quarter_frame_bytes(0xF0, 0x00, 0),
        Err(MtcError::InvalidStatusByte { found: 0xF0 })
    ));
    assert!(matches!(
        parse_quarter_frame_bytes(0xF1, 0x80, 0),
        Err(MtcError::InvalidDataByte { found: 0x80 })
    ));

    let ff = FullFrameSysex {
        device_id: 0x7F,
        timecode: tc,
        timestamp_us: 42_000,
    };
    let encoded = encode_full_frame_sysex(ff);
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        let decoded = parse_full_frame_sysex(&bytes, 42_000);
        assert_eq!(decoded, Ok(ff));
    }

    assert!(matches!(
        parse_full_frame_sysex(&[0xF0, 0x7F], 0),
        Err(MtcError::InvalidSysexLength { found: 2 })
    ));
}

#[test]
fn assembler_forward_reassembly_and_dropout_tracking() {
    let mut assembler = QuarterFrameAssembler::new(true);
    let start_tc = SmpteTimecode::zero(MtcFrameRate::Fps25);
    let stream = build_quarter_frame_stream(start_tc, 3, 0, ChaseDirection::Forward);
    assert!(stream.is_ok());
    let stream = match stream {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let mut completed = Vec::new();
    for msg in stream {
        let res = assembler.push(msg);
        assert!(res.is_ok());
        if let Ok(Some(frame)) = res {
            completed.push(frame);
        }
    }

    assert_eq!(completed.len(), 3);
    assert_eq!(completed[0].timecode.frames, 2);
    assert_eq!(completed[1].timecode.frames, 4);
    assert_eq!(completed[2].timecode.frames, 6);
    assert_eq!(assembler.direction(), ChaseDirection::Forward);

    let dup_msg = QuarterFrameMessage::new(7, 0, 500_000);
    if let Ok(m) = dup_msg {
        let _ = assembler.push(m);
    }
    let gap_msg = QuarterFrameMessage::new(3, 0, 510_000);
    if let Ok(m) = gap_msg {
        let _ = assembler.push(m);
    }

    let stats = assembler.stats();
    assert_eq!(stats.completed_frames, 3);
    assert_eq!(stats.duplicate_pieces, 1);
    assert!(stats.dropped_pieces > 0);
    assert!(stats.out_of_order_pieces > 0);
}

#[test]
fn flywheel_hold_and_seamless_recovery_or_dropout_lost() {
    let cfg = ChaseLockConfig::studio_tight();
    let engine = MtcFlywheelChaseEngine::new(cfg);
    assert!(engine.is_ok());
    let mut engine = match engine {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let start_tc = SmpteTimecode::new(0, 0, 10, 0, MtcFrameRate::Fps25);
    assert!(start_tc.is_ok());
    let start_tc = match start_tc {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let stream = build_quarter_frame_stream(start_tc, 4, 0, ChaseDirection::Forward);
    assert!(stream.is_ok());
    let stream = match stream {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let mut last_ts = 0u64;
    for msg in stream {
        last_ts = msg.timestamp_us;
        let res = engine.ingest_quarter_frame(msg);
        assert!(res.is_ok());
    }

    assert_eq!(engine.state(), ChaseLockState::Locked);
    assert!(engine.state().is_transport_following());

    let hold_tick = engine.advance_clock(last_ts + 120_000);
    assert!(hold_tick.is_ok());
    if let Ok(tick) = hold_tick {
        assert_eq!(tick.state, ChaseLockState::FlywheelHold);
        assert!(tick.in_flywheel);
    }

    let resume_base_us = last_ts + 150_000;
    let resume_pos_us = engine.position_us() + 100_000;
    let resume_tc = SmpteTimecode::from_microseconds(resume_pos_us, MtcFrameRate::Fps25);
    assert!(resume_tc.is_ok());
    if let Ok(tc) = resume_tc {
        let resume_stream =
            build_quarter_frame_stream(tc, 1, resume_base_us, ChaseDirection::Forward);
        assert!(resume_stream.is_ok());
        if let Ok(s) = resume_stream {
            for msg in s {
                let res = engine.ingest_quarter_frame(msg);
                assert!(res.is_ok());
            }
        }
    }
    assert_eq!(engine.state(), ChaseLockState::Locked);

    let last_now = last_ts + 350_000;
    let enter_hold = engine.advance_clock(last_now);
    assert!(enter_hold.is_ok());
    assert_eq!(engine.state(), ChaseLockState::FlywheelHold);

    let lost_tick = engine.advance_clock(last_now + 400_000);
    assert!(lost_tick.is_ok());
    if let Ok(tick) = lost_tick {
        assert_eq!(tick.state, ChaseLockState::DropoutLost);
        assert!(!tick.in_flywheel);
    }
}

#[test]
fn full_frame_resync_hard_jump_and_snapshot_integrity() {
    let cfg = ChaseLockConfig::live_resilient();
    let engine = MtcFlywheelChaseEngine::new(cfg);
    assert!(engine.is_ok());
    let mut engine = match engine {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let target_tc = SmpteTimecode::new(2, 0, 0, 10, MtcFrameRate::Fps30NonDrop);
    assert!(target_tc.is_ok());
    let target_tc = match target_tc {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let ff = FullFrameSysex {
        device_id: 0x01,
        timecode: target_tc,
        timestamp_us: 100_000,
    };
    let encoded = encode_full_frame_sysex(ff);
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        let out = engine.ingest_full_frame_sysex(&bytes, 100_000);
        assert!(out.is_ok());
        if let Ok(tick) = out {
            assert_eq!(tick.state, ChaseLockState::Resyncing);
            assert!(tick.hard_resync_applied);
            assert_eq!(tick.timecode, target_tc);
        }
    }

    let snap = engine.snapshot();
    assert!(snap.is_ok());
    if let Ok(mut s) = snap {
        assert!(s.verify().is_ok());
        s.position_us += 123;
        assert!(matches!(s.verify(), Err(MtcError::ChecksumMismatch { .. })));
    }

    let summary = engine.render_summary_zh();
    assert!(summary.contains("MTC 飞轮追随引擎"));
    let audit = engine.audit();
    assert!(!audit.visited_states.is_empty());

    engine.force_halt(200_000, "控制台急停");
    assert_eq!(engine.state(), ChaseLockState::Halted);
    let halted_audit = engine.audit();
    assert!(!halted_audit.healthy);

    engine.reset();
    assert_eq!(engine.state(), ChaseLockState::Unlocked);
}

#[test]
fn config_presets_reverse_guard_and_error_messages_chinese() {
    assert!(ChaseLockConfig::studio_tight().validate().is_ok());
    assert!(ChaseLockConfig::live_resilient().validate().is_ok());
    assert!(ChaseLockConfig::broadcast_strict().validate().is_ok());

    let mut bad = ChaseLockConfig::studio_tight();
    bad.lock_confirm_frames = 0;
    let err = bad.validate();
    assert!(matches!(err, Err(MtcError::InvalidConfig { .. })));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("配置项"));
    }

    let cfg = ChaseLockConfig::live_resilient();
    let engine = MtcFlywheelChaseEngine::new(cfg);
    assert!(engine.is_ok());
    if let Ok(mut eng) = engine {
        let start_tc = SmpteTimecode::new(0, 1, 0, 10, MtcFrameRate::Fps30NonDrop);
        if let Ok(tc) = start_tc {
            let rev = build_quarter_frame_stream(tc, 2, 0, ChaseDirection::Reverse);
            assert!(rev.is_ok());
            if let Ok(stream) = rev {
                let mut saw_reverse_err = false;
                for msg in stream {
                    if let Err(MtcError::ReverseChaseDisabled) = eng.ingest_quarter_frame(msg) {
                        saw_reverse_err = true;
                        break;
                    }
                }
                assert!(saw_reverse_err);
            }
        }
    }
}
