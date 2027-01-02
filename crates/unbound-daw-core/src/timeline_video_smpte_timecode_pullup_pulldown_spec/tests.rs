use super::{
    ConversionStrategy, DriftAuditThreshold, PullMode, RationalU128, RoundingMode,
    SampleRatePullSpec, SeparatorPolicy, SmpteFrameRate, SmpteTimecode, SyncAnchorKind,
    SyncCuePoint, TimecodeError, TimecodeSpan, TimelineVideoSyncSpecEngine, WrapPolicy,
    build_drop_frame_minute_table, build_frame_rate_catalog, build_pull_matrix,
    convert_timecode_rate, decode_mtc_quarter_frames, encode_mtc_quarter_frames,
    recommend_pull_bridge,
};

fn assert_ok<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err:?}");
            loop {}
        }
    }
}

fn assert_err<T: std::fmt::Debug, E>(result: Result<T, E>) -> E {
    match result {
        Ok(value) => {
            assert!(false, "期望返回错误，但收到成功值：{value:?}");
            loop {}
        }
        Err(err) => err,
    }
}

#[test]
fn frame_rate_catalog_and_constants_match_smpte_standards() {
    let catalog = build_frame_rate_catalog();
    assert_eq!(catalog.len(), 10);

    assert_eq!(SmpteFrameRate::Fps23976.frames_per_24h(), 2_073_600);
    assert_eq!(SmpteFrameRate::Fps24.frames_per_24h(), 2_073_600);
    assert_eq!(SmpteFrameRate::Fps25.frames_per_24h(), 2_160_000);
    assert_eq!(SmpteFrameRate::Fps2997Drop.frames_per_24h(), 2_589_408);
    assert_eq!(SmpteFrameRate::Fps2997NonDrop.frames_per_24h(), 2_592_000);
    assert_eq!(SmpteFrameRate::Fps30.frames_per_24h(), 2_592_000);
    assert_eq!(SmpteFrameRate::Fps50.frames_per_24h(), 4_320_000);
    assert_eq!(SmpteFrameRate::Fps5994.frames_per_24h(), 5_184_000);
    assert_eq!(SmpteFrameRate::Fps5994Drop.frames_per_24h(), 5_178_816);
    assert_eq!(SmpteFrameRate::Fps60.frames_per_24h(), 5_184_000);

    let ndf_drift = SmpteFrameRate::Fps2997NonDrop.real_wall_clock_drift_ms_per_hour();
    assert!((ndf_drift - 3_600.0).abs() < 0.01);

    let df_drift = SmpteFrameRate::Fps2997Drop.real_wall_clock_drift_ms_per_hour();
    assert!(df_drift.abs() < 100.0);

    for fr in SmpteFrameRate::all() {
        let parsed = assert_ok(SmpteFrameRate::from_code(fr.code()));
        assert_eq!(parsed, fr);
        assert!(!fr.display_name().is_empty());
    }
    let err = assert_err(SmpteFrameRate::from_code("120.5fps"));
    assert!(err.to_string().contains("不支持的 SMPTE 帧率"));
}

#[test]
fn drop_frame_2997_and_5994_validation_and_transitions() {
    let err_df29 = assert_err(SmpteTimecode::new(SmpteFrameRate::Fps2997Drop, 0, 1, 0, 0));
    assert!(matches!(
        err_df29,
        TimecodeError::DroppedFrameNotAllowed { .. }
    ));
    assert!(err_df29.to_string().contains("丢帧编号"));

    let err_df29_f1 = assert_err(SmpteTimecode::new(SmpteFrameRate::Fps2997Drop, 0, 1, 0, 1));
    assert!(matches!(
        err_df29_f1,
        TimecodeError::DroppedFrameNotAllowed { .. }
    ));

    let ok_df29_tenth = assert_ok(SmpteTimecode::new(SmpteFrameRate::Fps2997Drop, 0, 10, 0, 0));
    assert_eq!(ok_df29_tenth.to_frame_index(), 17_982);

    let before_drop = assert_ok(SmpteTimecode::new(
        SmpteFrameRate::Fps2997Drop,
        0,
        0,
        59,
        29,
    ));
    let (after_drop, wraps) = assert_ok(before_drop.add_frames(1, WrapPolicy::Wrap24Hour));
    assert_eq!(wraps, 0);
    assert_eq!(after_drop.format_smpte(false), "00:01:00;02");
    assert_eq!(
        after_drop.to_frame_index(),
        before_drop.to_frame_index() + 1
    );

    let before_tenth = assert_ok(SmpteTimecode::new(
        SmpteFrameRate::Fps2997Drop,
        0,
        9,
        59,
        29,
    ));
    let (after_tenth, _) = assert_ok(before_tenth.add_frames(1, WrapPolicy::Wrap24Hour));
    assert_eq!(after_tenth.format_smpte(false), "00:10:00;00");

    let err_df59 = assert_err(SmpteTimecode::new(SmpteFrameRate::Fps5994Drop, 0, 1, 0, 3));
    assert!(matches!(
        err_df59,
        TimecodeError::DroppedFrameNotAllowed { .. }
    ));
    let before_59 = assert_ok(SmpteTimecode::new(
        SmpteFrameRate::Fps5994Drop,
        0,
        0,
        59,
        59,
    ));
    let (after_59, _) = assert_ok(before_59.add_frames(1, WrapPolicy::Wrap24Hour));
    assert_eq!(after_59.format_smpte(false), "00:01:00;04");

    let minute_table = assert_ok(build_drop_frame_minute_table(
        SmpteFrameRate::Fps2997Drop,
        12,
    ));
    assert_eq!(minute_table.len(), 12);
    assert_eq!(minute_table[0].dropped_frames_in_minute, 0);
    assert_eq!(minute_table[1].dropped_frames_in_minute, 2);
    assert_eq!(minute_table[1].expected_timecode_start, "00:01:00;02");
    assert_eq!(minute_table[10].dropped_frames_in_minute, 0);
    assert_eq!(minute_table[10].expected_timecode_start, "00:10:00;00");
}

#[test]
fn bidirectional_frame_and_subframe_roundtrip_all_rates() {
    let probe_frames = [
        0u64, 1, 29, 30, 1_797, 1_798, 17_981, 17_982, 107_892, 500_000,
    ];
    for fr in SmpteFrameRate::all() {
        for &idx in &probe_frames {
            let safe_idx = idx % fr.frames_per_24h();
            let tc = assert_ok(SmpteTimecode::from_frame_index(
                fr,
                safe_idx,
                80,
                WrapPolicy::RejectOverflow,
            ));
            assert_eq!(tc.to_frame_index(), safe_idx);
            let sub_tc = assert_ok(SmpteTimecode::from_subframe_ticks(
                fr,
                u128::from(safe_idx) * 80 + 37,
                80,
                WrapPolicy::RejectOverflow,
            ));
            assert_eq!(sub_tc.to_frame_index(), safe_idx);
            assert_eq!(sub_tc.subframe, 37);
            assert_eq!(sub_tc.to_subframe_ticks(), u128::from(safe_idx) * 80 + 37);
        }
    }
}

#[test]
fn wrap_24_hour_clamp_and_reject_policies() {
    let near_midnight = assert_ok(SmpteTimecode::new(SmpteFrameRate::Fps25, 23, 59, 59, 24));
    let (wrapped, days_fwd) = assert_ok(near_midnight.add_frames(2, WrapPolicy::Wrap24Hour));
    assert_eq!(days_fwd, 1);
    assert_eq!(wrapped.format_smpte(false), "00:00:00:01");

    let (clamped, days_clamp) = assert_ok(near_midnight.add_frames(10, WrapPolicy::ClampTo24Hour));
    assert_eq!(days_clamp, 0);
    assert_eq!(clamped.format_smpte(false), "23:59:59:24");

    let overflow = assert_err(near_midnight.add_frames(1, WrapPolicy::RejectOverflow));
    assert!(matches!(
        overflow,
        TimecodeError::TimecodeOverflow24h { .. }
    ));
    assert!(overflow.to_string().contains("超出 24 小时上限"));

    let early = assert_ok(SmpteTimecode::new(SmpteFrameRate::Fps25, 0, 0, 0, 2));
    let (back, days_back) = assert_ok(early.add_frames(-5, WrapPolicy::Wrap24Hour));
    assert_eq!(days_back, -1);
    assert_eq!(back.format_smpte(false), "23:59:59:22");

    let underflow = assert_err(early.add_frames(-5, WrapPolicy::RejectOverflow));
    assert!(matches!(
        underflow,
        TimecodeError::NegativeTimecodeUnderflow
    ));

    let shortest = assert_ok(early.shortest_wrapped_distance_frames(back));
    assert_eq!(shortest, 5);
}

#[test]
fn parse_and_format_smpte_strings_strict_and_normalized() {
    let tc = assert_ok(SmpteTimecode::parse_smpte(
        "01:23:45;12.64",
        SmpteFrameRate::Fps2997Drop,
        80,
        SeparatorPolicy::Strict,
    ));
    assert_eq!(tc.hour, 1);
    assert_eq!(tc.minute, 23);
    assert_eq!(tc.second, 45);
    assert_eq!(tc.frame, 12);
    assert_eq!(tc.subframe, 64);
    assert_eq!(tc.format_smpte(true), "01:23:45;12.64");

    let sep_err = assert_err(SmpteTimecode::parse_smpte(
        "01:23:45:12",
        SmpteFrameRate::Fps2997Drop,
        80,
        SeparatorPolicy::Strict,
    ));
    assert!(matches!(sep_err, TimecodeError::SeparatorMismatch { .. }));
    assert!(sep_err.to_string().contains("分隔符不匹配"));

    let normalized = assert_ok(SmpteTimecode::parse_smpte(
        "01:23:45:12",
        SmpteFrameRate::Fps2997Drop,
        80,
        SeparatorPolicy::AutoNormalize,
    ));
    assert_eq!(normalized.format_smpte(false), "01:23:45;12");

    let bad_sub = assert_err(SmpteTimecode::parse_smpte(
        "01:00:00:00.ab",
        SmpteFrameRate::Fps24,
        80,
        SeparatorPolicy::Strict,
    ));
    assert!(matches!(bad_sub, TimecodeError::ParseError(_)));
}

#[test]
fn pull_up_and_pull_down_sample_rate_scaling_and_pitch_shift() {
    let matrix = assert_ok(build_pull_matrix(48_000));
    assert_eq!(matrix.len(), 7);

    let pu01 = assert_ok(SampleRatePullSpec::build(48_000, PullMode::PullUp01));
    assert_eq!(pu01.rounded_rate_hz, 48_048);
    assert!((pu01.effective_rate_hz - 48_048.0).abs() < 1e-9);
    assert!((pu01.one_hour_drift_ms - 3_600.0).abs() < 0.01);
    assert!((pu01.pitch_shift_cents - 1.7304).abs() < 0.01);

    let pd01 = assert_ok(SampleRatePullSpec::build(48_000, PullMode::PullDown01));
    assert!((pd01.effective_rate_hz - 47_952.047952).abs() < 0.001);
    assert!((pd01.one_hour_drift_ms + 3_596.40).abs() < 0.5);
    assert!((pd01.pitch_shift_cents + 1.7304).abs() < 0.01);

    let pu4 = assert_ok(SampleRatePullSpec::build(48_000, PullMode::PullUp4));
    assert_eq!(pu4.rounded_rate_hz, 50_000);
    assert!((pu4.pitch_shift_cents - 70.6724).abs() < 0.02);

    let pd4 = assert_ok(SampleRatePullSpec::build(48_000, PullMode::PullDown4));
    assert_eq!(pd4.rounded_rate_hz, 46_080);

    let pu4_01 = assert_ok(SampleRatePullSpec::build(48_000, PullMode::PullUp4Plus01));
    assert_eq!(pu4_01.rounded_rate_hz, 50_050);
    assert_eq!(pu4_01.pull_mode.inverse(), PullMode::PullDown4Minus01);

    let drift_frames =
        assert_ok(pu01.nominal_samples_drift_over_frames(SmpteFrameRate::Fps24, 240));
    assert_eq!(drift_frames, 480);

    let inv_err = assert_err(SampleRatePullSpec::build(4_000, PullMode::None));
    assert!(matches!(inv_err, TimecodeError::InvalidSampleRate(4_000)));
}

#[test]
fn sample_position_roundtrip_with_pull_modes_and_rounding() {
    let tc = assert_ok(SmpteTimecode::with_subframe(
        SmpteFrameRate::Fps24,
        1,
        0,
        10,
        12,
        40,
        80,
    ));
    let samples_none = assert_ok(tc.to_samples(48_000, PullMode::None, RoundingMode::NearestEven));
    assert_eq!(samples_none, 3_610 * 48_000 + 25_000);

    let recovered = assert_ok(SmpteTimecode::from_samples(
        SmpteFrameRate::Fps24,
        samples_none,
        48_000,
        PullMode::None,
        80,
        RoundingMode::NearestEven,
        WrapPolicy::RejectOverflow,
    ));
    assert_eq!(recovered, tc);

    let samples_pu01 =
        assert_ok(tc.to_samples(48_000, PullMode::PullUp01, RoundingMode::NearestEven));
    assert!(samples_pu01 > samples_none);
    let recovered_pu01 = assert_ok(SmpteTimecode::from_samples(
        SmpteFrameRate::Fps24,
        samples_pu01,
        48_000,
        PullMode::PullUp01,
        80,
        RoundingMode::NearestEven,
        WrapPolicy::RejectOverflow,
    ));
    assert_eq!(recovered_pu01, tc);

    let rat = assert_ok(RationalU128::try_new(7, 2));
    assert_eq!(rat.round_u128(RoundingMode::Floor), 3);
    assert_eq!(rat.round_u128(RoundingMode::Ceil), 4);
    assert_eq!(rat.round_u128(RoundingMode::NearestEven), 4);
}

#[test]
fn cross_frame_rate_conversion_and_pull_bridge_recommendation() {
    assert_eq!(
        recommend_pull_bridge(SmpteFrameRate::Fps23976, SmpteFrameRate::Fps24),
        PullMode::PullUp01
    );
    assert_eq!(
        recommend_pull_bridge(SmpteFrameRate::Fps24, SmpteFrameRate::Fps23976),
        PullMode::PullDown01
    );
    assert_eq!(
        recommend_pull_bridge(SmpteFrameRate::Fps24, SmpteFrameRate::Fps25),
        PullMode::PullUp4
    );
    assert_eq!(
        recommend_pull_bridge(SmpteFrameRate::Fps23976, SmpteFrameRate::Fps25),
        PullMode::PullUp4Plus01
    );

    let src = assert_ok(SmpteTimecode::new(SmpteFrameRate::Fps24, 0, 10, 0, 0));
    let conv_wall = assert_ok(convert_timecode_rate(
        src,
        SmpteFrameRate::Fps25,
        ConversionStrategy::PreserveWallClock,
        48_000,
        PullMode::None,
        RoundingMode::NearestEven,
        WrapPolicy::Wrap24Hour,
    ));
    assert_eq!(conv_wall.target.format_smpte(false), "00:10:00:00");
    assert_eq!(conv_wall.quantization_error_samples, 0);

    let conv_frames = assert_ok(convert_timecode_rate(
        src,
        SmpteFrameRate::Fps25,
        ConversionStrategy::PreserveFrameCount,
        48_000,
        PullMode::None,
        RoundingMode::NearestEven,
        WrapPolicy::Wrap24Hour,
    ));
    assert_eq!(conv_frames.target.to_frame_index(), src.to_frame_index());

    let conv_bridge = assert_ok(convert_timecode_rate(
        src,
        SmpteFrameRate::Fps25,
        ConversionStrategy::PullAdjustedBridge,
        48_000,
        PullMode::PullUp4,
        RoundingMode::NearestEven,
        WrapPolicy::Wrap24Hour,
    ));
    assert_eq!(conv_bridge.target.format_smpte(false), "00:10:25:00");
}

#[test]
fn engine_cue_management_migration_and_sync_audit() {
    let mut engine = assert_ok(TimelineVideoSyncSpecEngine::new(
        SmpteFrameRate::Fps23976,
        PullMode::PullDown01,
        48_000,
        80,
        WrapPolicy::Wrap24Hour,
    ));
    let start_tc = assert_ok(SmpteTimecode::new(SmpteFrameRate::Fps23976, 1, 0, 0, 0));
    let two_pop = assert_ok(SmpteTimecode::new(SmpteFrameRate::Fps23976, 0, 59, 58, 0));
    let ffoa = assert_ok(SmpteTimecode::new(SmpteFrameRate::Fps23976, 1, 0, 0, 0));
    let cue_hit = assert_ok(SmpteTimecode::new(SmpteFrameRate::Fps23976, 1, 2, 0, 0));

    assert_ok(engine.register_cue(assert_ok(SyncCuePoint::new(
        "C1",
        1,
        "两秒测试帧",
        SyncAnchorKind::TwoPop,
        two_pop,
    ))));
    assert_ok(engine.register_cue(assert_ok(SyncCuePoint::new(
        "C2",
        1,
        "正片首帧",
        SyncAnchorKind::FirstFrameOfAction,
        ffoa,
    ))));
    assert_ok(engine.register_cue(assert_ok(SyncCuePoint::new(
        "C3",
        1,
        "开场主题进入",
        SyncAnchorKind::MusicCue,
        cue_hit,
    ))));
    assert_eq!(engine.cue_count(), 3);
    assert_eq!(engine.cues_in_reel(1).len(), 3);

    let dup_err = assert_err(engine.register_cue(assert_ok(SyncCuePoint::new(
        "C1",
        1,
        "重复提示点",
        SyncAnchorKind::MusicCue,
        cue_hit,
    ))));
    assert!(matches!(dup_err, TimecodeError::DuplicateCueId(_)));

    let start_sample =
        assert_ok(engine.timecode_to_session_sample(start_tc, RoundingMode::NearestEven));
    assert_eq!(start_sample, 0);
    let (back_tc, wraps) =
        assert_ok(engine.session_sample_to_timecode(0, RoundingMode::NearestEven));
    assert_eq!(wraps, 0);
    assert_eq!(back_tc, start_tc);

    let report = assert_ok(engine.audit_sync(&DriftAuditThreshold::broadcast_default()));
    assert_eq!(report.cue_count, 3);
    assert!(report.warning_count >= 1);
    let fp1 = engine.spec_fingerprint();
    let (migrated, convs) = assert_ok(engine.migrate_to_frame_rate(
        SmpteFrameRate::Fps25,
        PullMode::None,
        ConversionStrategy::PreserveWallClock,
        RoundingMode::NearestEven,
    ));
    assert_eq!(migrated.cue_count(), 3);
    assert_eq!(convs.len(), 3);
    assert_ne!(fp1, migrated.spec_fingerprint());

    let removed = assert_ok(engine.remove_cue("C3"));
    assert_eq!(removed.id, "C3");
    assert_eq!(engine.cue_count(), 2);
}

#[test]
fn timecode_span_and_mtc_quarter_frame_roundtrip() {
    let s = assert_ok(SmpteTimecode::new(SmpteFrameRate::Fps30, 23, 59, 50, 0));
    let e = assert_ok(SmpteTimecode::new(SmpteFrameRate::Fps30, 0, 0, 10, 0));
    let span = assert_ok(TimecodeSpan::new(s, e));
    assert!(span.wraps_midnight);
    assert_eq!(span.duration_frames(), 600);
    let dur_samples =
        assert_ok(span.duration_samples(48_000, PullMode::None, RoundingMode::NearestEven));
    assert_eq!(dur_samples, 20 * 48_000);

    let inside = assert_ok(SmpteTimecode::new(SmpteFrameRate::Fps30, 0, 0, 5, 0));
    let outside = assert_ok(SmpteTimecode::new(SmpteFrameRate::Fps30, 12, 0, 0, 0));
    assert!(assert_ok(span.contains(inside)));
    assert!(!assert_ok(span.contains(outside)));

    let tc_mtc = assert_ok(SmpteTimecode::new(
        SmpteFrameRate::Fps2997Drop,
        14,
        27,
        39,
        19,
    ));
    let packets = encode_mtc_quarter_frames(tc_mtc);
    let decoded = assert_ok(decode_mtc_quarter_frames(
        &packets,
        SmpteFrameRate::Fps2997Drop,
        80,
    ));
    assert_eq!(decoded, tc_mtc);
}

#[test]
fn error_display_messages_are_simplified_chinese_and_non_empty() {
    let errors = [
        TimecodeError::UnsupportedFrameRate("99".to_string()),
        TimecodeError::UnsupportedPullMode("BAD".to_string()),
        TimecodeError::InvalidComponent {
            field: "帧",
            value: 99,
            limit: 29,
        },
        TimecodeError::DroppedFrameNotAllowed {
            frame_rate: SmpteFrameRate::Fps2997Drop,
            hour: 0,
            minute: 1,
            second: 0,
            frame: 0,
        },
        TimecodeError::InvalidSubframesPerFrame(0),
        TimecodeError::InvalidSampleRate(1234),
        TimecodeError::FrameRateMismatch {
            left: SmpteFrameRate::Fps24,
            right: SmpteFrameRate::Fps25,
        },
        TimecodeError::SubframeResolutionMismatch {
            left: 80,
            right: 100,
        },
        TimecodeError::TimecodeOverflow24h {
            total_frames: 9999999,
            limit_frames: 2073599,
        },
        TimecodeError::NegativeTimecodeUnderflow,
        TimecodeError::ParseError("格式错误".to_string()),
        TimecodeError::SeparatorMismatch {
            expected: ';',
            found: ':',
        },
        TimecodeError::ArithmeticOverflow,
        TimecodeError::DivisionByZero,
        TimecodeError::DuplicateCueId("C1".to_string()),
        TimecodeError::CueNotFound("C2".to_string()),
        TimecodeError::InvalidCueLabel("空".to_string()),
        TimecodeError::InvalidDriftThreshold("负数".to_string()),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
