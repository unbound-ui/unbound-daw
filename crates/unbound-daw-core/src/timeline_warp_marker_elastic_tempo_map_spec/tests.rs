use super::{
    BeatSnapGrid, BoundaryMode, RipplePolicy, StretchAlertSeverity, TempoBounds, TempoCurveShape,
    TempoMap, TempoPoint, TimingAuditThresholds, WarpMarker, WarpMarkerTrack, WarpSpacingPolicy,
    WarpTempoError, WarpTimebase, audit_timing_accuracy,
};

fn ok<T, E: std::fmt::Display>(res: Result<T, E>, ctx: &str) -> Result<T, String> {
    res.map_err(|err| format!("{ctx}失败: {err}"))
}

fn sample_track(mode: BoundaryMode) -> Result<WarpMarkerTrack, String> {
    let tb = ok(WarpTimebase::new(48_000.0, 960), "创建时间基准")?;
    let policy = WarpSpacingPolicy::default();
    let markers = vec![
        ok(WarpMarker::new(1, 0.0, 0.0, true, "起点"), "锚点1")?,
        ok(WarpMarker::new(2, 24_000.0, 1.0, false, "第2拍"), "锚点2")?,
        ok(WarpMarker::new(3, 48_000.0, 2.0, false, "第3拍"), "锚点3")?,
        ok(WarpMarker::new(4, 96_000.0, 4.0, true, "终点"), "锚点4")?,
    ];
    ok(WarpMarkerTrack::new(tb, policy, mode, markers), "构建轨道")
}

#[test]
fn test_timebase_and_marker_validation() -> Result<(), String> {
    assert!(matches!(
        WarpTimebase::new(100.0, 960),
        Err(WarpTempoError::InvalidTimebase(_))
    ));
    assert!(matches!(
        WarpTimebase::new(48_000.0, 8),
        Err(WarpTempoError::InvalidTimebase(_))
    ));
    let tb = ok(WarpTimebase::new(48_000.0, 960), "时间基准")?;
    assert!((ok(tb.beat_to_tick(2.5), "拍转tick")? - 2400.0).abs() < 1.0e-9);
    assert!((ok(tb.tick_to_beat(1440.0), "tick转拍")? - 1.5).abs() < 1.0e-9);
    assert!((ok(tb.samples_to_seconds(48_000.0), "采样转秒")? - 1.0).abs() < 1.0e-9);
    assert!((ok(tb.seconds_to_samples(0.5), "秒转采样")? - 24_000.0).abs() < 1.0e-9);

    assert!(matches!(
        WarpMarker::new(1, -1.0, 0.0, false, "负采样"),
        Err(WarpTempoError::InvalidMarker(_))
    ));
    assert!(matches!(
        WarpMarker::new(1, 0.0, f64::NAN, false, "非法拍位"),
        Err(WarpTempoError::InvalidMarker(_))
    ));
    Ok(())
}

#[test]
fn test_bidirectional_mapping_and_boundary_modes() -> Result<(), String> {
    let track_clamp = sample_track(BoundaryMode::Clamp)?;
    assert!((ok(track_clamp.source_sample_to_beat(12_000.0), "正向")? - 0.5).abs() < 1.0e-9);
    assert!((ok(track_clamp.beat_to_source_sample(3.0), "反向")? - 72_000.0).abs() < 1.0e-9);
    assert!(
        (ok(track_clamp.source_sample_to_tick(24_000.0), "采样转tick")? - 960.0).abs() < 1.0e-9
    );
    assert!(
        (ok(track_clamp.tick_to_source_sample(1920.0), "tick转采样")? - 48_000.0).abs() < 1.0e-9
    );
    assert!((ok(track_clamp.source_sample_to_beat(-500.0), "左钳制")? - 0.0).abs() < 1.0e-9);
    assert!((ok(track_clamp.beat_to_source_sample(9.0), "右钳制")? - 96_000.0).abs() < 1.0e-9);

    let track_extrap = sample_track(BoundaryMode::ExtrapolateSegment)?;
    assert!((ok(track_extrap.beat_to_source_sample(5.0), "右外推")? - 120_000.0).abs() < 1.0e-9);
    assert!(
        (ok(track_extrap.source_sample_to_beat(120_000.0), "右外推正向")? - 5.0).abs() < 1.0e-9
    );

    let track_reject = sample_track(BoundaryMode::Reject)?;
    assert!(matches!(
        track_reject.source_sample_to_beat(-10.0),
        Err(WarpTempoError::OutOfRangeQuery(_))
    ));
    assert!(matches!(
        track_reject.beat_to_source_sample(5.0),
        Err(WarpTempoError::OutOfRangeQuery(_))
    ));
    Ok(())
}

#[test]
fn test_monotonicity_min_gap_and_insert_remove() -> Result<(), String> {
    let tb = ok(WarpTimebase::new(48_000.0, 960), "时间基准")?;
    let policy = WarpSpacingPolicy::default();
    let bad_mono = vec![
        ok(WarpMarker::new(1, 0.0, 0.0, false, "a"), "a")?,
        ok(WarpMarker::new(2, 24_000.0, 2.0, false, "b"), "b")?,
        ok(WarpMarker::new(3, 48_000.0, 1.5, false, "c"), "c")?,
    ];
    assert!(matches!(
        WarpMarkerTrack::new(tb, policy, BoundaryMode::Clamp, bad_mono),
        Err(WarpTempoError::NonMonotonicMarkers(_))
    ));

    let bad_gap = vec![
        ok(WarpMarker::new(1, 0.0, 0.0, false, "a"), "a")?,
        ok(WarpMarker::new(2, 10.0, 1.0, false, "b"), "b")?,
    ];
    assert!(matches!(
        WarpMarkerTrack::new(tb, policy, BoundaryMode::Clamp, bad_gap),
        Err(WarpTempoError::MinimumGapViolated(_))
    ));

    let mut track = sample_track(BoundaryMode::Clamp)?;
    let mid = ok(WarpMarker::new(5, 72_000.0, 3.0, false, "中点"), "中点")?;
    ok(track.insert_marker(mid), "插入锚点")?;
    assert_eq!(track.markers().len(), 5);
    assert!(matches!(
        track.remove_marker(1),
        Err(WarpTempoError::PinnedMarkerBlocked(1))
    ));
    let removed = ok(track.remove_marker(5), "删除锚点")?;
    assert_eq!(removed.id, 5);
    assert_eq!(track.markers().len(), 4);
    Ok(())
}

#[test]
fn test_tempo_map_all_curve_shapes_and_inverse() -> Result<(), String> {
    let bounds = ok(TempoBounds::new(30.0, 300.0), "BPM上下限")?;
    let points = vec![
        ok(TempoPoint::new(0.0, 120.0, TempoCurveShape::Hold), "段0")?,
        ok(TempoPoint::new(4.0, 120.0, TempoCurveShape::Linear), "段1")?,
        ok(
            TempoPoint::new(8.0, 180.0, TempoCurveShape::Logarithmic),
            "段2",
        )?,
        ok(
            TempoPoint::new(12.0, 90.0, TempoCurveShape::Power { exponent: 2.2 }),
            "段3",
        )?,
        ok(TempoPoint::new(16.0, 150.0, TempoCurveShape::Hold), "段4")?,
    ];
    let map = ok(TempoMap::new(points, bounds), "构建速度图")?;
    assert_eq!(map.bounds(), bounds);
    assert_eq!(map.points().len(), 5);
    assert_eq!(map.cumulative_seconds().len(), 5);

    let tb = ok(WarpTimebase::new(48_000.0, 960), "时间基准")?;
    let probe_beats = [0.0, 2.0, 4.0, 5.5, 8.0, 10.25, 12.0, 13.7, 16.0, 19.5];
    for beat in probe_beats {
        let sec = ok(map.beat_to_seconds(beat), "拍转秒")?;
        let back_beat = ok(map.seconds_to_beat(sec), "秒转拍")?;
        assert!((back_beat - beat).abs() < 1.0e-9);
        let bpm_b = ok(map.bpm_at_beat(beat), "拍查BPM")?;
        let bpm_s = ok(map.bpm_at_seconds(sec), "秒查BPM")?;
        assert!((bpm_b - bpm_s).abs() < 1.0e-6);
        let tick = ok(tb.beat_to_tick(beat), "拍转tick")?;
        let sec_t = ok(map.tick_to_seconds(tick, &tb), "tick转秒")?;
        assert!((sec_t - sec).abs() < 1.0e-9);
        let back_tick = ok(map.seconds_to_tick(sec_t, &tb), "秒转tick")?;
        assert!((back_tick - tick).abs() < 1.0e-6);
    }

    assert!(matches!(
        TempoPoint::new(0.0, 120.0, TempoCurveShape::Power { exponent: 0.01 }),
        Err(WarpTempoError::InvalidTempoPoint(_))
    ));
    assert!(matches!(
        TempoMap::new(Vec::new(), bounds),
        Err(WarpTempoError::EmptyTempoMap)
    ));
    Ok(())
}

#[test]
fn test_stretch_ratio_alerts_and_derive_tempo_map() -> Result<(), String> {
    let tb = ok(WarpTimebase::new(48_000.0, 960), "时间基准")?;
    let policy = WarpSpacingPolicy {
        min_source_sample_gap: 64.0,
        min_beat_gap: 0.05,
        min_stretch_ratio: 0.5,
        max_stretch_ratio: 2.0,
        max_ratio_jump_factor: 1.4,
    };
    let markers = vec![
        ok(WarpMarker::new(1, 0.0, 0.0, true, "m1"), "m1")?,
        ok(WarpMarker::new(2, 24_000.0, 1.0, false, "m2"), "m2")?,
        ok(WarpMarker::new(3, 36_000.0, 2.0, false, "m3"), "m3")?,
        ok(WarpMarker::new(4, 120_000.0, 3.0, true, "m4"), "m4")?,
    ];
    let track = ok(
        WarpMarkerTrack::new(tb, policy, BoundaryMode::Clamp, markers),
        "轨道",
    )?;
    let const_map = ok(
        TempoMap::new(
            vec![ok(
                TempoPoint::new(0.0, 120.0, TempoCurveShape::Hold),
                "恒速",
            )?],
            TempoBounds::default(),
        ),
        "速度图",
    )?;
    let report = ok(track.analyze_stretch_ratios(&const_map), "伸缩分析")?;
    assert_eq!(report.segments.len(), 3);
    assert!(report.max_jump_factor > 1.4);
    assert!(
        report
            .alerts
            .iter()
            .any(|a| a.severity == StretchAlertSeverity::Critical)
    );

    let derived = ok(
        track.derive_tempo_map(
            ok(TempoBounds::new(20.0, 300.0), "反推上限")?,
            TempoCurveShape::Hold,
        ),
        "反推速度图",
    )?;
    assert_eq!(derived.points().len(), 4);
    assert!((derived.points()[0].bpm - 120.0).abs() < 1.0e-6);
    assert!((derived.points()[1].bpm - 240.0).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn test_pin_and_ripple_drag_policies() -> Result<(), String> {
    let tb = ok(WarpTimebase::new(48_000.0, 960), "时间基准")?;
    let policy = WarpSpacingPolicy::default();
    let const_map = ok(
        TempoMap::new(
            vec![ok(
                TempoPoint::new(0.0, 120.0, TempoCurveShape::Hold),
                "恒速",
            )?],
            TempoBounds::default(),
        ),
        "速度图",
    )?;

    let make_track = || -> Result<WarpMarkerTrack, String> {
        let markers = vec![
            ok(WarpMarker::new(1, 0.0, 0.0, true, "m1"), "m1")?,
            ok(WarpMarker::new(2, 24_000.0, 1.0, false, "m2"), "m2")?,
            ok(WarpMarker::new(3, 48_000.0, 2.0, false, "m3"), "m3")?,
            ok(WarpMarker::new(4, 72_000.0, 3.0, false, "m4"), "m4")?,
            ok(WarpMarker::new(5, 96_000.0, 4.0, true, "m5"), "m5")?,
        ];
        ok(
            WarpMarkerTrack::new(tb, policy, BoundaryMode::Clamp, markers),
            "轨道",
        )
    };

    let mut t_local = make_track()?;
    let out_local = ok(
        t_local.drag_marker_beat(2, 1.25, RipplePolicy::LocalOnly, &const_map),
        "局部拖动",
    )?;
    assert_eq!(out_local.moved_markers.len(), 1);
    assert!((t_local.markers()[1].beat_position - 1.25).abs() < 1.0e-9);
    assert!((t_local.markers()[2].beat_position - 2.0).abs() < 1.0e-9);

    let mut t_ripple = make_track()?;
    let out_ripple = ok(
        t_ripple.drag_marker_beat(2, 1.2, RipplePolicy::RippleRightToNextPin, &const_map),
        "涟漪至锁定",
    )?;
    assert_eq!(out_ripple.blocked_by_pin_id, Some(5));
    assert_eq!(out_ripple.moved_markers.len(), 3);
    assert!((t_ripple.markers()[2].beat_position - 2.2).abs() < 1.0e-9);
    assert!((t_ripple.markers()[3].beat_position - 3.2).abs() < 1.0e-9);
    assert!((t_ripple.markers()[4].beat_position - 4.0).abs() < 1.0e-9);

    let mut t_all = make_track()?;
    assert!(matches!(
        t_all.drag_marker_beat(2, 1.2, RipplePolicy::RippleRightAll, &const_map),
        Err(WarpTempoError::PinnedMarkerBlocked(5))
    ));
    ok(t_all.set_pin(5, false), "解锁m5")?;
    let out_all = ok(
        t_all.drag_marker_beat(2, 1.2, RipplePolicy::RippleRightAll, &const_map),
        "全局涟漪",
    )?;
    assert_eq!(out_all.moved_markers.len(), 4);
    assert!((t_all.markers()[4].beat_position - 4.2).abs() < 1.0e-9);

    let mut t_prop = make_track()?;
    let out_prop = ok(
        t_prop.drag_marker_beat(3, 2.5, RipplePolicy::ProportionalBetweenPins, &const_map),
        "按比例重排",
    )?;
    assert_eq!(out_prop.blocked_by_pin_id, Some(5));
    assert!((t_prop.markers()[1].beat_position - 1.25).abs() < 1.0e-9);
    assert!((t_prop.markers()[2].beat_position - 2.5).abs() < 1.0e-9);
    assert!((t_prop.markers()[3].beat_position - 3.25).abs() < 1.0e-9);
    assert!((t_prop.markers()[4].beat_position - 4.0).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn test_beat_snap_planning_and_deterministic_audit() -> Result<(), String> {
    let tb = ok(WarpTimebase::new(48_000.0, 960), "时间基准")?;
    let policy = WarpSpacingPolicy::default();
    let markers = vec![
        ok(WarpMarker::new(1, 0.0, 0.02, true, "m1"), "m1")?,
        ok(WarpMarker::new(2, 24_000.0, 1.04, false, "m2"), "m2")?,
        ok(WarpMarker::new(3, 48_000.0, 1.97, false, "m3"), "m3")?,
        ok(WarpMarker::new(4, 96_000.0, 4.0, true, "m4"), "m4")?,
    ];
    let track = ok(
        WarpMarkerTrack::new(tb, policy, BoundaryMode::Clamp, markers),
        "轨道",
    )?;
    let grid = BeatSnapGrid {
        subdivision_per_beat: 4,
        swing_ratio: 0.5,
        strength: 1.0,
        max_snap_distance_beats: 0.1,
        respect_pinned: true,
    };
    let plan = ok(track.plan_beat_snap(&grid), "吸附规划")?;
    assert_eq!(plan.applied_count, 2);
    assert_eq!(plan.skipped_count, 2);
    assert!((plan.resulting_track.markers()[0].beat_position - 0.02).abs() < 1.0e-9);
    assert!((plan.resulting_track.markers()[1].beat_position - 1.0).abs() < 1.0e-9);
    assert!((plan.resulting_track.markers()[2].beat_position - 2.0).abs() < 1.0e-9);
    assert!(plan.max_abs_delta_beat > 0.03);

    let tempo_map = ok(
        TempoMap::new(
            vec![
                ok(TempoPoint::new(0.0, 118.0, TempoCurveShape::Linear), "p0")?,
                ok(
                    TempoPoint::new(2.0, 132.0, TempoCurveShape::Power { exponent: 1.5 }),
                    "p1",
                )?,
                ok(TempoPoint::new(4.0, 124.0, TempoCurveShape::Hold), "p2")?,
            ],
            TempoBounds::default(),
        ),
        "速度图",
    )?;
    let thresholds = TimingAuditThresholds::default();
    let audit_a = ok(
        audit_timing_accuracy(&plan.resulting_track, &tempo_map, 33, &thresholds),
        "审计A",
    )?;
    let audit_b = ok(
        audit_timing_accuracy(&plan.resulting_track, &tempo_map, 33, &thresholds),
        "审计B",
    )?;
    assert!(audit_a.passed);
    assert!(audit_a.violations.is_empty());
    assert_eq!(audit_a.probe_count, 33);
    assert_eq!(audit_a.probes.len(), 33);
    assert_eq!(audit_a.deterministic_digest, audit_b.deterministic_digest);
    assert!(audit_a.rms_sample_roundtrip_error <= thresholds.max_sample_roundtrip_error);
    assert!(audit_a.rms_beat_roundtrip_error <= thresholds.max_beat_roundtrip_error);

    assert_eq!(track.timebase(), tb);
    assert_eq!(track.policy(), policy);
    assert_eq!(track.boundary_mode(), BoundaryMode::Clamp);
    Ok(())
}

#[test]
fn test_error_messages_are_simplified_chinese() -> Result<(), String> {
    let err = WarpTempoError::EmptyTempoMap;
    let msg = format!("{err}");
    assert!(msg.contains("速度图不能为空"));
    let err2 = WarpTempoError::PinnedMarkerBlocked(9);
    assert!(format!("{err2}").contains("锁定锚点 9"));
    Ok(())
}
