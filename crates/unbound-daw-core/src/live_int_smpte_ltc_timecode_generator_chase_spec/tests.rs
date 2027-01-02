use super::*;

fn err_str<E: core::fmt::Display>(err: E) -> String {
    format!("{err}")
}

fn synthetic_event(tc: SmpteTimecode, end_sample: u64, duration_samples: f64) -> DecodedFrameEvent {
    DecodedFrameEvent {
        frame: DecodedLtcFrame {
            timecode: tc,
            user_bits: LtcUserBits::zero(),
            flags: LtcFrameFlags::for_rate(tc.rate),
            direction: PlaybackDirection::Forward,
            bpc_bit: false,
            parity_valid: true,
        },
        frame_end_sample: end_sample,
        frame_duration_samples: duration_samples,
        observed_speed_ratio: 1.0,
        signal_rms_dbfs: -12.0,
    }
}

#[test]
fn test_all_smpte_frame_rates_metadata_and_day_totals() -> Result<(), String> {
    let rates = SmpteFrameRate::all_rates();
    assert_eq!(rates.len(), 6);
    for rate in rates {
        assert!(rate.exact_fps() > 23.0 && rate.exact_fps() <= 30.0);
        assert!(rate.bit_rate_hz() > 1_900.0 && rate.bit_rate_hz() <= 2_400.0);
        assert!(rate.frame_duration_us() > 33_000.0 && rate.frame_duration_us() < 42_000.0);
        assert!(!rate.label_zh().is_empty());
        let spf = rate.samples_per_frame(48_000).map_err(err_str)?;
        let half = rate.half_bit_samples(48_000).map_err(err_str)?;
        assert!((spf / 160.0 - half).abs() < 1e-9);
    }
    assert!(SmpteFrameRate::Fps2997Drop.is_drop_frame());
    assert!(SmpteFrameRate::Fps23976.is_ntsc_pulldown());
    assert!(!SmpteFrameRate::Fps25.is_ntsc_pulldown());
    assert_eq!(SmpteFrameRate::Fps24.max_frames_per_day(), 2_073_600);
    assert_eq!(SmpteFrameRate::Fps25.max_frames_per_day(), 2_160_000);
    assert_eq!(SmpteFrameRate::Fps30.max_frames_per_day(), 2_592_000);
    assert_eq!(SmpteFrameRate::Fps2997Drop.max_frames_per_day(), 2_589_408);
    assert!(matches!(
        SmpteFrameRate::Fps25.samples_per_frame(4_000),
        Err(LtcSpecError::InvalidSampleRate(4_000))
    ));
    Ok(())
}

#[test]
fn test_drop_frame_2997_boundaries_and_roundtrip() -> Result<(), String> {
    let rate = SmpteFrameRate::Fps2997Drop;
    let invalid_00 = SmpteTimecode::new(0, 1, 0, 0, rate);
    assert!(matches!(
        invalid_00,
        Err(LtcSpecError::InvalidDropFrameTimecode(0, 1, 0, 0))
    ));
    let invalid_01 = SmpteTimecode::new(1, 23, 0, 1, rate);
    assert!(matches!(
        invalid_01,
        Err(LtcSpecError::InvalidDropFrameTimecode(1, 23, 0, 1))
    ));

    let valid_tenth = SmpteTimecode::new(0, 10, 0, 0, rate).map_err(err_str)?;
    assert_eq!(valid_tenth.to_total_frames(), 17_982);
    assert_eq!(
        SmpteTimecode::from_total_frames(17_982, rate).map_err(err_str)?,
        valid_tenth
    );

    let before_drop = SmpteTimecode::new(0, 0, 59, 29, rate).map_err(err_str)?;
    let after_drop = before_drop.advance_frames(1).map_err(err_str)?;
    assert_eq!(
        after_drop,
        SmpteTimecode::new(0, 1, 0, 2, rate).map_err(err_str)?
    );
    assert_eq!(after_drop.format_standard(), "00:01:00;02");

    let before_tenth = SmpteTimecode::new(0, 9, 59, 29, rate).map_err(err_str)?;
    let at_tenth = before_tenth.advance_frames(1).map_err(err_str)?;
    assert_eq!(at_tenth, valid_tenth);

    for step in [0u64, 1, 1_799, 1_800, 17_981, 17_982, 107_892, 2_589_407] {
        let tc = SmpteTimecode::from_total_frames(step, rate).map_err(err_str)?;
        assert_eq!(tc.to_total_frames(), step);
    }
    assert!(matches!(
        SmpteTimecode::from_total_frames(2_589_408, rate),
        Err(LtcSpecError::TotalFramesOutOfRange(_, _))
    ));
    Ok(())
}

#[test]
fn test_timecode_wrap_diff_microseconds_and_parsing() -> Result<(), String> {
    let rate = SmpteFrameRate::Fps25;
    let last = SmpteTimecode::new(23, 59, 59, 24, rate).map_err(err_str)?;
    let wrapped = last.advance_frames(1).map_err(err_str)?;
    assert_eq!(wrapped, SmpteTimecode::zero(rate));
    let back = wrapped.advance_frames(-1).map_err(err_str)?;
    assert_eq!(back, last);
    assert_eq!(wrapped.diff_frames(last).map_err(err_str)?, 1);
    assert_eq!(last.diff_frames(wrapped).map_err(err_str)?, -1);

    let mismatch = last.diff_frames(SmpteTimecode::zero(SmpteFrameRate::Fps30));
    assert!(matches!(
        mismatch,
        Err(LtcSpecError::FrameRateMismatch(_, _))
    ));

    let tc = SmpteTimecode::new(1, 2, 3, 10, rate).map_err(err_str)?;
    let us = tc.to_microseconds();
    assert_eq!(
        SmpteTimecode::from_microseconds(us, rate).map_err(err_str)?,
        tc
    );

    let parsed = SmpteTimecode::parse_standard("01:02:03:10", rate).map_err(err_str)?;
    assert_eq!(parsed, tc);
    assert_eq!(parsed.format_standard(), "01:02:03:10");

    assert!(matches!(
        SmpteTimecode::parse_standard("bad-tc", rate),
        Err(LtcSpecError::InvalidTimecodeFormat(_))
    ));
    assert!(matches!(
        SmpteTimecode::new(24, 0, 0, 0, rate),
        Err(LtcSpecError::InvalidTimecodeComponent("小时", _, _))
    ));
    assert!(matches!(
        SmpteTimecode::new(0, 60, 0, 0, rate),
        Err(LtcSpecError::InvalidTimecodeComponent("分钟", _, _))
    ));
    assert!(matches!(
        SmpteTimecode::new(0, 0, 60, 0, rate),
        Err(LtcSpecError::InvalidTimecodeComponent("秒", _, _))
    ));
    assert!(matches!(
        SmpteTimecode::new(0, 0, 0, 25, rate),
        Err(LtcSpecError::InvalidTimecodeComponent("帧", _, _))
    ));
    Ok(())
}

#[test]
fn test_ltc_80bit_frame_encode_decode_parity_and_reverse() -> Result<(), String> {
    let ub = LtcUserBits::from_ascii_tag("SHOW").map_err(err_str)?;
    assert_eq!(ub.to_metadata_map().len(), 8);
    assert!(matches!(
        LtcUserBits::from_slice(&[1, 2, 3]),
        Err(LtcSpecError::InvalidLength(_, _, 3))
    ));

    for rate in [
        SmpteFrameRate::Fps24,
        SmpteFrameRate::Fps25,
        SmpteFrameRate::Fps2997Drop,
        SmpteFrameRate::Fps30,
    ] {
        let tc = SmpteTimecode::new(12, 34, 56, 18, rate).map_err(err_str)?;
        let flags = LtcFrameFlags {
            drop_frame: rate.is_drop_frame(),
            color_frame: true,
            bgf0: true,
            bgf1: false,
            bgf2: true,
        };
        let encoded = LtcBinaryFrame::encode(tc, ub, flags).map_err(err_str)?;
        assert_eq!(encoded.sync_word_u16(), 0x3FFD);
        assert!(encoded.verify_even_parity());

        let decoded = encoded.decode(rate).map_err(err_str)?;
        assert_eq!(decoded.timecode, tc);
        assert_eq!(decoded.user_bits, ub);
        assert!(decoded.flags.color_frame);
        assert!(decoded.flags.bgf0);
        assert!(decoded.flags.bgf2);
        assert_eq!(decoded.direction, PlaybackDirection::Forward);
        assert!(decoded.parity_valid);

        let rev = encoded.reversed();
        let rev_decoded = rev.decode(rate).map_err(err_str)?;
        assert_eq!(rev_decoded.timecode, tc);
        assert_eq!(rev_decoded.direction, PlaybackDirection::Reverse);
    }

    let bad = LtcBinaryFrame::from_bytes([0u8; 10]);
    assert!(matches!(
        bad.decode(SmpteFrameRate::Fps30),
        Err(LtcSpecError::InvalidSyncWord(0))
    ));
    assert!(matches!(
        LtcBinaryFrame::from_bits(&[true; 64]),
        Err(LtcSpecError::InvalidLength(_, _, 64))
    ));
    Ok(())
}

#[test]
fn test_bmc_generator_and_decoder_end_to_end_loopback_multi_rate() -> Result<(), String> {
    let cases = [
        (48_000u32, SmpteFrameRate::Fps24, (1, 0, 0, 0)),
        (48_000u32, SmpteFrameRate::Fps25, (2, 15, 30, 10)),
        (48_000u32, SmpteFrameRate::Fps2997Drop, (0, 0, 59, 26)),
        (96_000u32, SmpteFrameRate::Fps30, (10, 20, 30, 5)),
    ];

    for (sr, rate, (h, m, s, f)) in cases {
        let mut cfg = LtcGeneratorConfig::standard(sr, rate);
        cfg.default_user_bits = LtcUserBits::from_ascii_tag("DAW1").map_err(err_str)?;
        let mut generator = LtcAudioGenerator::new(cfg).map_err(err_str)?;
        let start = SmpteTimecode::new(h, m, s, f, rate).map_err(err_str)?;
        generator.start_at(start).map_err(err_str)?;
        assert_eq!(generator.state(), GeneratorRunState::Running);

        let pcm = generator.render_frames(8).map_err(err_str)?;
        assert!(generator.total_frames_emitted() >= 7);

        let dc: f64 = pcm.iter().map(|&v| f64::from(v)).sum::<f64>() / pcm.len() as f64;
        assert!(dc.abs() < 0.02);

        let mut decoder =
            LtcAudioDecoder::new(DecoderConfig::standard(sr, rate)).map_err(err_str)?;
        let events = decoder.feed_samples(&pcm, 0).map_err(err_str)?;
        assert!(events.len() >= 6);
        assert!(decoder.signal_present());

        for idx in 1..events.len() {
            let step = events[idx]
                .frame
                .timecode
                .diff_frames(events[idx - 1].frame.timecode)
                .map_err(err_str)?;
            assert_eq!(step, 1);
            assert_eq!(events[idx].frame.user_bits.bytes, *b"DAW1");
            assert!(events[idx].frame.parity_valid);
            assert!(events[idx].signal_rms_dbfs > -20.0);
        }

        let silence = vec![0.0_f32; 4096];
        let silent_events = decoder
            .feed_samples(&silence, pcm.len() as u64)
            .map_err(err_str)?;
        assert!(silent_events.is_empty());
        assert!(!decoder.signal_present());
        decoder.reset();
        assert!(!decoder.signal_present());
    }
    Ok(())
}

#[test]
fn test_generator_stop_pause_and_validation() -> Result<(), String> {
    let mut cfg = LtcGeneratorConfig::standard(48_000, SmpteFrameRate::Fps25);
    cfg.freewheel_on_stop = true;
    let mut generator = LtcAudioGenerator::new(cfg).map_err(err_str)?;
    let mut buf = vec![0.0_f32; 256];
    let stopped_report = generator.render_samples(&mut buf).map_err(err_str)?;
    assert_eq!(stopped_report.peak_amplitude, 0.0);

    let start = SmpteTimecode::new(0, 5, 0, 0, SmpteFrameRate::Fps25).map_err(err_str)?;
    generator.start_at(start).map_err(err_str)?;
    generator
        .set_user_bits(LtcUserBits::from_ascii_tag("LIVE").map_err(err_str)?)
        .map_err(err_str)?;
    generator.stop();
    assert_eq!(generator.state(), GeneratorRunState::PausedHold);
    let _hold_pcm = generator.render_frames(2).map_err(err_str)?;
    assert_eq!(generator.current_timecode(), start);

    let mut bad_cfg = LtcGeneratorConfig::standard(48_000, SmpteFrameRate::Fps25);
    bad_cfg.output_level_dbfs = 2.0;
    assert!(matches!(
        bad_cfg.validate(),
        Err(LtcSpecError::InvalidConfig(_))
    ));

    let mut bad_rise = LtcGeneratorConfig::standard(48_000, SmpteFrameRate::Fps25);
    bad_rise.rise_time_us = 200.0;
    assert!(matches!(
        bad_rise.validate(),
        Err(LtcSpecError::InvalidConfig(_))
    ));
    assert!(matches!(
        generator.render_samples(&mut []),
        Err(LtcSpecError::InvalidLength(_, _, 0))
    ));
    Ok(())
}

#[test]
fn test_frame_rate_locker_detection_lock_and_conflict() -> Result<(), String> {
    let mut cfg = FrameRateLockConfig::standard(48_000);
    cfg.confirm_frames = 3;
    let mut locker = FrameRateLocker::new(cfg).map_err(err_str)?;
    assert_eq!(locker.state(), FrameRateLockState::Unlocked);
    assert_eq!(locker.locked_rate(), None);

    let spf25 = SmpteFrameRate::Fps25
        .samples_per_frame(48_000)
        .map_err(err_str)?;
    for idx in 0..3u64 {
        let tc = SmpteTimecode::new(0, 0, 0, idx as u8, SmpteFrameRate::Fps25).map_err(err_str)?;
        let ev = synthetic_event(tc, (idx + 1) * 1920, spf25);
        locker.observe_frame(&ev).map_err(err_str)?;
    }
    assert_eq!(locker.locked_rate(), Some(SmpteFrameRate::Fps25));
    assert!(locker.observed_rates().contains(&SmpteFrameRate::Fps25));

    let spf2997 = SmpteFrameRate::Fps2997Drop
        .samples_per_frame(48_000)
        .map_err(err_str)?;
    let conflict_tc =
        SmpteTimecode::new(0, 0, 0, 5, SmpteFrameRate::Fps2997Drop).map_err(err_str)?;
    let conflict_ev = synthetic_event(conflict_tc, 8_000, spf2997);
    let st = locker.observe_frame(&conflict_ev).map_err(err_str)?;
    assert!(matches!(
        st,
        FrameRateLockState::Conflict {
            locked_rate: SmpteFrameRate::Fps25,
            observed_rate: SmpteFrameRate::Fps2997Drop,
            mismatch_count: 1
        }
    ));

    locker.unlock();
    assert_eq!(locker.state(), FrameRateLockState::Unlocked);
    locker.force_rate(SmpteFrameRate::Fps30, 10_000);
    assert_eq!(locker.locked_rate(), Some(SmpteFrameRate::Fps30));
    Ok(())
}

#[test]
fn test_chase_engine_acquire_pll_freewheel_recovery_and_exhaustion() -> Result<(), String> {
    let rate = SmpteFrameRate::Fps25;
    let spf = rate.samples_per_frame(48_000).map_err(err_str)?;
    let mut cfg = ChaseConfig::standard(48_000, rate);
    cfg.acquire_consecutive_frames = 3;
    cfg.freewheel_max_frames = 4;
    cfg.offset_frames = 2;

    let mut engine = LtcChaseEngine::new(cfg).map_err(err_str)?;
    assert_eq!(engine.state(), ChaseState::Idle);

    for idx in 0..3u64 {
        let tc = SmpteTimecode::new(1, 0, 0, idx as u8, rate).map_err(err_str)?;
        let out = engine
            .on_decoded_frame(&synthetic_event(tc, (idx + 1) * 1920, spf))
            .map_err(err_str)?;
        if idx < 2 {
            assert!(matches!(out.state, ChaseState::Acquiring { .. }));
        } else {
            assert_eq!(out.state, ChaseState::Locked);
            assert_eq!(out.transition, ChaseTransition::AcquiredLock);
            assert_eq!(out.output_timecode.frames, 4);
        }
    }

    let drift_tc = SmpteTimecode::new(1, 0, 0, 3, rate).map_err(err_str)?;
    let drift_out = engine
        .on_decoded_frame(&synthetic_event(drift_tc, 4 * 1920 - 6, spf))
        .map_err(err_str)?;
    assert_eq!(drift_out.state, ChaseState::Locked);
    assert!(drift_out.varispeed_ppm > 0.0);
    assert!(engine.current_varispeed_ppm().abs() <= 5_000.0);

    let miss1 = engine.on_frame_missed(5 * 1920).map_err(err_str)?;
    assert!(miss1.freewheel_active);
    assert_eq!(miss1.transition, ChaseTransition::EnteredFreewheel);
    assert_eq!(miss1.output_timecode.frames, 6);

    let miss2 = engine.on_frame_missed(6 * 1920).map_err(err_str)?;
    assert!(miss2.freewheel_active);
    assert_eq!(miss2.output_timecode.frames, 7);

    let rec_tc = SmpteTimecode::new(1, 0, 0, 6, rate).map_err(err_str)?;
    let rec_out = engine
        .on_decoded_frame(&synthetic_event(rec_tc, 7 * 1920, spf))
        .map_err(err_str)?;
    assert_eq!(rec_out.state, ChaseState::Locked);
    assert_eq!(rec_out.transition, ChaseTransition::RecoveredFromFreewheel);
    assert_eq!(engine.total_dropouts(), 1);

    let jump_tc = SmpteTimecode::new(1, 0, 10, 0, rate).map_err(err_str)?;
    let jump_out = engine
        .on_decoded_frame(&synthetic_event(jump_tc, 8 * 1920, spf))
        .map_err(err_str)?;
    assert_eq!(jump_out.transition, ChaseTransition::HardJumpRelock);
    assert_eq!(
        engine
            .transition_counts()
            .get(&ChaseTransition::HardJumpRelock)
            .copied(),
        Some(1)
    );

    let mut exhausted = false;
    for step in 0..5u64 {
        let m = engine.on_frame_missed((9 + step) * 1920).map_err(err_str)?;
        if m.state == ChaseState::DropoutHold {
            assert_eq!(m.transition, ChaseTransition::FreewheelExhausted);
            exhausted = true;
            break;
        }
    }
    assert!(exhausted);
    assert!(!engine.audit_log().is_empty());
    assert!(
        engine
            .transition_counts()
            .contains_key(&ChaseTransition::AcquiredLock)
    );
    Ok(())
}

#[test]
fn test_jam_sync_permanent_freewheel_and_compliance_summary() -> Result<(), String> {
    let rate = SmpteFrameRate::Fps30;
    let spf = rate.samples_per_frame(48_000).map_err(err_str)?;
    let mut chase_cfg = ChaseConfig::standard(48_000, rate);
    chase_cfg.acquire_consecutive_frames = 1;
    chase_cfg.freewheel_max_frames = 3;
    chase_cfg.jam_sync_permanent_freewheel = true;

    let mut engine = LtcChaseEngine::new(chase_cfg.clone()).map_err(err_str)?;
    let tc0 = SmpteTimecode::new(0, 0, 0, 0, rate).map_err(err_str)?;
    engine
        .on_decoded_frame(&synthetic_event(tc0, 1600, spf))
        .map_err(err_str)?;
    assert_eq!(engine.state(), ChaseState::Locked);

    for idx in 1..=10u64 {
        let step = engine.on_frame_missed((idx + 1) * 1600).map_err(err_str)?;
        assert!(step.freewheel_active);
        assert_eq!(step.output_timecode.frames, idx as u8);
    }

    let wrong_rate_tc = SmpteTimecode::zero(SmpteFrameRate::Fps25);
    let ignored = engine
        .on_decoded_frame(&synthetic_event(wrong_rate_tc, 20_000, 1920.0))
        .map_err(err_str)?;
    assert_eq!(ignored.transition, ChaseTransition::RateConflictIgnored);

    let gen_cfg = LtcGeneratorConfig::standard(48_000, rate);
    let summary = gen_cfg.compliance_summary_zh(&chase_cfg).map_err(err_str)?;
    assert!(summary.contains("SMPTE LTC"));
    assert!(summary.contains("48000 Hz"));
    Ok(())
}

#[test]
fn test_all_errors_display_simplified_chinese() {
    let errors = [
        LtcSpecError::InvalidTimecodeComponent("帧", 31, 29),
        LtcSpecError::InvalidDropFrameTimecode(0, 1, 0, 0),
        LtcSpecError::InvalidTimecodeFormat("xx".to_string()),
        LtcSpecError::InvalidSampleRate(100),
        LtcSpecError::InvalidLength("LTC 帧比特", 80, 40),
        LtcSpecError::InvalidSyncWord(0x1234),
        LtcSpecError::InvalidConfig("越界".to_string()),
        LtcSpecError::FrameRateMismatch(SmpteFrameRate::Fps25, SmpteFrameRate::Fps30),
        LtcSpecError::TotalFramesOutOfRange(9_999_999, 2_591_999),
    ];
    for err in errors {
        let msg = format!("{err}");
        assert!(
            msg.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}

#[test]
fn test_decoder_non_finite_resilience_and_config_bounds() -> Result<(), String> {
    let mut bad_dec = DecoderConfig::standard(48_000, SmpteFrameRate::Fps25);
    bad_dec.hysteresis_threshold = 0.9;
    assert!(matches!(
        bad_dec.validate(),
        Err(LtcSpecError::InvalidConfig(_))
    ));

    let mut bad_lock = FrameRateLockConfig::standard(48_000);
    bad_lock.confirm_frames = 0;
    assert!(matches!(
        bad_lock.validate(),
        Err(LtcSpecError::InvalidConfig(_))
    ));

    let mut bad_chase = ChaseConfig::standard(48_000, SmpteFrameRate::Fps25);
    bad_chase.freewheel_max_frames = 0;
    assert!(matches!(
        bad_chase.validate(),
        Err(LtcSpecError::InvalidConfig(_))
    ));

    let mut decoder = LtcAudioDecoder::new(DecoderConfig::standard(48_000, SmpteFrameRate::Fps25))
        .map_err(err_str)?;
    let corrupted = vec![f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, 0.0];
    let events = decoder.feed_samples(&corrupted, 0).map_err(err_str)?;
    assert!(events.is_empty());
    assert!(!decoder.signal_present());
    Ok(())
}

#[test]
fn test_full_pipeline_generator_decoder_locker_chase_with_dropout() -> Result<(), String> {
    let rate = SmpteFrameRate::Fps2997Drop;
    let sr = 48_000u32;
    let mut generator =
        LtcAudioGenerator::new(LtcGeneratorConfig::standard(sr, rate)).map_err(err_str)?;
    let start = SmpteTimecode::new(0, 0, 59, 24, rate).map_err(err_str)?;
    generator.start_at(start).map_err(err_str)?;

    let mut decoder = LtcAudioDecoder::new(DecoderConfig::standard(sr, rate)).map_err(err_str)?;
    let mut lock_cfg = FrameRateLockConfig::standard(sr);
    lock_cfg.confirm_frames = 3;
    let mut locker = FrameRateLocker::new(lock_cfg).map_err(err_str)?;
    let mut chase_cfg = ChaseConfig::standard(sr, rate);
    chase_cfg.acquire_consecutive_frames = 3;
    chase_cfg.freewheel_max_frames = 8;
    let mut chase = LtcChaseEngine::new(chase_cfg).map_err(err_str)?;

    let pcm = generator.render_frames(10).map_err(err_str)?;
    let events = decoder.feed_samples(&pcm, 0).map_err(err_str)?;
    assert!(events.len() >= 8);

    for ev in &events {
        locker.observe_frame(ev).map_err(err_str)?;
        chase.on_decoded_frame(ev).map_err(err_str)?;
    }
    assert_eq!(locker.locked_rate(), Some(rate));
    assert_eq!(chase.state(), ChaseState::Locked);

    let last_pos = events[events.len() - 1].frame_end_sample;
    let fw1 = chase.on_frame_missed(last_pos + 1602).map_err(err_str)?;
    assert!(fw1.freewheel_active);
    let fw2 = chase.on_frame_missed(last_pos + 3204).map_err(err_str)?;
    assert!(fw2.freewheel_active);
    assert_eq!(chase.total_dropouts(), 1);
    Ok(())
}
