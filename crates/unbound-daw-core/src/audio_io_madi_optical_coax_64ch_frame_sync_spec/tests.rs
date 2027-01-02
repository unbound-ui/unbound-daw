use super::{
    ChannelStatusBlock, FailoverDecision, FourBFiveBSymbol, FrameSyncConfig, FrameSyncEngine,
    MadiChannelRouter, MadiFrame, MadiFrameMode, MadiLinkStatus, MadiMedia, MadiPath,
    MadiSampleFormat, MadiSampleRate, MadiSpeedMode, MadiSubframe, MadiSyncError, SyncHealthGrade,
    decode_4b5b_symbol, decode_smux_frame, decode_symbols_4b5b, encode_4b5b_nibble,
    encode_bytes_4b5b, encode_smux_frame, madi_link_rate_hz, madi_payload_rate_hz,
    madi_sync_jk_pattern, nrzi_decode_bits, nrzi_encode_bits, validate_config,
};

#[test]
fn config_validation_and_chinese_errors() -> Result<(), String> {
    assert_eq!(madi_link_rate_hz(), 125_000_000);
    assert_eq!(madi_payload_rate_hz(), 100_000_000);
    assert_eq!(madi_sync_jk_pattern(), 0b11000_10001);

    let optical = FrameSyncConfig::studio_64ch_48k_optical();
    validate_config(&optical).map_err(|e| e.to_string())?;
    let coax = FrameSyncConfig::live_64ch_48k_coax();
    validate_config(&coax).map_err(|e| e.to_string())?;

    let mut bad_coax = coax.clone();
    bad_coax.cable_length_m = 120;
    let err = match validate_config(&bad_coax) {
        Ok(()) => return Err("应拒绝超长同轴线缆".to_string()),
        Err(e) => e,
    };
    assert!(matches!(err, MadiSyncError::InvalidCableLength { .. }));
    assert!(err.to_string().contains("75欧姆BNC同轴"));

    let mut mismatch = optical.clone();
    mismatch.sample_rate = MadiSampleRate::Rate96000;
    let err2 = match validate_config(&mismatch) {
        Ok(()) => return Err("应拒绝倍速不匹配".to_string()),
        Err(e) => e,
    };
    assert!(matches!(err2, MadiSyncError::SpeedModeMismatch { .. }));
    assert!(err2.to_string().contains("不匹配"));

    let mut zero_thr = optical;
    zero_thr.lock_threshold_frames = 0;
    let err3 = match validate_config(&zero_thr) {
        Ok(()) => return Err("应拒绝零锁定阈值".to_string()),
        Err(e) => e,
    };
    assert!(matches!(err3, MadiSyncError::InvalidThreshold { .. }));

    assert_eq!(MadiMedia::OpticalSingleMode.max_cable_length_m(), 10_000);
    assert_eq!(
        MadiSampleFormat::Pcm16Bit.quantize_pcm24(0x12_34_56),
        0x12_34_00
    );
    assert_eq!(MadiSampleFormat::Pcm20Bit.bit_depth(), 20);
    Ok(())
}

#[test]
fn four_b_five_b_and_nrzi_roundtrip() -> Result<(), String> {
    for n in 0u8..=0x0F {
        let sym = encode_4b5b_nibble(n).map_err(|e| e.to_string())?;
        let decoded = decode_4b5b_symbol(sym).map_err(|e| e.to_string())?;
        assert_eq!(decoded, FourBFiveBSymbol::Data(n));
    }

    assert!(matches!(
        encode_4b5b_nibble(0x10),
        Err(MadiSyncError::InvalidNibble { value: 0x10 })
    ));
    assert_eq!(
        decode_4b5b_symbol(0b11000).map_err(|e| e.to_string())?,
        FourBFiveBSymbol::SyncJ
    );
    assert_eq!(
        decode_4b5b_symbol(0b10001).map_err(|e| e.to_string())?,
        FourBFiveBSymbol::SyncK
    );
    assert_eq!(
        decode_4b5b_symbol(0b01101).map_err(|e| e.to_string())?,
        FourBFiveBSymbol::EndT
    );
    assert_eq!(
        decode_4b5b_symbol(0b00111).map_err(|e| e.to_string())?,
        FourBFiveBSymbol::ResetR
    );
    assert_eq!(
        decode_4b5b_symbol(0b11111).map_err(|e| e.to_string())?,
        FourBFiveBSymbol::IdleI
    );
    assert_eq!(
        decode_4b5b_symbol(0b00100).map_err(|e| e.to_string())?,
        FourBFiveBSymbol::HaltH
    );

    let payload = [0x00u8, 0x5A, 0xA5, 0xFF, 0x3C];
    let mut encoded = encode_bytes_4b5b(&payload);
    encoded.insert(0, 0b11000);
    encoded.insert(1, 0b10001);
    encoded.push(0b11111);
    let decoded = decode_symbols_4b5b(&encoded).map_err(|e| e.to_string())?;
    assert_eq!(decoded, payload);

    let odd = [encode_4b5b_nibble(0x0A).map_err(|e| e.to_string())?];
    assert!(matches!(
        decode_symbols_4b5b(&odd),
        Err(MadiSyncError::OddSymbolCount { count: 1 })
    ));

    let bits = [true, false, false, true, true, true, false, true];
    let levels = nrzi_encode_bits(&bits, false);
    let recovered = nrzi_decode_bits(&levels, false);
    assert_eq!(recovered, bits);
    Ok(())
}

#[test]
fn subframe_word_pack_unpack_and_parity() -> Result<(), String> {
    let samples = [0i32, 1, -1, 8_388_607, -8_388_608, 123_456, -654_321];
    for s in samples {
        let sf = MadiSubframe::from_pcm24(s, s == 0, s < 0).map_err(|e| e.to_string())?;
        let word = sf.pack_word().map_err(|e| e.to_string())?;
        assert_eq!(word.count_ones() % 2, 0);
        let back = MadiSubframe::unpack_word(word, 7).map_err(|e| e.to_string())?;
        assert_eq!(back, sf);

        let corrupted = word ^ (1 << 10);
        assert!(matches!(
            MadiSubframe::unpack_word(corrupted, 7),
            Err(MadiSyncError::ParityMismatch { slot: 7 })
        ));
    }

    assert!(matches!(
        MadiSubframe::from_pcm24(8_388_608, false, false),
        Err(MadiSyncError::SampleOutOfRange { sample: 8_388_608 })
    ));
    Ok(())
}

#[test]
fn frame_64ch_and_smux_roundtrip() -> Result<(), String> {
    let mut frame = MadiFrame::silence(0, MadiFrameMode::Frame64Ch, MadiSpeedMode::SingleSpeed);
    frame.subframes[0].sample_24bit = 1000;
    frame.subframes[63].sample_24bit = -2000;
    let words = frame.pack_words().map_err(|e| e.to_string())?;
    assert_eq!(words.len(), 64);
    let unpacked = MadiFrame::unpack_words(
        0,
        MadiFrameMode::Frame64Ch,
        MadiSpeedMode::SingleSpeed,
        true,
        &words,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(unpacked, frame);
    assert_eq!(unpacked.fingerprint(), frame.fingerprint());

    let mut logical_2x = Vec::with_capacity(32);
    for ch in 0..32i32 {
        logical_2x.push(vec![ch * 10, -(ch * 10 + 1)]);
    }
    let smux_2x = encode_smux_frame(
        1,
        MadiFrameMode::Frame64Ch,
        MadiSpeedMode::DoubleSpeed,
        &logical_2x,
    )
    .map_err(|e| e.to_string())?;
    let back_2x = decode_smux_frame(&smux_2x).map_err(|e| e.to_string())?;
    assert_eq!(back_2x, logical_2x);

    let mut logical_4x = Vec::with_capacity(14);
    for ch in 0..14i32 {
        logical_4x.push(vec![ch, ch + 100, ch + 200, ch + 300]);
    }
    let smux_4x = encode_smux_frame(
        2,
        MadiFrameMode::Frame56Ch,
        MadiSpeedMode::QuadSpeed,
        &logical_4x,
    )
    .map_err(|e| e.to_string())?;
    let back_4x = decode_smux_frame(&smux_4x).map_err(|e| e.to_string())?;
    assert_eq!(back_4x, logical_4x);
    Ok(())
}

#[test]
fn channel_status_and_router_isolation() -> Result<(), String> {
    let mut cs = ChannelStatusBlock::empty();
    for bit_idx in 0..192usize {
        cs.push_bit(bit_idx == 0 || bit_idx == 8, bit_idx == 0);
    }
    assert!(cs.is_complete());
    assert!(cs.is_professional_mode());
    assert_eq!(cs.byte(0).map_err(|e| e.to_string())?, 0x01);
    assert_eq!(cs.byte(1).map_err(|e| e.to_string())?, 0x01);
    assert!(matches!(
        cs.byte(24),
        Err(MadiSyncError::InvalidChannelStatusByteIndex { byte_index: 24 })
    ));

    let mut router = MadiChannelRouter::identity(MadiFrameMode::Frame64Ch);
    let dup_err = router.set_route(2, 1);
    assert!(matches!(
        dup_err,
        Err(MadiSyncError::DuplicateRoutingDestination { dst_slot: 1 })
    ));
    router.swap_routes(0, 1).map_err(|e| e.to_string())?;
    router.set_muted(1, true).map_err(|e| e.to_string())?;
    assert_eq!(router.active_route_count(), 64);
    assert_eq!(router.muted_slot_count(), 1);

    let mut frame = MadiFrame::silence(10, MadiFrameMode::Frame64Ch, MadiSpeedMode::SingleSpeed);
    frame.subframes[0].sample_24bit = 500;
    frame.subframes[1].sample_24bit = 900;
    let routed = router.route_frame(&frame).map_err(|e| e.to_string())?;
    assert_eq!(routed.subframes[1].sample_24bit, 500);
    assert_eq!(routed.subframes[0].sample_24bit, 0);
    assert!(routed.subframes[0].start_of_frame);
    Ok(())
}

#[test]
fn sync_engine_lock_slip_failover_and_audit() -> Result<(), String> {
    let mut cfg = FrameSyncConfig::studio_64ch_48k_optical();
    cfg.lock_threshold_frames = 4;
    cfg.unlock_threshold_errors = 2;
    let period = cfg
        .sample_rate
        .nominal_frame_period_ns()
        .ok_or_else(|| "缺失标称帧周期".to_string())?;
    let mut engine = FrameSyncEngine::new(cfg).map_err(|e| e.to_string())?;
    assert_eq!(engine.status(), MadiLinkStatus::Searching);

    for i in 0..4u64 {
        let f = MadiFrame::silence(i, MadiFrameMode::Frame64Ch, MadiSpeedMode::SingleSpeed);
        let r = engine
            .observe_frame(&f, i * period)
            .map_err(|e| e.to_string())?;
        assert!(r.sync_valid);
        assert!(!r.jitter_exceeded);
        assert!(!r.drift_exceeded);
    }
    assert_eq!(engine.status(), MadiLinkStatus::Locked);
    assert_eq!(
        engine.audit_summary().health_grade,
        SyncHealthGrade::Optimal
    );

    let regress_frame = MadiFrame::silence(4, MadiFrameMode::Frame64Ch, MadiSpeedMode::SingleSpeed);
    assert!(matches!(
        engine.observe_frame(&regress_frame, 10),
        Err(MadiSyncError::TimestampRegression { .. })
    ));

    let slip_frame = MadiFrame::silence(9, MadiFrameMode::Frame64Ch, MadiSpeedMode::SingleSpeed);
    let _ = engine
        .observe_frame(&slip_frame, 4 * period)
        .map_err(|e| e.to_string())?;
    assert_eq!(engine.audit_summary().slip_events, 1);

    engine.record_parity_error();
    engine.record_4b5b_error();
    assert_eq!(engine.status(), MadiLinkStatus::Unlocked);

    let decision = engine.evaluate_redundancy_failover(true, 10);
    assert_eq!(decision, FailoverDecision::SwitchToSecondary);
    assert_eq!(engine.active_path(), MadiPath::Secondary);
    assert_eq!(engine.status(), MadiLinkStatus::RedundantFailover);

    let summary = engine.audit_summary();
    assert_eq!(summary.failover_count, 1);
    assert_eq!(summary.parity_errors, 1);
    assert_eq!(summary.four_b_five_b_errors, 1);
    assert!(
        summary
            .diagnostics_zh
            .iter()
            .any(|l| l.contains("冗余链路切换"))
    );
    Ok(())
}
