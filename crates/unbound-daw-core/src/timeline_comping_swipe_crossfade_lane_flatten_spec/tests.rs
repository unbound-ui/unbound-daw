use super::*;
use std::collections::BTreeMap;

fn make_lane(lane_id: u64, name: &str, priority: i32) -> TakeLane {
    TakeLane {
        lane_id,
        name: name.to_string(),
        priority,
        visible: true,
        locked: false,
        takes: BTreeMap::new(),
    }
}

fn make_take(
    lane_id: u64,
    take_id: u64,
    start: u64,
    end: u64,
    gain_db: f64,
    transients: Vec<TransientMarker>,
) -> Result<TakeClip, CompingError> {
    Ok(TakeClip {
        take_id,
        lane_id,
        name: format!("Take-{lane_id}-{take_id}"),
        range: SampleRange::new(start, end)?,
        gain_db,
        muted: false,
        transients,
    })
}

fn build_demo_session() -> Result<CompingSession, CompingError> {
    let timeline = SampleRange::new(0, 48_000)?;
    let mut session = CompingSession::new(48_000, timeline)?;
    session.add_lane(make_lane(1, "主唱A", 10))?;
    session.add_lane(make_lane(2, "主唱B", 20))?;
    session.add_lane(make_lane(3, "主唱C", 30))?;

    session.add_take(make_take(
        1,
        101,
        0,
        48_000,
        0.0,
        vec![TransientMarker {
            sample_pos: 16_000,
            strength: 0.9,
            label: "爆破音".to_string(),
        }],
    )?)?;
    session.add_take(make_take(2, 201, 0, 48_000, -1.5, Vec::new())?)?;
    session.add_take(make_take(3, 301, 8_000, 40_000, 1.0, Vec::new())?)?;
    Ok(session)
}

#[test]
fn sample_range_operations_are_exact() -> Result<(), CompingError> {
    assert!(SampleRange::new(100, 100).is_err());
    assert!(SampleRange::new(200, 100).is_err());

    let base = SampleRange::new(10, 50)?;
    assert_eq!(base.len(), 40);
    assert!(!base.is_empty());
    assert!(base.contains_sample(10));
    assert!(!base.contains_sample(50));

    let middle = SampleRange::new(20, 35)?;
    let pieces = base.subtract(middle);
    assert_eq!(
        pieces,
        vec![SampleRange::new(10, 20)?, SampleRange::new(35, 50)?]
    );

    let full_cut = base.subtract(SampleRange::new(0, 60)?);
    assert!(full_cut.is_empty());

    let disjoint = SampleRange::new(60, 80)?;
    assert_eq!(base.intersection(disjoint), None);
    assert_eq!(base.subtract(disjoint), vec![base]);
    Ok(())
}

#[test]
fn swipe_selection_maintains_mutual_exclusivity_and_coalesces() -> Result<(), CompingError> {
    let mut map = SwipeSelectionMap::new();
    let displaced_empty = map.apply_swipe(SwipeSegment {
        lane_id: 1,
        take_id: 101,
        range: SampleRange::new(0, 20_000)?,
        locked: false,
    });
    assert!(displaced_empty.is_empty());

    let displaced = map.apply_swipe(SwipeSegment {
        lane_id: 2,
        take_id: 201,
        range: SampleRange::new(5_000, 15_000)?,
        locked: false,
    });
    assert_eq!(displaced.len(), 1);
    assert_eq!(displaced[0].lane_id, 1);
    assert_eq!(displaced[0].range, SampleRange::new(5_000, 15_000)?);
    assert!(map.verify_mutual_exclusivity());
    assert_eq!(map.len(), 3);
    assert_eq!(map.splice_boundaries().len(), 2);

    let _ = map.apply_swipe(SwipeSegment {
        lane_id: 1,
        take_id: 101,
        range: SampleRange::new(5_000, 15_000)?,
        locked: false,
    });
    assert_eq!(map.len(), 1);
    assert_eq!(map.segments()[0].range, SampleRange::new(0, 20_000)?);
    assert!(map.splice_boundaries().is_empty());
    Ok(())
}

#[test]
fn coverage_ratio_and_gaps_track_unselected_regions() -> Result<(), CompingError> {
    let mut map = SwipeSelectionMap::new();
    let total = SampleRange::new(0, 1_000)?;
    let _ = map.apply_swipe(SwipeSegment {
        lane_id: 1,
        take_id: 1,
        range: SampleRange::new(100, 400)?,
        locked: false,
    });
    let _ = map.apply_swipe(SwipeSegment {
        lane_id: 2,
        take_id: 2,
        range: SampleRange::new(600, 900)?,
        locked: false,
    });
    assert!((map.coverage_ratio(total) - 0.6).abs() < 1e-9);
    assert_eq!(
        map.gaps_within(total),
        vec![
            SampleRange::new(0, 100)?,
            SampleRange::new(400, 600)?,
            SampleRange::new(900, 1_000)?,
        ]
    );

    let cleared = map.clear_range(SampleRange::new(200, 700)?);
    assert_eq!(cleared.len(), 2);
    assert!((map.coverage_ratio(total) - 0.3).abs() < 1e-9);
    Ok(())
}

#[test]
fn equal_power_crossfade_preserves_constant_power() -> Result<(), CompingError> {
    let left_range = SampleRange::new(0, 10_000)?;
    let right_range = SampleRange::new(10_000, 20_000)?;
    let mut config = CrossfadeConfig::default_for_rate(48_000)?;
    config.default_fade_samples = 480;

    for curve in [
        CrossfadeCurveKind::EqualPowerSineCos,
        CrossfadeCurveKind::EqualPowerSqrt,
        CrossfadeCurveKind::SCurveEqualPower,
    ] {
        config.curve = curve;
        let window = generate_crossfade_window(10_000, left_range, right_range, &config)?;
        assert_eq!(window.fade_out_gains.len(), 480);
        assert_eq!(window.fade_in_gains.len(), 480);
        assert!(window.peak_energy_error < 1e-12);
        assert!((window.min_energy - 1.0).abs() < 1e-12);
        assert!((window.max_energy - 1.0).abs() < 1e-12);
        assert!((window.fade_out_gains[0] - 1.0).abs() < 1e-12);
        assert!(window.fade_in_gains[0].abs() < 1e-12);
        assert!(window.fade_out_gains[479].abs() < 1e-12);
        assert!((window.fade_in_gains[479] - 1.0).abs() < 1e-12);
    }

    config.curve = CrossfadeCurveKind::Linear;
    let linear_win = generate_crossfade_window(10_000, left_range, right_range, &config)?;
    assert!(linear_win.peak_energy_error > 0.4);

    let left_buf = vec![1.0; 480];
    let right_buf = vec![0.0; 480];
    let mixed = apply_crossfade(&linear_win, &left_buf, &right_buf)?;
    assert_eq!(mixed.len(), 480);
    assert!((mixed[0] - 1.0).abs() < 1e-12);
    assert!(mixed[479].abs() < 1e-12);
    Ok(())
}

#[test]
fn crossfade_rejects_insufficient_overlap_and_mismatched_buffers() -> Result<(), CompingError> {
    let config = CrossfadeConfig {
        default_fade_samples: 100,
        min_fade_samples: 20,
        max_fade_samples: 500,
        curve: CrossfadeCurveKind::EqualPowerSineCos,
        alignment: CrossfadeAlignment::Centered,
    };
    let short_left = SampleRange::new(0, 5)?;
    let short_right = SampleRange::new(5, 10)?;
    let err = generate_crossfade_window(5, short_left, short_right, &config);
    assert!(matches!(err, Err(CompingError::OverlapTooShort { .. })));

    let valid_win = generate_crossfade_window(
        1_000,
        SampleRange::new(0, 1_000)?,
        SampleRange::new(1_000, 2_000)?,
        &config,
    )?;
    let buf_err = apply_crossfade(&valid_win, &[0.0; 10], &[0.0; 10]);
    assert!(matches!(
        buf_err,
        Err(CompingError::CrossfadeBufferLengthMismatch { .. })
    ));
    Ok(())
}

#[test]
fn transient_avoidance_shifts_splice_away_from_attack() -> Result<(), CompingError> {
    let left = SampleRange::new(0, 16_000)?;
    let right = SampleRange::new(16_000, 32_000)?;
    let config = TransientGuardConfig::default_for_rate(48_000)?;
    let transients = vec![TransientMarker {
        sample_pos: 16_000,
        strength: 0.85,
        label: "辅音起音".to_string(),
    }];

    let decision = compute_transient_avoidance_offset(16_000, left, right, &transients, &config)?;
    assert!(decision.resolved_safe);
    assert!(!decision.clamped_by_bounds);
    assert_eq!(decision.avoided_transient_sample, Some(16_000));
    assert_eq!(decision.adjusted_splice, 15_760);
    assert_eq!(decision.shift_samples, -240);

    let weak = vec![TransientMarker {
        sample_pos: 16_000,
        strength: 0.1,
        label: "底噪".to_string(),
    }];
    let no_shift = compute_transient_avoidance_offset(16_000, left, right, &weak, &config)?;
    assert_eq!(no_shift.shift_samples, 0);
    assert_eq!(no_shift.adjusted_splice, 16_000);
    Ok(())
}

#[test]
fn transient_avoidance_respects_later_preference_and_bounds() -> Result<(), CompingError> {
    let left = SampleRange::new(15_900, 16_000)?;
    let right = SampleRange::new(16_000, 20_000)?;
    let mut config = TransientGuardConfig::default_for_rate(48_000)?;
    config.prefer_earlier = false;

    let transients = vec![TransientMarker {
        sample_pos: 16_000,
        strength: 0.9,
        label: "强瞬态".to_string(),
    }];
    let decision = compute_transient_avoidance_offset(16_000, left, right, &transients, &config)?;
    assert!(decision.resolved_safe);
    assert_eq!(decision.adjusted_splice, 16_384);
    assert_eq!(decision.shift_samples, 384);
    Ok(())
}

#[test]
fn snapshots_switch_cleanly_between_comp_versions() -> Result<(), CompingError> {
    let mut session = build_demo_session()?;
    let _ = session.swipe_select(1, 101, SampleRange::new(0, 24_000)?)?;
    let _ = session.swipe_select(2, 201, SampleRange::new(24_000, 48_000)?)?;
    let snap_a = session.save_snapshot("方案A", "前段主唱A，后段主唱B")?;

    let _ = session.swipe_select(3, 301, SampleRange::new(12_000, 36_000)?)?;
    let snap_b = session.save_snapshot("方案B", "中段切到主唱C")?;

    assert_eq!(session.active_snapshot_id, Some(snap_b));
    assert_eq!(session.active_selection.len(), 3);

    session.switch_snapshot(snap_a)?;
    assert_eq!(session.active_snapshot_id, Some(snap_a));
    assert_eq!(session.active_selection.len(), 2);
    assert_eq!(session.active_selection.used_lanes().len(), 2);

    let removed = session.delete_snapshot(snap_b)?;
    assert_eq!(removed.name, "方案B");
    assert!(matches!(
        session.switch_snapshot(snap_b),
        Err(CompingError::SnapshotNotFound { .. })
    ));
    Ok(())
}

#[test]
fn non_destructive_flatten_and_restore_round_trip() -> Result<(), CompingError> {
    let mut session = build_demo_session()?;
    let fade_cfg = CrossfadeConfig::default_for_rate(48_000)?;
    let tr_cfg = TransientGuardConfig::default_for_rate(48_000)?;

    let _ = session.swipe_select(1, 101, SampleRange::new(0, 16_000)?)?;
    let _ = session.swipe_select(2, 201, SampleRange::new(16_000, 32_000)?)?;
    let _ = session.swipe_select(1, 101, SampleRange::new(32_000, 48_000)?)?;
    let snap_id = session.save_snapshot("终版", "三段划选")?;

    let before_selection = session.active_selection.clone();
    let before_lanes = session.lanes.clone();

    let flatten_id = session.flatten_non_destructive(&fade_cfg, &tr_cfg)?;
    assert_eq!(session.active_flatten_id, Some(flatten_id));

    let blocked = session.swipe_select(2, 201, SampleRange::new(0, 8_000)?);
    assert!(matches!(
        blocked,
        Err(CompingError::AlreadyFlattened { .. })
    ));

    let record = match session.flatten_history.get(&flatten_id) {
        Some(r) => r,
        None => return Err(CompingError::FlattenRecordNotFound { flatten_id }),
    };
    assert_eq!(record.flattened_clips.len(), 3);
    assert_eq!(record.flattened_crossfades.len(), 2);
    assert_eq!(record.source_snapshot_id, Some(snap_id));
    assert!(!record.restored);
    assert_eq!(session.active_selection.splice_boundaries().len(), 2);

    session.restore_from_flatten(flatten_id)?;
    assert_eq!(session.active_flatten_id, None);
    assert_eq!(session.active_selection, before_selection);
    assert_eq!(session.lanes, before_lanes);
    assert_eq!(session.active_snapshot_id, Some(snap_id));

    let double_restore = session.restore_from_flatten(flatten_id);
    assert!(matches!(
        double_restore,
        Err(CompingError::FlattenAlreadyRestored { .. })
    ));

    let summary = session.summarize();
    assert_eq!(summary.lane_count, 3);
    assert_eq!(summary.total_takes, 3);
    assert_eq!(summary.active_segment_count, 3);
    assert!(!summary.is_flattened);
    assert!((summary.coverage_ratio - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() -> Result<(), CompingError> {
    let err = CompingError::TakeRangeOutOfBounds {
        lane_id: 2,
        take_id: 201,
        swipe_start: 100,
        swipe_end: 500,
    };
    let text = err.to_string();
    assert!(text.contains("划选区间超出片段范围"));
    assert!(text.contains("201"));

    let mut session = build_demo_session()?;
    let empty_name = session.save_snapshot("   ", "");
    assert!(matches!(empty_name, Err(CompingError::EmptySnapshotName)));

    let locked_err = session.add_lane(TakeLane {
        lane_id: 9,
        name: "锁定轨".to_string(),
        priority: 0,
        visible: true,
        locked: true,
        takes: BTreeMap::new(),
    });
    assert!(locked_err.is_ok());
    let add_to_locked = session.add_take(make_take(9, 901, 0, 1_000, 0.0, Vec::new())?);
    assert!(matches!(
        add_to_locked,
        Err(CompingError::LaneLocked { lane_id: 9 })
    ));
    Ok(())
}
