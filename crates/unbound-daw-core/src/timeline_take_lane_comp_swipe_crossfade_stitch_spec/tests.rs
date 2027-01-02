use std::collections::BTreeMap;

use super::{
    AudioSourceAsset, AudioSourceId, AuditSeverity, CompSession, CompSessionPolicy,
    CompStitchError, CompStitchErrorKind, CrossfadeConfig, CrossfadeCurve, CrossfadePlacement,
    FlattenMode, SamplePos, SampleRange, ShortBoundaryPolicy, SwipeBoundarySnapMode,
    SwipeGapPolicy, TakeClip, TakeClipId, TakeLane, TakeLaneId, TimeBaseConfig,
    build_crossfade_plan, db_to_linear, find_nearest_zero_crossing, render_comp_mono_buffer,
};

type TestOutcome = Result<(), String>;

fn map_err(e: CompStitchError) -> String {
    format!("{:?}: {}", e.kind(), e.message())
}

fn check_zh(msg: &str) -> TestOutcome {
    if msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)) {
        Ok(())
    } else {
        Err(format!("错误信息未包含简体中文：{msg}"))
    }
}

fn build_fixture_session(total_frames: u64) -> Result<CompSession, String> {
    let tb = TimeBaseConfig::default();
    let policy = CompSessionPolicy::default();
    let mut session = CompSession::new("人声多轨拼轨测试", tb, policy).map_err(map_err)?;

    let src1 = AudioSourceAsset::new(
        AudioSourceId(1),
        "主唱素材一",
        total_frames,
        48_000,
        1,
        -1.5,
        0x1111_2222_3333_4444,
    )
    .map_err(map_err)?;
    let src2 = AudioSourceAsset::new(
        AudioSourceId(2),
        "主唱素材二",
        total_frames,
        48_000,
        1,
        -2.0,
        0x5555_6666_7777_8888,
    )
    .map_err(map_err)?;

    session.register_source(src1).map_err(map_err)?;
    session.register_source(src2).map_err(map_err)?;

    let lane1 = TakeLane::new(TakeLaneId(1), "Take 1", 0, 0x3366_ccff).map_err(map_err)?;
    let lane2 = TakeLane::new(TakeLaneId(2), "Take 2", 1, 0xcc66_33ff).map_err(map_err)?;
    session.add_lane(lane1).map_err(map_err)?;
    session.add_lane(lane2).map_err(map_err)?;

    let clip1 = TakeClip {
        id: TakeClipId(10),
        lane_id: TakeLaneId(1),
        source_id: AudioSourceId(1),
        timeline_range: SampleRange::new(0, total_frames).map_err(map_err)?,
        source_offset_frames: 0,
        gain_db: 0.0,
        invert_phase: false,
        muted: false,
        locked: false,
    };
    let clip2 = TakeClip {
        id: TakeClipId(20),
        lane_id: TakeLaneId(2),
        source_id: AudioSourceId(2),
        timeline_range: SampleRange::new(0, total_frames).map_err(map_err)?,
        source_offset_frames: 0,
        gain_db: 0.0,
        invert_phase: false,
        muted: false,
        locked: false,
    };
    session.add_clip_to_lane(clip1).map_err(map_err)?;
    session.add_clip_to_lane(clip2).map_err(map_err)?;
    Ok(session)
}

#[test]
fn test_timebase_and_sample_range_operations() -> TestOutcome {
    let tb = TimeBaseConfig::default();
    tb.validate().map_err(map_err)?;
    let samples = tb.ms_to_samples(10.0).map_err(map_err)?;
    assert_eq!(samples, 480);
    let back_ms = tb.samples_to_ms(samples);
    assert!((back_ms - 10.0).abs() < 1e-6);

    let tick_samples = tb.ticks_to_samples(960);
    assert_eq!(tick_samples, 24_000);
    assert_eq!(tb.samples_to_ticks(24_000), 960);

    let bad_tb = TimeBaseConfig {
        sample_rate_hz: 0,
        channel_count: 1,
        bpm: 120.0,
        ppq: 960,
    };
    match bad_tb.validate() {
        Err(e) => {
            assert_eq!(e.kind(), CompStitchErrorKind::InvalidConfig);
            check_zh(e.message())?;
        }
        Ok(()) => return Err("采样率为零应当返回错误".to_string()),
    }

    let r1 = SampleRange::new(100, 300).map_err(map_err)?;
    let r2 = SampleRange::new(250, 500).map_err(map_err)?;
    let r3 = SampleRange::new(300, 600).map_err(map_err)?;
    assert_eq!(r1.len(), 200);
    assert!(!r1.is_empty());
    assert!(r1.contains(SamplePos(100)));
    assert!(!r1.contains(SamplePos(300)));
    assert!(r1.overlaps(r2));
    assert!(!r1.overlaps(r3));
    assert!(r1.touches(r3));
    assert_eq!(
        r1.intersection(r2),
        Some(SampleRange::new(250, 300).map_err(map_err)?)
    );
    assert_eq!(r1.intersection(r3), None);
    assert_eq!(
        r1.union_span(r3),
        SampleRange::new(100, 600).map_err(map_err)?
    );
    assert_eq!(SamplePos(10).saturating_add(5).value(), 15);
    assert_eq!(SamplePos(10).saturating_sub(20).value(), 0);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-6);
    assert!(db_to_linear(-6.0) < 0.51 && db_to_linear(-6.0) > 0.49);
    Ok(())
}

#[test]
fn test_crossfade_curves_and_codec_roundtrip() -> TestOutcome {
    let curves = [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPowerSinCos,
        CrossfadeCurve::EqualGain,
        CrossfadeCurve::SCurveHann,
        CrossfadeCurve::Logarithmic,
        CrossfadeCurve::Exponential,
        CrossfadeCurve::ConstantPowerPoly,
    ];
    for c in curves {
        let code = c.code();
        let parsed = CrossfadeCurve::from_code(code).map_err(map_err)?;
        assert_eq!(parsed, c);
        check_zh(c.label_zh())?;
        let (go0, gi0) = c.eval_gains(0.0);
        let (go1, gi1) = c.eval_gains(1.0);
        assert!(go0 > 0.99 && gi0 < 0.01);
        assert!(go1 < 0.01 && gi1 > 0.99);
        assert!(c.eval_fade_in(0.5) > 0.0 && c.eval_fade_out(0.5) > 0.0);
        assert!(c.eval_fade_in(0.5) + c.eval_fade_out(0.5) >= 0.49);
    }

    match CrossfadeCurve::from_code("unknown_curve") {
        Err(e) => {
            assert_eq!(e.kind(), CompStitchErrorKind::CorruptedSnapshot);
            check_zh(e.message())?;
        }
        Ok(_) => return Err("非法曲线代码应当报错".to_string()),
    }

    for p in [
        CrossfadePlacement::CenteredOnBoundary,
        CrossfadePlacement::PreBoundaryOnly,
        CrossfadePlacement::PostBoundaryOnly,
        CrossfadePlacement::AdaptiveByHandle,
    ] {
        assert_eq!(CrossfadePlacement::from_code(p.code()).map_err(map_err)?, p);
    }

    for s in [
        ShortBoundaryPolicy::ClampToAvailable,
        ShortBoundaryPolicy::ShrinkToHalfRegion,
        ShortBoundaryPolicy::SkipCrossfade,
        ShortBoundaryPolicy::FailStrict,
    ] {
        assert_eq!(
            ShortBoundaryPolicy::from_code(s.code()).map_err(map_err)?,
            s
        );
    }

    let _snap = SwipeBoundarySnapMode::ZeroCrossing {
        search_window_samples: 64,
    };
    let _gap = SwipeGapPolicy::FillFromLane(TakeLaneId(1));
    Ok(())
}

#[test]
fn test_take_clip_handles_and_lane_queries() -> TestOutcome {
    let source = AudioSourceAsset::new(
        AudioSourceId(7),
        "吉他素材",
        10_000,
        48_000,
        1,
        -3.0,
        0xabcd_ef01,
    )
    .map_err(map_err)?;
    let mut lane = TakeLane::new(TakeLaneId(3), "吉他轨", 0, 0x1122_3344).map_err(map_err)?;
    let clip = TakeClip {
        id: TakeClipId(31),
        lane_id: TakeLaneId(3),
        source_id: AudioSourceId(7),
        timeline_range: SampleRange::new(1_000, 5_000).map_err(map_err)?,
        source_offset_frames: 500,
        gain_db: 0.0,
        invert_phase: false,
        muted: false,
        locked: false,
    };
    clip.validate_against_source(&source).map_err(map_err)?;
    assert_eq!(clip.pre_handle_frames_at(SamplePos(1_000)), 500);
    assert_eq!(
        clip.post_handle_frames_at(SamplePos(5_000), source.total_frames),
        5_500
    );
    assert_eq!(clip.source_frame_at(SamplePos(1_200)), Some(700));
    assert_eq!(clip.source_frame_at(SamplePos(999)), None);
    assert_eq!(
        clip.source_frame_extended(SamplePos(900), source.total_frames),
        Some(400)
    );

    lane.insert_clip(clip, &source).map_err(map_err)?;
    assert!(!lane.has_overlapping_clips());
    assert!(lane.clip_at(SamplePos(2_000)).is_some());
    assert!(lane.clip_covering_boundary_left(SamplePos(5_000)).is_some());
    assert!(
        lane.clip_covering_boundary_right(SamplePos(1_000))
            .is_some()
    );
    assert_eq!(
        lane.clips_in_range(SampleRange::new(0, 2_000).map_err(map_err)?)
            .len(),
        1
    );

    let overlap_clip = TakeClip {
        id: TakeClipId(32),
        lane_id: TakeLaneId(3),
        source_id: AudioSourceId(7),
        timeline_range: SampleRange::new(4_000, 6_000).map_err(map_err)?,
        source_offset_frames: 0,
        gain_db: 0.0,
        invert_phase: false,
        muted: false,
        locked: false,
    };
    match lane.insert_clip(overlap_clip, &source) {
        Err(e) => {
            assert_eq!(e.kind(), CompStitchErrorKind::OverlapConflict);
            check_zh(e.message())?;
        }
        Ok(()) => return Err("重叠切片插入应当被拒绝".to_string()),
    }
    Ok(())
}

#[test]
fn test_zero_crossing_finder() -> TestOutcome {
    let samples = [-0.5_f32, -0.2, 0.05, 0.4, 0.6, 0.2, -0.1, -0.5];
    let idx = find_nearest_zero_crossing(&samples, 4, 4);
    assert!(idx == 2 || idx == 6);
    assert_eq!(find_nearest_zero_crossing(&[], 0, 4), 0);
    Ok(())
}

#[test]
fn test_swipe_painting_boundary_move_lock_and_clear() -> TestOutcome {
    let mut session = build_fixture_session(48_000)?;
    let s1 = session
        .paint_swipe_region(
            TakeLaneId(1),
            SampleRange::new(0, 24_000).map_err(map_err)?,
            0.0,
            "第一句",
        )
        .map_err(map_err)?;
    let s2 = session
        .paint_swipe_region(
            TakeLaneId(2),
            SampleRange::new(12_000, 36_000).map_err(map_err)?,
            -1.0,
            "第二句覆盖",
        )
        .map_err(map_err)?;

    let plan = session.build_crossfade_plan().map_err(map_err)?;
    assert_eq!(plan.crossfades.len(), 1);
    assert_eq!(plan.crossfades[0].boundary_pos, SamplePos(12_000));

    session
        .move_shared_boundary(s1, s2, SamplePos(16_000))
        .map_err(map_err)?;
    let plan_after = session.build_crossfade_plan().map_err(map_err)?;
    assert_eq!(plan_after.crossfades.len(), 1);
    assert_eq!(plan_after.crossfades[0].boundary_pos, SamplePos(16_000));

    session.set_region_locked(s1, true).map_err(map_err)?;
    match session.clear_swipe_range(SampleRange::new(0, 8_000).map_err(map_err)?) {
        Err(e) => {
            assert_eq!(e.kind(), CompStitchErrorKind::OverlapConflict);
            check_zh(e.message())?;
        }
        Ok(_) => return Err("锁定划选区间应当禁止清除".to_string()),
    }

    session.set_region_locked(s1, false).map_err(map_err)?;
    let removed = session
        .clear_swipe_range(SampleRange::new(0, 8_000).map_err(map_err)?)
        .map_err(map_err)?;
    assert_eq!(removed, 1);

    assert!(session.undo_depth() > 0);
    session.undo().map_err(map_err)?;
    assert!(session.redo_depth() > 0);
    session.redo().map_err(map_err)?;

    session.set_frozen(true);
    match session.paint_swipe_region(
        TakeLaneId(1),
        SampleRange::new(36_000, 48_000).map_err(map_err)?,
        0.0,
        "冻结测试",
    ) {
        Err(e) => {
            assert_eq!(e.kind(), CompStitchErrorKind::FrozenSession);
            check_zh(e.message())?;
        }
        Ok(_) => return Err("冻结会话应当拒绝修改".to_string()),
    }
    Ok(())
}

#[test]
fn test_crossfade_placements_and_short_policies() -> TestOutcome {
    let mut session = build_fixture_session(24_000)?;
    session
        .paint_swipe_region(
            TakeLaneId(1),
            SampleRange::new(0, 10_000).map_err(map_err)?,
            0.0,
            "左段",
        )
        .map_err(map_err)?;
    session
        .paint_swipe_region(
            TakeLaneId(2),
            SampleRange::new(10_000, 20_000).map_err(map_err)?,
            0.0,
            "右段",
        )
        .map_err(map_err)?;

    for placement in [
        CrossfadePlacement::CenteredOnBoundary,
        CrossfadePlacement::PreBoundaryOnly,
        CrossfadePlacement::PostBoundaryOnly,
        CrossfadePlacement::AdaptiveByHandle,
    ] {
        let cfg = CrossfadeConfig {
            default_length_ms: 10.0,
            min_length_samples: 32,
            max_length_samples: 4_800,
            curve: CrossfadeCurve::EqualPowerSinCos,
            placement,
            short_policy: ShortBoundaryPolicy::ClampToAvailable,
            snap_window_samples: 0,
            phase_mismatch_warning: true,
        };
        session.set_crossfade_config(cfg).map_err(map_err)?;
        let plan = session.build_crossfade_plan().map_err(map_err)?;
        assert_eq!(plan.crossfades.len(), 1);
        let xf = &plan.crossfades[0];
        assert!(xf.gains_at(xf.range.start).is_some());
        assert!(xf.gains_at(xf.range.end).is_none());
    }

    let skip_cfg = CrossfadeConfig {
        default_length_ms: 500.0,
        min_length_samples: 12_000,
        max_length_samples: 48_000,
        curve: CrossfadeCurve::Linear,
        placement: CrossfadePlacement::CenteredOnBoundary,
        short_policy: ShortBoundaryPolicy::SkipCrossfade,
        snap_window_samples: 0,
        phase_mismatch_warning: false,
    };
    session.set_crossfade_config(skip_cfg).map_err(map_err)?;
    let skip_plan = session.build_crossfade_plan().map_err(map_err)?;
    assert!(skip_plan.crossfades.is_empty());
    assert_eq!(skip_plan.skipped_boundaries.len(), 1);

    let strict_cfg = CrossfadeConfig {
        default_length_ms: 500.0,
        min_length_samples: 12_000,
        max_length_samples: 48_000,
        curve: CrossfadeCurve::Linear,
        placement: CrossfadePlacement::CenteredOnBoundary,
        short_policy: ShortBoundaryPolicy::FailStrict,
        snap_window_samples: 0,
        phase_mismatch_warning: false,
    };
    session.set_crossfade_config(strict_cfg).map_err(map_err)?;
    match session.build_crossfade_plan() {
        Err(e) => {
            assert_eq!(e.kind(), CompStitchErrorKind::InsufficientHandle);
            check_zh(e.message())?;
        }
        Ok(_) => return Err("严格短边界策略应当报错".to_string()),
    }

    let direct_plan = build_crossfade_plan(
        &BTreeMap::new(),
        &BTreeMap::new(),
        &[],
        &TimeBaseConfig::default(),
        &CrossfadeConfig::default(),
    )
    .map_err(map_err)?;
    assert!(direct_plan.crossfades.is_empty());
    Ok(())
}

#[test]
fn test_render_comp_mono_buffer_crossfade_continuity() -> TestOutcome {
    let mut session = build_fixture_session(2_000)?;
    session
        .set_crossfade_config(CrossfadeConfig {
            default_length_ms: 2.0,
            min_length_samples: 16,
            max_length_samples: 512,
            curve: CrossfadeCurve::Linear,
            placement: CrossfadePlacement::CenteredOnBoundary,
            short_policy: ShortBoundaryPolicy::ClampToAvailable,
            snap_window_samples: 0,
            phase_mismatch_warning: false,
        })
        .map_err(map_err)?;
    session
        .paint_swipe_region(
            TakeLaneId(1),
            SampleRange::new(0, 1_000).map_err(map_err)?,
            0.0,
            "左段常数",
        )
        .map_err(map_err)?;
    session
        .paint_swipe_region(
            TakeLaneId(2),
            SampleRange::new(1_000, 2_000).map_err(map_err)?,
            0.0,
            "右段常数",
        )
        .map_err(map_err)?;

    let mut pcm = BTreeMap::new();
    pcm.insert(AudioSourceId(1), vec![1.0_f32; 2_000]);
    pcm.insert(AudioSourceId(2), vec![0.0_f32; 2_000]);

    let buf = render_comp_mono_buffer(&session, &pcm, SampleRange::new(0, 2_000).map_err(map_err)?)
        .map_err(map_err)?;
    assert_eq!(buf.len(), 2_000);
    assert!((buf[100] - 1.0).abs() < 1e-4);
    assert!(buf[1_000] < 0.6 && buf[1_000] > 0.4);
    assert!(buf[1_900].abs() < 1e-4);
    Ok(())
}

#[test]
fn test_version_flatten_and_unflatten_restore() -> TestOutcome {
    let mut session = build_fixture_session(24_000)?;
    session
        .paint_swipe_region(
            TakeLaneId(1),
            SampleRange::new(0, 12_000).map_err(map_err)?,
            0.0,
            "主唱A",
        )
        .map_err(map_err)?;
    session
        .paint_swipe_region(
            TakeLaneId(2),
            SampleRange::new(12_000, 24_000).map_err(map_err)?,
            0.0,
            "主唱B",
        )
        .map_err(map_err)?;

    let v1 = session.save_version("第一版拼轨").map_err(map_err)?;
    let sum_before = session.checksum_fnv64();

    session
        .paint_swipe_region(
            TakeLaneId(1),
            SampleRange::new(12_000, 24_000).map_err(map_err)?,
            0.0,
            "临时覆盖",
        )
        .map_err(map_err)?;
    session.switch_version(v1).map_err(map_err)?;
    assert_eq!(session.checksum_fnv64(), sum_before);

    for mode in [
        FlattenMode::NonDestructivePreserveLanes,
        FlattenMode::ConsolidateWithBackupSnapshot,
        FlattenMode::PromoteAndHideLanes,
    ] {
        let receipt = session.flatten_comp(mode).map_err(map_err)?;
        assert_eq!(receipt.mode, mode);
        assert_eq!(receipt.segments.len(), 2);
        assert_eq!(receipt.crossfades.len(), 1);
        if mode == FlattenMode::PromoteAndHideLanes {
            assert_ne!(receipt.checksum_before, receipt.checksum_after);
        } else {
            assert_eq!(receipt.checksum_before, receipt.checksum_after);
        }
        if mode == FlattenMode::ConsolidateWithBackupSnapshot {
            assert!(receipt.backup_version_id.is_some());
        }
        session.unflatten_restore(receipt.id).map_err(map_err)?;
        assert_eq!(session.checksum_fnv64(), sum_before);
    }

    let report = session.audit();
    assert!(!report.has_errors());
    assert_eq!(report.warning_count(), 0);
    check_zh(AuditSeverity::Info.label_zh())?;
    check_zh(&session.format_summary_zh())?;
    Ok(())
}

#[test]
fn test_manifest_encode_decode_and_tamper_detection() -> TestOutcome {
    let mut session = build_fixture_session(24_000)?;
    session
        .paint_swipe_region(
            TakeLaneId(1),
            SampleRange::new(0, 12_000).map_err(map_err)?,
            -0.5,
            "前段",
        )
        .map_err(map_err)?;
    session
        .paint_swipe_region(
            TakeLaneId(2),
            SampleRange::new(12_000, 24_000).map_err(map_err)?,
            0.5,
            "后段",
        )
        .map_err(map_err)?;

    let encoded = session.encode_manifest();
    let decoded = CompSession::decode_manifest(&encoded).map_err(map_err)?;
    assert_eq!(decoded.checksum_fnv64(), session.checksum_fnv64());

    let tampered = encoded.replace("前段", "被篡改");
    match CompSession::decode_manifest(&tampered) {
        Err(e) => {
            assert_eq!(e.kind(), CompStitchErrorKind::ChecksumMismatch);
            check_zh(e.message())?;
        }
        Ok(_) => return Err("被篡改的清单应当校验失败".to_string()),
    }
    Ok(())
}
