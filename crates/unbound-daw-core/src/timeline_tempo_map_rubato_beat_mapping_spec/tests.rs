use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn build_rubato_anchors() -> Result<AnchorSet, RubatoMappingError> {
    let mut set = AnchorSet::new();
    set.insert(RubatoAnchor::new(
        AnchorId(1),
        0,
        0.0,
        1.0,
        AnchorLockState::Reference,
        AnchorSource::ManualTap,
        "起始强拍",
    )?)?;
    set.insert(RubatoAnchor::new(
        AnchorId(2),
        960,
        0.6,
        0.95,
        AnchorLockState::Pinned,
        AnchorSource::TransientAnalysis,
        "第一拍慢起",
    )?)?;
    set.insert(RubatoAnchor::new(
        AnchorId(3),
        1920,
        1.1,
        0.92,
        AnchorLockState::Unlocked,
        AnchorSource::TransientAnalysis,
        "第二拍渐快",
    )?)?;
    set.insert(RubatoAnchor::new(
        AnchorId(4),
        2880,
        1.5,
        0.90,
        AnchorLockState::Unlocked,
        AnchorSource::MidiPerformance,
        "第三拍推动",
    )?)?;
    set.insert(RubatoAnchor::new(
        AnchorId(5),
        3840,
        2.05,
        0.98,
        AnchorLockState::Pinned,
        AnchorSource::ImportedWarpMarker,
        "第二小节回稳",
    )?)?;
    Ok(set)
}

#[test]
fn test_time_signature_and_musical_grid_roundtrip() -> Result<(), RubatoMappingError> {
    let mut grid = MusicalGrid::new(960, TimeSignature::common_time())?;
    let sig_tick = grid.add_time_signature_at_bar(3, TimeSignature::waltz_time())?;
    assert_eq!(sig_tick, 2 * 4 * 960);

    let p1 = grid.bar_beat_to_tick(2, 3, 240)?;
    assert_eq!(p1, 4 * 960 + 2 * 960 + 240);
    let pos1 = grid.tick_to_bar_beat(p1)?;
    assert_eq!(
        pos1,
        MusicalPosition {
            bar: 2,
            beat: 3,
            tick_in_beat: 240,
        }
    );

    let p2 = grid.bar_beat_to_tick(4, 2, 480)?;
    let pos2 = grid.tick_to_bar_beat(p2)?;
    assert_eq!(
        pos2,
        MusicalPosition {
            bar: 4,
            beat: 2,
            tick_in_beat: 480,
        }
    );

    let bad_beat = grid.bar_beat_to_tick(3, 4, 0);
    assert!(matches!(
        bad_beat,
        Err(RubatoMappingError::InvalidBarBeatPosition { bar: 3, beat: 4 })
    ));

    let bad_sig = TimeSignature::new(4, 3);
    assert!(matches!(
        bad_sig,
        Err(RubatoMappingError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3,
        })
    ));

    let ticks = grid.beat_grid_ticks_in_range(0, 3840, SnapSubdivision::Beat)?;
    assert_eq!(ticks, vec![0, 960, 1920, 2880, 3840]);
    Ok(())
}

#[test]
fn test_constant_bpm_bidirectional_tick_second_frame_mapping() -> Result<(), RubatoMappingError> {
    let map =
        RubatoTempoMap::from_constant_bpm(120.0, 4, 960, 48_000, TimeSignature::common_time())?;
    assert!(approx_eq(map.end_sec(), 8.0, 1e-9));

    for tick in [0_i64, 480, 960, 1920, 3840, 7680, 15_360] {
        let sec = map.tick_to_seconds(tick)?;
        let expected_sec = (tick as f64 / 960.0) * 0.5;
        assert!(approx_eq(sec, expected_sec, 1e-9));

        let back_tick = map.seconds_to_tick(sec)?;
        assert_eq!(back_tick, tick);

        let frame = map.tick_to_sample_frame(tick)?;
        let frame_back_tick = map.sample_frame_to_tick(frame)?;
        assert_eq!(frame_back_tick, tick);
    }

    assert_eq!(map.bpm_at_tick(1920)?, 120.0);
    assert!(approx_eq(map.bpm_at_seconds(2.5)?, 120.0, 1e-9));
    Ok(())
}

#[test]
fn test_linear_accelerando_and_ritardando_roundtrip() -> Result<(), RubatoMappingError> {
    let segs = vec![
        TempoRampSegment {
            index: 0,
            start_tick: 0,
            end_tick: 3840,
            start_sec: 0.0,
            start_bpm: 80.0,
            end_bpm: 160.0,
            kind: RampKind::Linear,
            bezier: None,
        },
        TempoRampSegment {
            index: 1,
            start_tick: 3840,
            end_tick: 7680,
            start_sec: 0.0,
            start_bpm: 160.0,
            end_bpm: 90.0,
            kind: RampKind::Linear,
            bezier: None,
        },
    ];
    let map = RubatoTempoMap::from_segments(
        960,
        48_000,
        TimeSignature::common_time(),
        BpmClampPolicy::standard(),
        segs,
    )?;

    assert_eq!(map.segments()[0].direction(), RampDirection::Accelerando);
    assert_eq!(map.segments()[1].direction(), RampDirection::Ritardando);

    let expected_first_dur = (60.0 * 4.0) / (160.0 - 80.0) * (160.0_f64 / 80.0_f64).ln();
    assert!(approx_eq(
        map.segments()[0].duration_seconds(960),
        expected_first_dur,
        1e-9
    ));

    for tick in [0_i64, 320, 960, 1920, 3100, 3840, 4800, 6240, 7680] {
        let err_ticks = map.roundtrip_tick_error_ticks(tick)?;
        assert!(err_ticks <= 1);
        let sec = map.tick_to_seconds(tick)?;
        let err_ms = map.roundtrip_second_error_ms(sec)?;
        assert!(err_ms < 1e-6);
    }

    assert!(map.bpm_at_tick(1920)? > 110.0);
    assert!(map.bpm_at_tick(5760)? < 130.0);
    Ok(())
}

#[test]
fn test_bezier_ramp_monotonicity_and_inverse_convergence() -> Result<(), RubatoMappingError> {
    let ctrl = BezierControlPoints::new(0.42, 0.0, 0.58, 1.0)?;
    assert!(approx_eq(ctrl.eval_v_at_u(0.0), 0.0, 1e-9));
    assert!(approx_eq(ctrl.eval_v_at_u(1.0), 1.0, 1e-9));
    assert!(approx_eq(ctrl.eval_v_at_u(0.5), 0.5, 1e-4));

    let segs = vec![
        TempoRampSegment {
            index: 0,
            start_tick: 0,
            end_tick: 3840,
            start_sec: 0.0,
            start_bpm: 90.0,
            end_bpm: 150.0,
            kind: RampKind::Bezier,
            bezier: Some(BezierControlPoints::smooth_accel()),
        },
        TempoRampSegment {
            index: 1,
            start_tick: 3840,
            end_tick: 7680,
            start_sec: 0.0,
            start_bpm: 150.0,
            end_bpm: 100.0,
            kind: RampKind::Bezier,
            bezier: Some(BezierControlPoints::smooth_ritard()),
        },
    ];
    let map = RubatoTempoMap::from_segments(
        960,
        44_100,
        TimeSignature::common_time(),
        BpmClampPolicy::standard(),
        segs,
    )?;

    let mut prev_sec = -1.0;
    for step in 0..=32 {
        let tick = step * 240;
        let sec = map.tick_to_seconds(tick)?;
        assert!(sec > prev_sec);
        prev_sec = sec;
        let err_ms = map.roundtrip_second_error_ms(sec)?;
        assert!(err_ms < 1e-4);
    }

    let invalid_ctrl = BezierControlPoints::new(1.2, 0.5, 0.3, 0.8);
    assert!(matches!(
        invalid_ctrl,
        Err(RubatoMappingError::InvalidRampControlPoint { .. })
    ));
    Ok(())
}

#[test]
fn test_bpm_clamp_protection_auto_and_strict_modes() -> Result<(), RubatoMappingError> {
    let segs_auto = vec![
        TempoRampSegment {
            index: 0,
            start_tick: 0,
            end_tick: 960,
            start_sec: 0.0,
            start_bpm: 100.0,
            end_bpm: 100.0,
            kind: RampKind::Step,
            bezier: None,
        },
        TempoRampSegment {
            index: 1,
            start_tick: 960,
            end_tick: 1920,
            start_sec: 0.0,
            start_bpm: 450.0,
            end_bpm: 450.0,
            kind: RampKind::Step,
            bezier: None,
        },
    ];
    let auto_map = RubatoTempoMap::from_segments(
        960,
        48_000,
        TimeSignature::common_time(),
        BpmClampPolicy::standard(),
        segs_auto.clone(),
    )?;
    assert!(!auto_map.clamp_records().is_empty());
    let clamped_bpm = auto_map.bpm_at_tick(1200)?;
    assert!(clamped_bpm <= 220.0 + 1e-6);

    let strict_res = RubatoTempoMap::from_segments(
        960,
        48_000,
        TimeSignature::common_time(),
        BpmClampPolicy::strict(),
        segs_auto,
    );
    assert!(matches!(
        strict_res,
        Err(RubatoMappingError::InvalidBpm { .. })
            | Err(RubatoMappingError::BpmJumpClampViolation { .. })
    ));
    Ok(())
}

#[test]
fn test_rubato_anchors_validation_and_alignment_report() -> Result<(), RubatoMappingError> {
    let mut anchors = build_rubato_anchors()?;
    let dup_id = RubatoAnchor::new(
        AnchorId(1),
        4800,
        2.5,
        0.9,
        AnchorLockState::Unlocked,
        AnchorSource::ManualTap,
        "重复编号",
    )?;
    assert!(matches!(
        anchors.insert(dup_id),
        Err(RubatoMappingError::DuplicateAnchorId { id: 1 })
    ));

    let ref_edit = anchors.update_anchor_time(AnchorId(1), 0.1);
    assert!(matches!(
        ref_edit,
        Err(RubatoMappingError::ProtectedRegionConflict { region_id: 1, .. })
    ));

    let mono_err = anchors.update_anchor_time(AnchorId(2), 1.3);
    assert!(matches!(
        mono_err,
        Err(RubatoMappingError::NonMonotonicAnchorSequence { .. })
    ));
    assert!(approx_eq(
        anchors.get(AnchorId(2)).map(|a| a.seconds).unwrap_or(0.0),
        0.6,
        1e-9
    ));

    let map = RubatoTempoMap::from_anchors(
        960,
        48_000,
        TimeSignature::common_time(),
        BpmClampPolicy::standard(),
        anchors,
        RampKind::Step,
        None,
    )?;
    let report = map.evaluate_anchor_alignment()?;
    assert_eq!(report.total_anchors, 5);
    assert!(report.max_abs_error_ms < 1e-6);
    assert!(report.rms_error_ms < 1e-6);
    Ok(())
}

#[test]
fn test_audio_beat_snapping_strength_and_window() -> Result<(), RubatoMappingError> {
    let map =
        RubatoTempoMap::from_constant_bpm(120.0, 4, 960, 48_000, TimeSignature::common_time())?;
    let near_beat_sec = 0.515;
    let full_snap = map.snap_seconds_to_grid(near_beat_sec, SnapSubdivision::Beat, 1.0, 30.0)?;
    assert_eq!(full_snap.target_tick, 960);
    assert!(approx_eq(full_snap.snapped_sec, 0.5, 1e-9));
    assert!(approx_eq(full_snap.applied_strength, 1.0, 1e-9));

    let half_snap = map.snap_seconds_to_grid(near_beat_sec, SnapSubdivision::Beat, 0.5, 30.0)?;
    assert!(approx_eq(half_snap.snapped_sec, 0.5075, 1e-9));
    assert!(approx_eq(half_snap.delta_ms, -7.5, 1e-6));

    let outside_window = map.snap_seconds_to_grid(0.58, SnapSubdivision::Beat, 1.0, 20.0)?;
    assert!(approx_eq(outside_window.snapped_sec, 0.58, 1e-9));
    assert!(approx_eq(outside_window.applied_strength, 0.0, 1e-9));

    let frame_in = map.seconds_to_sample_frame(1.012)?;
    let frame_snap = map.snap_sample_frame_to_grid(frame_in, SnapSubdivision::Beat, 1.0, 25.0)?;
    assert_eq!(frame_snap.snapped_frame, 48_000);
    Ok(())
}

#[test]
fn test_region_retime_protection_modes_and_conflicts() -> Result<(), RubatoMappingError> {
    let old_map =
        RubatoTempoMap::from_constant_bpm(120.0, 8, 960, 48_000, TimeSignature::common_time())?;
    let new_map =
        RubatoTempoMap::from_constant_bpm(100.0, 8, 960, 48_000, TimeSignature::common_time())?;

    let mut registry = RegionRegistry::new();
    let beat_region = TimelineRegion::from_tempo_map(
        RegionId(1),
        1,
        RegionMediaKind::Midi,
        RegionProtectionMode::BeatLocked,
        960,
        2880,
        "MIDI 旋律",
        &old_map,
    )?;
    let time_region = TimelineRegion::from_tempo_map(
        RegionId(2),
        2,
        RegionMediaKind::Audio,
        RegionProtectionMode::TimeLocked,
        0,
        3840,
        "独白音频",
        &old_map,
    )?;
    let pinned_region = TimelineRegion::from_tempo_map(
        RegionId(3),
        3,
        RegionMediaKind::Audio,
        RegionProtectionMode::AnchorPinned,
        1920,
        3840,
        "打击乐锚定",
        &old_map,
    )?;
    registry.insert(beat_region)?;
    registry.insert(time_region)?;
    registry.insert(pinned_region)?;

    let plan = registry.plan_retime(&old_map, &new_map, false)?;
    assert!(!plan.has_conflicts());
    let applied = registry.apply_retime_plan(&plan, &new_map)?;
    assert_eq!(applied, 3);

    if let Some(midi) = registry.get(RegionId(1)) {
        assert_eq!(midi.start_tick, 960);
        assert_eq!(midi.end_tick, 2880);
        assert!(approx_eq(midi.start_sec, 0.6, 1e-9));
        assert!(approx_eq(midi.end_sec, 1.8, 1e-9));
    }
    if let Some(audio) = registry.get(RegionId(2)) {
        assert!(approx_eq(audio.start_sec, 0.0, 1e-9));
        assert!(approx_eq(audio.end_sec, 2.0, 1e-9));
        assert!(audio.end_tick < 3840);
    }
    if let Some(pinned) = registry.get(RegionId(3)) {
        assert!(approx_eq(pinned.start_sec, 1.0, 1e-9));
        assert_eq!(pinned.duration_ticks(), 1920);
    }

    let mut frozen_reg = RegionRegistry::new();
    frozen_reg.insert(TimelineRegion::from_tempo_map(
        RegionId(99),
        4,
        RegionMediaKind::Audio,
        RegionProtectionMode::Frozen,
        960,
        1920,
        "冻结母带",
        &old_map,
    )?)?;
    let frozen_plan = frozen_reg.plan_retime(&old_map, &new_map, false)?;
    assert!(frozen_plan.has_conflicts());
    let err = frozen_reg.apply_retime_plan(&frozen_plan, &new_map);
    assert!(matches!(
        err,
        Err(RubatoMappingError::ProtectedRegionConflict { region_id: 99, .. })
    ));
    Ok(())
}

#[test]
fn test_session_manager_undo_redo_and_digest() -> Result<(), RubatoMappingError> {
    let base_map =
        RubatoTempoMap::from_constant_bpm(120.0, 4, 960, 48_000, TimeSignature::common_time())?;
    let mut manager = RubatoSessionManager::new(base_map.clone());
    manager
        .regions_mut()
        .insert(TimelineRegion::from_tempo_map(
            RegionId(10),
            1,
            RegionMediaKind::Midi,
            RegionProtectionMode::BeatLocked,
            0,
            3840,
            "主旋律",
            &base_map,
        )?)?;

    let fast_map =
        RubatoTempoMap::from_constant_bpm(150.0, 4, 960, 48_000, TimeSignature::common_time())?;
    let dry_plan = manager.apply_tempo_map_with_retime(fast_map.clone(), "预览加速", true)?;
    assert!(dry_plan.dry_run);
    assert_eq!(manager.undo_depth(), 0);
    assert!(approx_eq(manager.active_map().bpm_at_tick(0)?, 120.0, 1e-9));

    let live_plan = manager.apply_tempo_map_with_retime(fast_map, "应用加速", false)?;
    assert!(!live_plan.has_conflicts());
    assert_eq!(manager.undo_depth(), 1);
    assert_eq!(manager.active_map().revision(), 2);
    assert!(approx_eq(manager.active_map().bpm_at_tick(0)?, 150.0, 1e-9));

    let _ = manager.undo()?;
    assert_eq!(manager.redo_depth(), 1);
    assert!(approx_eq(manager.active_map().bpm_at_tick(0)?, 120.0, 1e-9));

    let _ = manager.redo()?;
    assert!(approx_eq(manager.active_map().bpm_at_tick(0)?, 150.0, 1e-9));

    let digest = manager.active_map().to_canonical_digest();
    assert!(digest.contains("版本=2"));
    assert!(digest.contains("PPQ=960"));
    assert!(digest.contains("采样率=48000"));
    Ok(())
}

#[test]
fn test_chinese_error_display_and_curve_sampling() -> Result<(), RubatoMappingError> {
    let err = RubatoMappingError::InvalidSampleRate { rate: 123 };
    let msg = err.to_string();
    assert!(msg.contains("采样率无效"));

    let empty = RubatoMappingError::EmptyTempoMap;
    assert!(empty.to_string().contains("速度图不能为空"));

    let map =
        RubatoTempoMap::from_constant_bpm(100.0, 2, 960, 48_000, TimeSignature::common_time())?;
    let samples = map.sample_tempo_curve(0, 3840, 8)?;
    assert_eq!(samples.len(), 9);
    assert_eq!(samples[0].0, 0);
    assert_eq!(samples[8].0, 3840);
    Ok(())
}
