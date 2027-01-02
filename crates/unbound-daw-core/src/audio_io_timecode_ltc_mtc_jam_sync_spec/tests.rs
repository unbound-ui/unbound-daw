use super::{
    ClockPullController, FlywheelConfig, JamSyncMode, LtcBitStreamFrame, LtcDirection,
    MtcDecodedEvent, MtcDirection, MtcFullFrameMessage, MtcQuarterFrameMessage, MtcReassembler,
    MtcReassemblerConfig, PullRateLimiterConfig, SmpteFrameRate, SmpteTimecode, SyncActionKind,
    SyncLockState, TimecodeSourceKind, TimecodeSyncEngine, TimecodeSyncError,
    TimecodeSyncPresetRegistry, TimecodeSyncSpecConfig,
};

#[test]
fn test_smpte_drop_frame_calendar_and_round_trip() {
    let illegal = SmpteTimecode::new(0, 1, 0, 0, SmpteFrameRate::Fps2997DropFrame);
    assert!(matches!(
        illegal,
        Err(TimecodeSyncError::DropFrameIllegalTimecode {
            hours: 0,
            minutes: 1,
            seconds: 0,
            frames: 0
        })
    ));

    let illegal_f1 = SmpteTimecode::new(0, 9, 0, 1, SmpteFrameRate::Fps2997DropFrame);
    assert!(matches!(
        illegal_f1,
        Err(TimecodeSyncError::DropFrameIllegalTimecode { .. })
    ));

    let tenth_min = SmpteTimecode::new(0, 10, 0, 0, SmpteFrameRate::Fps2997DropFrame);
    assert!(tenth_min.is_ok());
    if let Ok(tc) = tenth_min {
        assert_eq!(tc.to_frame_number(), 17_982);
        assert_eq!(tc.format_smpte(), "00:10:00;00");
        assert!(!tc.is_drop_minute_boundary());
    }

    let before_drop = SmpteTimecode::new(0, 0, 59, 29, SmpteFrameRate::Fps2997DropFrame);
    let after_drop = SmpteTimecode::new(0, 1, 0, 2, SmpteFrameRate::Fps2997DropFrame);
    assert!(before_drop.is_ok());
    assert!(after_drop.is_ok());
    if let (Ok(b), Ok(a)) = (before_drop, after_drop) {
        assert_eq!(b.to_frame_number() + 1, a.to_frame_number());
        assert_eq!(b.advance_frames(1), a);
        assert_eq!(a.advance_frames(-1), b);
        assert!(a.is_drop_minute_boundary());
    }

    let checkpoints = [0u64, 1_799, 1_800, 17_981, 17_982, 107_892, 2_589_407];
    for frame_idx in checkpoints {
        let decoded = SmpteTimecode::from_frame_number(frame_idx, SmpteFrameRate::Fps2997DropFrame);
        assert!(decoded.is_ok());
        if let Ok(tc) = decoded {
            assert_eq!(tc.to_frame_number(), frame_idx);
        }
    }

    let out_of_range =
        SmpteTimecode::from_frame_number(2_589_408, SmpteFrameRate::Fps2997DropFrame);
    assert!(matches!(
        out_of_range,
        Err(TimecodeSyncError::FrameNumberOutOfRange { .. })
    ));
}

#[test]
fn test_all_five_frame_rates_sample_conversion_and_midnight_wrap() {
    for rate in SmpteFrameRate::all() {
        let spf = rate.samples_per_frame(48_000);
        assert!(spf.is_ok());
        let last_idx = rate.frames_per_day() - 1;
        let last_tc = SmpteTimecode::from_frame_number(last_idx, rate);
        assert!(last_tc.is_ok());
        if let Ok(tc) = last_tc {
            let wrapped = tc.advance_frames(1);
            assert_eq!(wrapped, SmpteTimecode::zero(rate));
            assert_eq!(tc.signed_frame_delta(&wrapped), Ok(1));
            assert_eq!(wrapped.signed_frame_delta(&tc), Ok(-1));

            let sample_pos = tc.to_sample_position(48_000);
            assert!(sample_pos.is_ok());
            if let Ok(pos) = sample_pos {
                let back = SmpteTimecode::from_sample_position(pos + 0.25, 48_000, rate);
                assert_eq!(back, Ok(tc));
            }
        }
    }
}

#[test]
fn test_mtc_quarter_frame_forward_and_reverse_reassembly() {
    let reassembler_res = MtcReassembler::new(MtcReassemblerConfig::default());
    assert!(reassembler_res.is_ok());
    if let Ok(mut reassembler) = reassembler_res {
        let base_tc_res = SmpteTimecode::new(1, 23, 45, 10, SmpteFrameRate::Fps30);
        assert!(base_tc_res.is_ok());
        if let Ok(base_tc) = base_tc_res {
            let qfs = MtcReassembler::encode_timecode_to_quarter_frames(
                base_tc,
                100_000,
                MtcDirection::Forward,
            );
            let mut assembled = None;
            for qf in qfs {
                let byte = qf.to_midi_data_byte();
                let parsed = MtcQuarterFrameMessage::from_midi_data_byte(byte, qf.timestamp_us);
                assert!(parsed.is_ok());
                if let Ok(msg) = parsed {
                    let ev = reassembler.push_quarter_frame(msg);
                    assert!(ev.is_ok());
                    if let Ok(Some(found)) = ev {
                        assembled = Some(found);
                    }
                }
            }
            assert!(matches!(
                assembled,
                Some(MtcDecodedEvent::QuarterFrameAssembled {
                    raw_timecode,
                    compensated_timecode,
                    direction: MtcDirection::Forward,
                    ..
                }) if raw_timecode == base_tc && compensated_timecode == base_tc.advance_frames(2)
            ));
            assert_eq!(reassembler.assembled_frames(), 1);
        }

        let rev_tc_res = SmpteTimecode::new(0, 10, 0, 4, SmpteFrameRate::Fps2997DropFrame);
        assert!(rev_tc_res.is_ok());
        if let Ok(rev_tc) = rev_tc_res {
            reassembler.reset_partial();
            let qfs = MtcReassembler::encode_timecode_to_quarter_frames(
                rev_tc,
                500_000,
                MtcDirection::Reverse,
            );
            let mut assembled = None;
            for qf in qfs {
                let ev = reassembler.push_quarter_frame(qf);
                assert!(ev.is_ok());
                if let Ok(Some(found)) = ev {
                    assembled = Some(found);
                }
            }
            assert!(matches!(
                assembled,
                Some(MtcDecodedEvent::QuarterFrameAssembled {
                    raw_timecode,
                    compensated_timecode,
                    direction: MtcDirection::Reverse,
                    ..
                }) if raw_timecode == rev_tc && compensated_timecode == rev_tc.advance_frames(-2)
            ));
        }
    }
}

#[test]
fn test_mtc_out_of_order_timeout_and_full_frame_sysex() {
    let cfg = MtcReassemblerConfig {
        prefer_pulldown_24: true,
        max_quarter_frame_gap_us: 20_000,
        apply_two_frame_compensation: true,
    };
    let reassembler_res = MtcReassembler::new(cfg);
    assert!(reassembler_res.is_ok());
    if let Ok(mut reassembler) = reassembler_res {
        let m0 = MtcQuarterFrameMessage {
            piece_index: 0,
            nibble: 1,
            timestamp_us: 10_000,
        };
        let m3 = MtcQuarterFrameMessage {
            piece_index: 3,
            nibble: 2,
            timestamp_us: 15_000,
        };
        assert_eq!(reassembler.push_quarter_frame(m0), Ok(None));
        assert_eq!(reassembler.push_quarter_frame(m3), Ok(None));
        assert_eq!(reassembler.out_of_order_resets(), 1);

        let late = MtcQuarterFrameMessage {
            piece_index: 4,
            nibble: 0,
            timestamp_us: 60_000,
        };
        assert_eq!(reassembler.push_quarter_frame(late), Ok(None));
        assert_eq!(reassembler.timeout_resets(), 1);

        let tc_res = SmpteTimecode::new(2, 15, 30, 12, SmpteFrameRate::Fps23976);
        assert!(tc_res.is_ok());
        if let Ok(tc) = tc_res {
            let full = MtcFullFrameMessage {
                timecode: tc,
                timestamp_us: 70_000,
                device_channel: 0x7F,
            };
            let sysex = full.to_sysex();
            let parsed = MtcFullFrameMessage::from_sysex(&sysex, 70_000, true);
            assert_eq!(parsed, Ok(full));
            let ev = reassembler.apply_full_frame(full);
            assert!(matches!(
                ev,
                Ok(MtcDecodedEvent::FullFrameLocate {
                    timecode,
                    device_channel: 0x7F,
                    ..
                }) if timecode == tc
            ));
            assert_eq!(reassembler.full_frame_locates(), 1);
            assert_eq!(reassembler.received_mask(), 0);
        }
    }
}

#[test]
fn test_ltc_80bit_encode_decode_forward_reverse_and_parity() {
    let tc_res = SmpteTimecode::new(11, 59, 59, 29, SmpteFrameRate::Fps2997DropFrame);
    assert!(tc_res.is_ok());
    if let Ok(tc) = tc_res {
        let user_bits = [0xA1, 0xB2, 0xC3, 0xD4];
        let encoded = LtcBitStreamFrame::encode(tc, user_bits, true, 1_000_000);
        let decoded = encoded.decode(SmpteFrameRate::Fps2997DropFrame);
        assert!(decoded.is_ok());
        if let Ok(frame) = decoded {
            assert_eq!(frame.timecode, tc);
            assert_eq!(frame.user_bits, user_bits);
            assert!(frame.drop_frame_flag);
            assert!(frame.color_frame_flag);
            assert_eq!(frame.direction, LtcDirection::Forward);
            assert!(frame.parity_valid);
        }

        let reversed = encoded.reversed_bit_order();
        let rev_decoded = reversed.decode(SmpteFrameRate::Fps2997DropFrame);
        assert!(rev_decoded.is_ok());
        if let Ok(frame) = rev_decoded {
            assert_eq!(frame.timecode, tc);
            assert_eq!(frame.direction, LtcDirection::Reverse);
            assert!(frame.parity_valid);
        }

        let wrong_rate = encoded.decode(SmpteFrameRate::Fps30);
        assert!(matches!(
            wrong_rate,
            Err(TimecodeSyncError::InvalidLtcWord { .. })
        ));
    }
}

#[test]
fn test_clock_pull_rate_limiter_clamp_slew_and_deadband() {
    let cfg = PullRateLimiterConfig {
        max_pull_ppm: 100.0,
        max_slew_ppm_per_sec: 200.0,
        phase_deadband_us: 100.0,
        proportional_gain_ppm_per_ms: 80.0,
        integral_gain_ppm_per_ms_sec: 10.0,
        hard_jam_threshold_frames: 2.0,
    };
    let ctrl_res = ClockPullController::new(cfg);
    assert!(ctrl_res.is_ok());
    if let Ok(mut ctrl) = ctrl_res {
        let dead = ctrl.update(40.0, 0.04);
        assert!(dead.is_ok());
        if let Ok(res) = dead {
            assert!(res.in_deadband);
            assert_eq!(res.effective_pull_ppm, 0.0);
        }
        assert_eq!(ctrl.deadband_suppressed_count(), 1);

        let large = ctrl.update(5_000.0, 0.1);
        assert!(large.is_ok());
        if let Ok(res) = large {
            assert!(res.was_clamped);
            assert!(res.was_slew_limited);
            assert!((res.effective_pull_ppm - 20.0).abs() < 1.0e-6);
        }

        for _ in 0..10 {
            assert!(ctrl.update(5_000.0, 0.1).is_ok());
        }
        assert!((ctrl.current_pull_ppm() - 100.0).abs() < 1.0e-6);
        assert!(ctrl.clamp_hit_count() >= 1);
        assert!(ctrl.slew_limit_hit_count() >= 1);

        let decayed = ctrl.decay_toward_zero(50.0, 0.5);
        assert!((decayed - 75.0).abs() < 1.0e-6);
    }
}

#[test]
fn test_flywheel_entry_relock_and_expiration_to_lost() {
    let registry = TimecodeSyncPresetRegistry::with_studio_defaults();
    let engine_res = registry.instantiate_engine("film_post_23976_ltc");
    assert!(engine_res.is_ok());
    if let Ok(mut engine) = engine_res {
        let frame_us = SmpteFrameRate::Fps23976.frame_duration_us().round() as u64;
        let mut tc = SmpteTimecode::zero(SmpteFrameRate::Fps23976);
        let mut now_us = 1_000_000u64;

        for _ in 0..4 {
            let ltc = LtcBitStreamFrame::encode(tc, [0; 4], false, now_us);
            assert!(engine.on_ltc_frame(&ltc).is_ok());
            tc = tc.advance_frames(1);
            now_us += frame_us;
        }
        assert_eq!(engine.state(), SyncLockState::Locked);

        now_us += frame_us * 4;
        let entered = engine.advance_audio_block(512, now_us);
        assert!(entered.is_ok());
        if let Ok(dec) = entered {
            assert_eq!(dec.action, SyncActionKind::EnteredFlywheel);
            assert!(matches!(dec.state, SyncLockState::Flywheel { .. }));
        }

        now_us += frame_us;
        let r1 = LtcBitStreamFrame::encode(engine.local_timecode(), [0; 4], false, now_us);
        assert!(engine.on_ltc_frame(&r1).is_ok());
        now_us += frame_us;
        let r2 = LtcBitStreamFrame::encode(
            engine.local_timecode().advance_frames(1),
            [0; 4],
            false,
            now_us,
        );
        let relocked = engine.on_ltc_frame(&r2);
        assert!(relocked.is_ok());
        if let Ok(dec) = relocked {
            assert_eq!(dec.action, SyncActionKind::RelockedFromFlywheel);
            assert_eq!(dec.state, SyncLockState::Locked);
        }

        now_us += frame_us * 5;
        assert!(engine.advance_audio_block(512, now_us).is_ok());
        assert!(matches!(engine.state(), SyncLockState::Flywheel { .. }));

        now_us += 2_000_000;
        let expired = engine.advance_audio_block(512, now_us);
        assert!(expired.is_ok());
        if let Ok(dec) = expired {
            assert_eq!(dec.action, SyncActionKind::FlywheelExpiredLost);
            assert_eq!(dec.state, SyncLockState::Lost);
        }

        let snap = engine.health_snapshot();
        assert_eq!(snap.flywheel_entries, 2);
        assert_eq!(snap.flywheel_relocks, 1);
        assert_eq!(snap.flywheel_timeouts, 1);
    }
}

#[test]
fn test_jam_sync_windowed_and_jam_once_drift_behavior() {
    let registry = TimecodeSyncPresetRegistry::with_studio_defaults();
    let pal_res = registry.instantiate_engine("broadcast_pal_25_jam_windowed");
    assert!(pal_res.is_ok());
    if let Ok(mut engine) = pal_res {
        let mut tc = SmpteTimecode::zero(SmpteFrameRate::Fps25);
        let mut now_us = 100_000u64;
        for _ in 0..4 {
            assert!(engine.on_external_frame(tc, now_us).is_ok());
            tc = tc.advance_frames(1);
            now_us += 40_000;
        }
        assert_eq!(engine.state(), SyncLockState::JamFreeRunning);

        let small_drift = engine.on_external_frame(tc, now_us + 1_000);
        assert!(small_drift.is_ok());
        if let Ok(dec) = small_drift {
            assert_eq!(dec.action, SyncActionKind::JamDecoupledIgnored);
        }

        now_us += 41_000;
        tc = tc.advance_frames(1);
        let big_drift = engine.on_external_frame(tc, now_us + 30_000);
        assert!(big_drift.is_ok());
        if let Ok(dec) = big_drift {
            assert_eq!(dec.action, SyncActionKind::JamWindowDriftCorrected);
            assert!(dec.effective_pull_ppm < 0.0);
        }
        assert_eq!(engine.health_snapshot().jam_window_corrections, 1);
    }

    if let Ok(base_cfg) = registry.get("broadcast_pal_25_jam_windowed") {
        let mut once_cfg = base_cfg.clone();
        once_cfg.spec_id = "custom_jam_once_25".to_string();
        once_cfg.jam_mode = JamSyncMode::JamSyncOnce;
        if let Ok(mut once_engine) = TimecodeSyncEngine::new(once_cfg) {
            if let Ok(anchor) = SmpteTimecode::new(1, 0, 0, 0, SmpteFrameRate::Fps25) {
                assert!(once_engine.manual_rejam(anchor, 50_000).is_ok());
                assert_eq!(once_engine.state(), SyncLockState::JamFreeRunning);
                let far_tc = anchor.advance_frames(15);
                let ignored = once_engine.on_external_frame(far_tc, 90_000);
                assert!(ignored.is_ok());
                if let Ok(dec) = ignored {
                    assert_eq!(dec.action, SyncActionKind::JamDecoupledIgnored);
                }
            }
        }
    }
}

#[test]
fn test_mtc_engine_end_to_end_and_source_guards() {
    let registry = TimecodeSyncPresetRegistry::with_studio_defaults();
    let engine_res = registry.instantiate_engine("live_stage_30_mtc_flywheel");
    assert!(engine_res.is_ok());
    if let Ok(mut engine) = engine_res {
        let tc0 = SmpteTimecode::zero(SmpteFrameRate::Fps30);
        let ltc_wrong = LtcBitStreamFrame::encode(tc0, [0; 4], false, 10_000);
        assert!(matches!(
            engine.on_ltc_frame(&ltc_wrong),
            Err(TimecodeSyncError::SourceMismatch { .. })
        ));

        let mut base_us = 200_000u64;
        for cycle in 0..3u64 {
            let cycle_tc = tc0.advance_frames((cycle * 2) as i64);
            let qfs = MtcReassembler::encode_timecode_to_quarter_frames(
                cycle_tc,
                base_us,
                MtcDirection::Forward,
            );
            let mut last_dec = None;
            for qf in qfs {
                let res = engine.on_mtc_quarter_frame(qf);
                assert!(res.is_ok());
                if let Ok(Some(d)) = res {
                    last_dec = Some(d);
                }
            }
            assert!(last_dec.is_some());
            base_us += 66_667;
        }
        assert_eq!(engine.state(), SyncLockState::Locked);
        assert_eq!(engine.health_snapshot().mtc_assembled_frames, 3);

        if let Ok(locate_tc) = SmpteTimecode::new(3, 0, 0, 0, SmpteFrameRate::Fps30) {
            let full = MtcFullFrameMessage {
                timecode: locate_tc,
                timestamp_us: base_us + 20_000,
                device_channel: 0x7F,
            };
            let located = engine.on_mtc_full_frame(full);
            assert!(located.is_ok());
            if let Ok(d) = located {
                assert_eq!(d.action, SyncActionKind::ManualRejamApplied);
                assert_eq!(d.local_timecode, locate_tc);
            }
        }
    }
}

#[test]
fn test_presets_audit_determinism_and_chinese_error_messages() {
    let registry = TimecodeSyncPresetRegistry::with_studio_defaults();
    assert_eq!(registry.preset_ids().len(), 4);
    assert_eq!(registry.supported_rates().len(), 5);

    let audit_a = registry.audit_all_presets();
    let audit_b = registry.audit_all_presets();
    assert!(audit_a.is_ok());
    assert_eq!(audit_a, audit_b);

    let missing = registry.get("nonexistent_preset");
    assert!(missing.is_err());
    if let Err(err) = missing {
        assert!(err.to_string().contains("未找到"));
    }

    let bad_cfg = TimecodeSyncSpecConfig {
        spec_id: String::new(),
        source: TimecodeSourceKind::LtcAudio,
        frame_rate: SmpteFrameRate::Fps30,
        sample_rate_hz: 48_000,
        jam_mode: JamSyncMode::ContinuousLock,
        jam_reacquire_drift_ms: 2.0,
        max_jitter_us: 200.0,
        flywheel: FlywheelConfig::default(),
        pull_limiter: PullRateLimiterConfig::default(),
        mtc_config: MtcReassemblerConfig::default(),
    };
    let err = TimecodeSyncEngine::new(bad_cfg);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("不能为空"));
    }
}
