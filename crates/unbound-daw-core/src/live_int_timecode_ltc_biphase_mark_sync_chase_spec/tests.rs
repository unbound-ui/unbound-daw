use super::*;

fn reverse_all_80_bits(raw: &[u8; 10]) -> [u8; 10] {
    let mut out = [0u8; 10];
    for idx in 0..80 {
        let bit = ((raw[idx / 8] >> (idx % 8)) & 1) != 0;
        if bit {
            let rev = 79 - idx;
            out[rev / 8] |= 1u8 << (rev % 8);
        }
    }
    out
}

#[test]
fn smpte_12m_roundtrip_all_frame_rates_and_user_bits() -> Result<(), LtcSpecError> {
    let cases = [
        (LtcFrameRate::Fps24, 1, 23, 45, 19, true),
        (LtcFrameRate::Fps25, 14, 5, 59, 24, false),
        (LtcFrameRate::Fps2997Df, 0, 1, 0, 2, true),
        (LtcFrameRate::Fps2997Ndf, 23, 59, 59, 29, false),
        (LtcFrameRate::Fps30, 12, 34, 56, 28, true),
    ];
    let ub = LtcUserBits::new([0x1, 0xA, 0x3, 0xF, 0x0, 0x7, 0xC, 0x9], true, false, true)?;
    for (rate, h, m, s, f, color_frame) in cases {
        let tc = LtcTimecode::new(h, m, s, f, rate)?;
        let frame = LtcFrame::new(tc, ub, color_frame)?;
        let bits = frame.encode_bits()?;
        let ones: u32 = bits.iter().map(|b| b.count_ones()).sum();
        assert_eq!(ones % 2, 0);

        let decoded = LtcFrame::decode_bits(&bits, rate, true)?;
        assert_eq!(decoded.timecode, tc);
        assert_eq!(decoded.user_bits, ub);
        assert_eq!(decoded.drop_frame_flag, rate.is_drop_frame());
        assert_eq!(decoded.color_frame_flag, color_frame);
        assert_eq!(decoded.direction, LtcPlaybackDirection::Forward);
    }
    Ok(())
}

#[test]
fn reverse_sync_word_detection_and_decode() -> Result<(), LtcSpecError> {
    let tc = LtcTimecode::new(10, 20, 30, 15, LtcFrameRate::Fps30)?;
    let ub = LtcUserBits::new([2, 4, 6, 8, 10, 12, 14, 15], false, true, false)?;
    let frame = LtcFrame::new(tc, ub, true)?;
    let fwd_bits = frame.encode_bits()?;
    let rev_bits = reverse_all_80_bits(&fwd_bits);

    assert_eq!(LtcFrame::sync_word_forward(), 0x3FFD);
    assert_eq!(LtcFrame::sync_word_reverse(), 0xBFFC);

    let decoded = LtcFrame::decode_bits(&rev_bits, LtcFrameRate::Fps30, true)?;
    assert_eq!(decoded.direction, LtcPlaybackDirection::Reverse);
    assert_eq!(decoded.timecode, tc);
    assert_eq!(decoded.user_bits, ub);
    assert!(decoded.color_frame_flag);
    Ok(())
}

#[test]
fn drop_frame_2997_rules_and_indexing_exactness() -> Result<(), LtcSpecError> {
    let illegal = LtcTimecode::new(0, 1, 0, 0, LtcFrameRate::Fps2997Df);
    assert!(matches!(
        illegal,
        Err(LtcSpecError::DropFrameIllegalTimecode { .. })
    ));
    let illegal_one = LtcTimecode::new(0, 9, 0, 1, LtcFrameRate::Fps2997Df);
    assert!(matches!(
        illegal_one,
        Err(LtcSpecError::DropFrameIllegalTimecode { .. })
    ));

    let tenth_min = LtcTimecode::new(0, 10, 0, 0, LtcFrameRate::Fps2997Df)?;
    assert_eq!(tenth_min.to_frame_index()?, 17_982);
    assert_eq!(
        LtcTimecode::from_frame_index(17_982, LtcFrameRate::Fps2997Df)?,
        tenth_min
    );
    assert_eq!(tenth_min.format_smpte(), "00:10:00;00");

    let before_drop = LtcTimecode::new(0, 0, 59, 29, LtcFrameRate::Fps2997Df)?;
    let after_drop = before_drop.advance_frames(1)?;
    assert_eq!(
        after_drop,
        LtcTimecode::new(0, 1, 0, 2, LtcFrameRate::Fps2997Df)?
    );
    assert_eq!(after_drop.advance_frames(-1)?, before_drop);

    let last_of_day = LtcTimecode::new(23, 59, 59, 29, LtcFrameRate::Fps2997Df)?;
    assert_eq!(
        last_of_day.to_frame_index()?,
        LtcFrameRate::Fps2997Df.frames_per_day() - 1
    );
    let wrapped = last_of_day.advance_frames(1)?;
    assert_eq!(
        wrapped,
        LtcTimecode::new(0, 0, 0, 0, LtcFrameRate::Fps2997Df)?
    );
    assert_eq!(last_of_day.signed_frame_distance(&wrapped)?, 1);
    assert_eq!(wrapped.signed_frame_distance(&last_of_day)?, -1);
    Ok(())
}

#[test]
fn biphase_parity_and_sync_word_error_messages_in_chinese() -> Result<(), LtcSpecError> {
    let tc = LtcTimecode::new(2, 3, 4, 5, LtcFrameRate::Fps25)?;
    let frame = LtcFrame::new(tc, LtcUserBits::zero(), false)?;
    let mut corrupted = frame.encode_bits()?;
    corrupted[0] ^= 0x01;

    let parity_err = LtcFrame::decode_bits(&corrupted, LtcFrameRate::Fps25, true);
    match parity_err {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("双相标记校正位校验失败"));
        }
        Ok(_) => assert!(false),
    }

    let mut bad_sync = frame.encode_bits()?;
    bad_sync[9] ^= 0x01;
    let sync_err = LtcFrame::decode_bits(&bad_sync, LtcFrameRate::Fps25, false);
    match sync_err {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("同步字"));
        }
        Ok(_) => assert!(false),
    }
    Ok(())
}

#[test]
fn biphase_mark_half_cells_and_pcm_forward_reverse_stream() -> Result<(), LtcSpecError> {
    let rate = LtcFrameRate::Fps25;
    let start_tc = LtcTimecode::new(1, 0, 0, 0, rate)?;
    let mut pcm_stream = Vec::new();
    let mut level = -1i8;
    let mut reference_tcs = Vec::new();

    for step in 0..5 {
        let tc = start_tc.advance_frames(step)?;
        reference_tcs.push(tc);
        let frame = LtcFrame::new(tc, LtcUserBits::zero(), false)?;
        let bits = frame.encode_bits()?;
        let half_cells = BiphaseMarkCodec::encode_half_cells(&bits, level)?;
        let decoded_bits = BiphaseMarkCodec::decode_half_cells(&half_cells)?;
        assert_eq!(decoded_bits, bits);

        let samples = BiphaseMarkCodec::encode_pcm_samples(&bits, 48_000, rate, level, 0.8, 1.0)?;
        if let Some(&last_cell) = half_cells.last() {
            level = last_cell;
        }
        pcm_stream.extend_from_slice(&samples);
    }

    let cfg = LtcStreamDecoderConfig::new(48_000, rate)?;
    let mut fwd_decoder = LtcStreamDecoder::new(cfg.clone())?;
    let mut fwd_frames = fwd_decoder.feed_samples(&pcm_stream);
    fwd_frames.extend(fwd_decoder.flush_trailing_edge());
    assert_eq!(fwd_frames.len(), 5);
    for (idx, f) in fwd_frames.iter().enumerate() {
        assert_eq!(f.direction, LtcPlaybackDirection::Forward);
        assert_eq!(f.timecode, reference_tcs[idx]);
    }

    let mut reversed_pcm = pcm_stream.clone();
    reversed_pcm.reverse();
    let mut rev_decoder = LtcStreamDecoder::new(cfg)?;
    let mut rev_frames = rev_decoder.feed_samples(&reversed_pcm);
    rev_frames.extend(rev_decoder.flush_trailing_edge());
    assert_eq!(rev_frames.len(), 5);
    for (idx, f) in rev_frames.iter().enumerate() {
        assert_eq!(f.direction, LtcPlaybackDirection::Reverse);
        assert_eq!(f.timecode, reference_tcs[4 - idx]);
    }
    Ok(())
}

#[test]
fn freewheel_tolerance_recovery_and_holdover_expiry() -> Result<(), LtcSpecError> {
    let rate = LtcFrameRate::Fps30;
    let cfg = LtcFreewheelConfig::new(rate, 3, 4, true)?;
    let mut engine = LtcFreewheelEngine::new(cfg)?;
    let base = LtcTimecode::new(0, 10, 0, 0, rate)?;

    for idx in 0..3 {
        let tc = base.advance_frames(idx)?;
        let frame = LtcFrame::new(tc, LtcUserBits::zero(), false)?;
        let step = engine.on_valid_frame(&frame)?;
        if idx < 2 {
            assert_eq!(step.state, LtcSyncState::Acquiring);
        } else {
            assert_eq!(step.state, LtcSyncState::Locked);
        }
    }

    for drop_idx in 1..=3 {
        let step = engine.on_dropout_tick()?;
        assert_eq!(step.state, LtcSyncState::Freewheeling);
        assert!(step.is_extrapolated);
        assert_eq!(step.consecutive_dropouts, drop_idx);
        assert_eq!(
            step.output_timecode,
            Some(base.advance_frames(2 + i64::from(drop_idx))?)
        );
    }

    let recovered_tc = base.advance_frames(6)?;
    let recovered_frame = LtcFrame::new(recovered_tc, LtcUserBits::zero(), false)?;
    let rec_step = engine.on_valid_frame(&recovered_frame)?;
    assert_eq!(rec_step.state, LtcSyncState::Locked);
    assert_eq!(rec_step.consecutive_dropouts, 0);
    assert!(!rec_step.discontinuity_detected);

    for _ in 0..4 {
        let step = engine.on_dropout_tick()?;
        assert_eq!(step.state, LtcSyncState::Freewheeling);
    }
    let expired = engine.on_dropout_tick()?;
    assert_eq!(expired.state, LtcSyncState::HoldoverExpired);
    assert!(expired.discontinuity_detected);
    assert!(
        engine
            .observed_states()
            .contains(&LtcSyncState::Freewheeling)
    );
    assert!(
        engine
            .observed_states()
            .contains(&LtcSyncState::HoldoverExpired)
    );
    assert_eq!(engine.event_counters().get("freewheel_recovered"), Some(&1));
    assert_eq!(
        engine.event_counters().get("holdover_expirations"),
        Some(&1)
    );
    Ok(())
}

#[test]
fn varispeed_chase_slew_rate_limiting_and_hard_jam() -> Result<(), LtcSpecError> {
    let cfg = LtcChaseConfig::default_broadcast();
    let mut ctrl = LtcPhaseChaseController::new(cfg)?;
    let dt = 0.04;
    let max_step = cfg.max_slew_rate_per_sec * dt;

    let mut prev = ctrl.current_ratio();
    for _ in 0..25 {
        let step = ctrl.step(
            120.0,
            LtcPlaybackDirection::Forward,
            LtcSyncState::Locked,
            dt,
        )?;
        let delta = (step.applied_ratio - prev).abs();
        assert!(delta <= max_step + 1e-12);
        assert!(step.applied_ratio >= cfg.min_varispeed_ratio);
        assert!(step.applied_ratio <= cfg.max_varispeed_ratio);
        prev = step.applied_ratio;
    }
    assert!(ctrl.current_ratio() > 1.01);
    assert!(matches!(ctrl.metrics().get("slew_clamps"), Some(&v) if v >= 1));

    let deadband_step = ctrl.step(0.2, LtcPlaybackDirection::Forward, LtcSyncState::Locked, dt)?;
    assert!(matches!(
        deadband_step.action,
        LtcChaseAction::LockedNominal { .. }
    ));

    let jam_step = ctrl.step(
        750.0,
        LtcPlaybackDirection::Forward,
        LtcSyncState::Locked,
        dt,
    )?;
    assert!(matches!(jam_step.action, LtcChaseAction::HardJam { .. }));
    assert_eq!(ctrl.current_ratio(), 1.0);
    assert_eq!(ctrl.metrics().get("hard_jams"), Some(&1));

    let coast = ctrl.step(
        20.0,
        LtcPlaybackDirection::Forward,
        LtcSyncState::Freewheeling,
        dt,
    )?;
    assert!(matches!(
        coast.action,
        LtcChaseAction::FreewheelCoast { .. }
    ));
    Ok(())
}

#[test]
fn varispeed_pcm_decode_fast_and_slow() -> Result<(), LtcSpecError> {
    let rate = LtcFrameRate::Fps30;
    let base = LtcTimecode::new(3, 15, 20, 0, rate)?;
    for speed in [0.75_f64, 1.5_f64] {
        let mut pcm = Vec::new();
        let mut level = 1i8;
        let mut targets = Vec::new();
        for idx in 0..4 {
            let tc = base.advance_frames(idx)?;
            targets.push(tc);
            let frame = LtcFrame::new(tc, LtcUserBits::zero(), false)?;
            let bits = frame.encode_bits()?;
            let half_cells = BiphaseMarkCodec::encode_half_cells(&bits, level)?;
            let chunk =
                BiphaseMarkCodec::encode_pcm_samples(&bits, 96_000, rate, level, 0.7, speed)?;
            if let Some(&last_cell) = half_cells.last() {
                level = last_cell;
            }
            pcm.extend_from_slice(&chunk);
        }
        let cfg = LtcStreamDecoderConfig::new(96_000, rate)?;
        let mut decoder = LtcStreamDecoder::new(cfg)?;
        let mut decoded = decoder.feed_samples(&pcm);
        decoded.extend(decoder.flush_trailing_edge());
        assert!(decoded.len() >= 3);
        let offset = targets.len() - decoded.len();
        for (idx, item) in decoded.iter().enumerate() {
            assert_eq!(item.timecode, targets[offset + idx]);
            assert_eq!(item.direction, LtcPlaybackDirection::Forward);
        }
        let nominal_period = 96_000.0 / rate.bit_rate_hz();
        let target_period = nominal_period / speed;
        assert!((decoder.estimated_bit_period_samples() - target_period).abs() < 2.0);
    }
    Ok(())
}

#[test]
fn reverse_freewheel_and_reverse_chase() -> Result<(), LtcSpecError> {
    let rate = LtcFrameRate::Fps2997Df;
    let fw_cfg = LtcFreewheelConfig::new(rate, 2, 3, true)?;
    let mut engine = LtcFreewheelEngine::new(fw_cfg)?;
    let start = LtcTimecode::new(0, 1, 0, 3, rate)?;

    for step in 0..2 {
        let tc = start.advance_frames(-step)?;
        let mut frame = LtcFrame::new(tc, LtcUserBits::zero(), false)?;
        frame.direction = LtcPlaybackDirection::Reverse;
        let res = engine.on_valid_frame(&frame)?;
        if step == 1 {
            assert_eq!(res.state, LtcSyncState::Locked);
            assert_eq!(res.direction, LtcPlaybackDirection::Reverse);
        }
    }

    let drop_step = engine.on_dropout_tick()?;
    assert_eq!(drop_step.state, LtcSyncState::Freewheeling);
    assert_eq!(
        drop_step.output_timecode,
        Some(LtcTimecode::new(0, 0, 59, 29, rate)?)
    );

    let chase_cfg = LtcChaseConfig::default_broadcast();
    let mut ctrl = LtcPhaseChaseController::new(chase_cfg)?;
    let dt = 0.04;
    let first = ctrl.step(
        -60.0,
        LtcPlaybackDirection::Reverse,
        LtcSyncState::Locked,
        dt,
    )?;
    assert!(matches!(
        first.action,
        LtcChaseAction::VarispeedChase { .. }
    ));
    assert!(first.desired_ratio < 0.0);
    Ok(())
}

#[test]
fn config_and_input_validation_errors_in_chinese() -> Result<(), LtcSpecError> {
    let bad_fw = LtcFreewheelConfig::new(LtcFrameRate::Fps24, 0, 5, true);
    match bad_fw {
        Err(err) => assert!(err.to_string().contains("锁定确认帧数")),
        Ok(_) => assert!(false),
    }

    let bad_drop = LtcFreewheelConfig::new(LtcFrameRate::Fps24, 2, 0, true);
    match bad_drop {
        Err(err) => assert!(err.to_string().contains("飞轮最大容忍掉帧数")),
        Ok(_) => assert!(false),
    }

    let mut bad_chase = LtcChaseConfig::default_broadcast();
    bad_chase.max_slew_rate_per_sec = 0.0;
    match LtcPhaseChaseController::new(bad_chase) {
        Err(err) => assert!(err.to_string().contains("追赶斜率限制")),
        Ok(_) => assert!(false),
    }

    let bad_ub = LtcUserBits::new([16, 0, 0, 0, 0, 0, 0, 0], false, false, false);
    match bad_ub {
        Err(err) => assert!(err.to_string().contains("用户位分组")),
        Ok(_) => assert!(false),
    }

    let bad_sr = LtcStreamDecoderConfig::new(4_000, LtcFrameRate::Fps25);
    match bad_sr {
        Err(err) => assert!(err.to_string().contains("采样率")),
        Ok(_) => assert!(false),
    }

    let mut ctrl = LtcPhaseChaseController::new(LtcChaseConfig::default_broadcast())?;
    match ctrl.step(
        10.0,
        LtcPlaybackDirection::Forward,
        LtcSyncState::Locked,
        0.0,
    ) {
        Err(err) => assert!(err.to_string().contains("时间步长无效")),
        Ok(_) => assert!(false),
    }
    Ok(())
}
