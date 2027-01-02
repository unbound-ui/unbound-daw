use super::{
    AvOffsetCalibration, AvOffsetConfig, BiphaseMarkDecoder, BiphaseMarkEncoder, FlywheelPolicy,
    JamSyncConfig, JamSyncController, JamSyncState, LtcError, LtcFrameBits, SmpteFrameRate,
    SmpteTimecode,
};

#[test]
fn frame_rate_metadata_and_durations() -> Result<(), LtcError> {
    let all = SmpteFrameRate::all();
    assert_eq!(all.len(), 5);
    assert_eq!(SmpteFrameRate::Fps23976.nominal_fps(), 24);
    assert_eq!(SmpteFrameRate::Fps24.rate_num(), 24);
    assert_eq!(SmpteFrameRate::Fps25.rate_den(), 1);
    assert!(SmpteFrameRate::Fps2997Df.is_drop_frame());
    assert!(!SmpteFrameRate::Fps30.is_drop_frame());
    assert_eq!(SmpteFrameRate::Fps2997Df.frames_per_hour(), 107_892);
    assert_eq!(SmpteFrameRate::Fps2997Df.frames_per_ten_minutes(), 17_982);
    assert_eq!(SmpteFrameRate::Fps2997Df.frames_per_minute(), 1_798);
    assert_eq!(SmpteFrameRate::Fps30.frames_per_hour(), 108_000);
    assert_eq!(SmpteFrameRate::Fps25.frames_per_day(), 2_160_000);
    assert!((SmpteFrameRate::Fps24.bit_rate_bps() - 1920.0).abs() < 1e-6);
    assert!((SmpteFrameRate::Fps25.frame_duration_us() - 40_000.0).abs() < 1e-6);
    assert_eq!(SmpteFrameRate::Fps2997Df.label(), "29.97fps-DF");

    let spf = SmpteFrameRate::Fps25.samples_per_frame_f64(48_000)?;
    assert!((spf - 1920.0).abs() < 1e-6);
    let hb = SmpteFrameRate::Fps25.biphase_half_bit_samples(48_000)?;
    assert!((hb - 12.0).abs() < 1e-6);
    assert!(matches!(
        SmpteFrameRate::Fps24.samples_per_frame_f64(4_000),
        Err(LtcError::InvalidSampleRate(4_000))
    ));
    Ok(())
}

#[test]
fn timecode_ndf_and_df_round_trip() -> Result<(), LtcError> {
    for rate in SmpteFrameRate::all() {
        let test_frames = [
            0u64, 1, 23, 29, 1_797, 1_798, 1_799, 17_981, 17_982, 107_891,
        ];
        for total in test_frames {
            let tc = SmpteTimecode::from_total_frames(rate, total);
            assert!(tc.validate().is_ok());
            let back = tc.to_total_frames()?;
            assert_eq!(back, total);
        }
    }

    assert!(matches!(
        SmpteTimecode::new(SmpteFrameRate::Fps2997Df, 0, 1, 0, 0),
        Err(LtcError::InvalidDropFramePosition(_))
    ));
    assert!(matches!(
        SmpteTimecode::new(SmpteFrameRate::Fps2997Df, 0, 1, 0, 1),
        Err(LtcError::InvalidDropFramePosition(_))
    ));
    assert!(SmpteTimecode::new(SmpteFrameRate::Fps2997Df, 0, 1, 0, 2).is_ok());
    assert!(SmpteTimecode::new(SmpteFrameRate::Fps2997Df, 0, 10, 0, 0).is_ok());

    let before_drop = SmpteTimecode::new(SmpteFrameRate::Fps2997Df, 0, 0, 59, 29)?;
    let after_drop = before_drop.advance_frames(1)?;
    assert_eq!(after_drop.format_string(), "00:01:00;02");
    let wrapped = after_drop.advance_frames(-2)?;
    assert_eq!(wrapped.format_string(), "00:00:59;28");

    let parsed_df = SmpteTimecode::parse(SmpteFrameRate::Fps2997Df, "01:02:03;04")?;
    assert_eq!(parsed_df.format_string(), "01:02:03;04");
    assert!(matches!(
        SmpteTimecode::parse(SmpteFrameRate::Fps2997Df, "01:02:03:04"),
        Err(LtcError::InvalidFormatString(_))
    ));
    let parsed_ndf = SmpteTimecode::parse(SmpteFrameRate::Fps24, "23:59:59:23")?;
    assert_eq!(parsed_ndf.format_string(), "23:59:59:23");
    let next_day = parsed_ndf.advance_frames(1)?;
    assert_eq!(next_day.format_string(), "00:00:00:00");
    Ok(())
}

#[test]
fn ltc_frame_bits_encode_decode_forward_and_reverse() -> Result<(), LtcError> {
    for rate in SmpteFrameRate::all() {
        let tc = SmpteTimecode::new(rate, 12, 34, 56, 17)?;
        let user_bits = [0x1, 0x2, 0x3, 0x4, 0xA, 0xB, 0xC, 0xD];
        let bgf = [true, false, true];
        let encoded = LtcFrameBits::encode(tc, user_bits, bgf)?;
        assert!(encoded.biphase_polarity_even());
        assert_eq!(encoded.sync_word(), 0xBFFC);

        let (dec_tc, dec_ub, _dec_bgf, rev, parity_ok) = LtcFrameBits::decode(rate, encoded.bytes)?;
        assert_eq!(dec_tc.hours, tc.hours);
        assert_eq!(dec_tc.minutes, tc.minutes);
        assert_eq!(dec_tc.seconds, tc.seconds);
        assert_eq!(dec_tc.frames, tc.frames);
        assert_eq!(dec_ub, user_bits);
        assert!(!rev);
        assert!(parity_ok);

        let rev_bits = encoded.reversed_bits();
        let (rev_tc, rev_ub, _, is_rev, rev_parity) = LtcFrameBits::decode(rate, rev_bits.bytes)?;
        assert_eq!(rev_tc.format_string(), tc.format_string());
        assert_eq!(rev_ub, user_bits);
        assert!(is_rev);
        assert!(rev_parity);
    }

    let tc = SmpteTimecode::new(SmpteFrameRate::Fps25, 1, 2, 3, 4)?;
    assert!(matches!(
        LtcFrameBits::encode(tc, [0x10, 0, 0, 0, 0, 0, 0, 0], [false, false, false]),
        Err(LtcError::InvalidUserBitNibble(0, 0x10))
    ));
    let mut bad = [0u8; 10];
    bad[8] = 0xAA;
    bad[9] = 0x55;
    assert!(matches!(
        LtcFrameBits::decode(SmpteFrameRate::Fps25, bad),
        Err(LtcError::InvalidSyncWord(_))
    ));
    Ok(())
}

#[test]
fn biphase_mark_round_trip_audio_samples() -> Result<(), LtcError> {
    let rate = SmpteFrameRate::Fps25;
    let sr = 48_000u32;
    let mut enc = BiphaseMarkEncoder::new();
    let mut dec = BiphaseMarkDecoder::new(rate, sr)?;
    let mut audio = Vec::new();
    let mut expected_tcs = Vec::new();
    let start = SmpteTimecode::new(rate, 10, 20, 30, 0)?;

    for i in 0..5 {
        let tc = start.advance_frames(i)?;
        let frame = LtcFrameBits::encode(tc, [i as u8; 8], [false, false, false])?;
        let samples = enc.render_frame_samples(&frame, rate, sr, 0.5)?;
        audio.extend_from_slice(&samples);
        expected_tcs.push(tc);
    }

    let decoded = dec.decode_samples(&audio)?;
    assert!(decoded.len() >= 4);
    let mut matched = 0usize;
    for d in &decoded {
        if expected_tcs
            .iter()
            .any(|tc| tc.format_string() == d.timecode.format_string())
        {
            assert!(!d.reverse);
            assert!(d.parity_ok);
            matched += 1;
        }
    }
    assert!(matched >= 4);

    enc.reset();
    dec.reset();
    assert!(matches!(
        dec.decode_samples(&[]),
        Err(LtcError::DecodeBufferTooShort(0))
    ));
    let check_frame = LtcFrameBits::encode(start, [0; 8], [false; 3])?;
    assert!(matches!(
        enc.render_frame_samples(&check_frame, rate, sr, 1.5),
        Err(LtcError::InvalidAmplitude(_))
    ));
    Ok(())
}

#[test]
fn jam_sync_lock_flywheel_dropout_and_jitter() -> Result<(), LtcError> {
    let mut cfg = JamSyncConfig::standard(SmpteFrameRate::Fps25);
    cfg.lock_confirm_frames = 4;
    cfg.dropout_tolerance_frames = 1;
    cfg.max_flywheel_hold_frames = 3;
    cfg.max_jitter_us = 200.0;
    cfg.flywheel_policy = FlywheelPolicy::HoldThenUnlock;
    let mut ctrl = JamSyncController::new(cfg)?;

    let sr = 48_000u32;
    let spf = 1_920u64;
    let mut tc = SmpteTimecode::new(SmpteFrameRate::Fps25, 1, 0, 0, 0)?;
    let mut sample = 0u64;

    for i in 0..4 {
        let snap = ctrl.step_with_external(tc, sample, sr)?;
        if i < 3 {
            assert_eq!(snap.state, JamSyncState::Acquiring);
        } else {
            assert_eq!(snap.state, JamSyncState::Locked);
        }
        tc = tc.advance_frames(1)?;
        sample += spf;
    }

    let d1 = ctrl.step_dropout(spf, sr)?;
    assert_eq!(d1.state, JamSyncState::FlywheelHold);
    assert_eq!(d1.output_timecode.format_string(), "01:00:00:04");

    let d2 = ctrl.step_dropout(spf, sr)?;
    assert_eq!(d2.state, JamSyncState::FlywheelHold);
    assert_eq!(d2.output_timecode.format_string(), "01:00:00:05");

    let d3 = ctrl.step_dropout(spf, sr)?;
    assert_eq!(d3.state, JamSyncState::Unlocked);

    let bad_tc = SmpteTimecode::new(SmpteFrameRate::Fps25, 2, 0, 0, 0)?;
    let jitter_snap = ctrl.step_with_external(bad_tc, sample + spf + 40, sr)?;
    assert!(jitter_snap.jitter_violation);

    let report = ctrl.diagnostic_report();
    assert_eq!(report.state, JamSyncState::Acquiring);
    assert!(
        report
            .event_counts
            .get("进入飞轮保持")
            .copied()
            .unwrap_or(0)
            >= 1
    );
    assert!(report.event_counts.get("抖动超限").copied().unwrap_or(0) >= 1);
    assert!(report.active_faults.contains("外部参考抖动超过门限"));
    assert_eq!(JamSyncState::FlywheelHold.label(), "飞轮保持中");
    Ok(())
}

#[test]
fn av_offset_calibration_and_itu_compliance() -> Result<(), LtcError> {
    let cfg = AvOffsetConfig {
        audio_latency_ms: 10.0,
        video_latency_ms: 35.0,
        fixed_frame_offset: 1,
        subframe_offset_us: 500.0,
        sample_rate_hz: 48_000,
    };
    let cal = AvOffsetCalibration::compute(SmpteFrameRate::Fps25, &cfg)?;
    assert!((cal.net_av_offset_ms - 65.5).abs() < 1e-6);
    assert!(!cal.within_itu_bt1359);
    assert_eq!(cal.whole_frames_shift, 1);

    let tc = SmpteTimecode::new(SmpteFrameRate::Fps25, 0, 0, 10, 5)?;
    let shifted = cal.apply_to_timecode(tc)?;
    assert_eq!(shifted.format_string(), "00:00:10:06");

    let cfg_ok = AvOffsetConfig {
        audio_latency_ms: 5.0,
        video_latency_ms: 25.0,
        fixed_frame_offset: 0,
        subframe_offset_us: 0.0,
        sample_rate_hz: 48_000,
    };
    let cal_ok = AvOffsetCalibration::compute(SmpteFrameRate::Fps24, &cfg_ok)?;
    assert!(cal_ok.within_itu_bt1359);
    assert_eq!(cal_ok.net_offset_samples, 960);

    let mismatch_tc = SmpteTimecode::new(SmpteFrameRate::Fps30, 0, 0, 0, 0)?;
    assert!(matches!(
        cal.apply_to_timecode(mismatch_tc),
        Err(LtcError::InvalidTimecode(_))
    ));
    Ok(())
}
