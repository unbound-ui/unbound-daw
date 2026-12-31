use std::collections::BTreeSet;

use super::{
    AutomationLaneSnapshot, AutomationPointEntry, AutomationSnapshot, ConflictPolicy, CurveShape,
    DEFAULT_CHANGE_THRESHOLD, DiffConfig, Fnv1a64, LaneChangeKind, MAX_POINTS_PER_LANE,
    PointChangeKind, RollbackActionKind, RollbackScope, SnapshotDiffError, apply_rollback_plan,
    compute_snapshot_diff, plan_rollback,
};

fn build_lane(
    lane_id: &str,
    track_id: &str,
    param_group: &str,
    param_key: &str,
    points: &[(u64, f64, CurveShape)],
) -> Result<AutomationLaneSnapshot, SnapshotDiffError> {
    let mut lane =
        AutomationLaneSnapshot::new(lane_id, track_id, param_group, param_key, -60.0, 12.0)?;
    for &(tick, value, curve) in points {
        lane.insert_point(AutomationPointEntry::new(tick, value, curve))?;
    }
    Ok(lane)
}

fn build_sample_base() -> Result<AutomationSnapshot, SnapshotDiffError> {
    let mut snap = AutomationSnapshot::new("snap_base", 1, 48000)?;
    snap.insert_lane(build_lane(
        "lane_t1_gain",
        "track_1",
        "mixer",
        "gain_db",
        &[
            (0, -6.0, CurveShape::Linear),
            (480, -3.0, CurveShape::Step),
            (960, 0.0, CurveShape::Exponential { tension_milli: 250 }),
        ],
    )?)?;
    snap.insert_lane(build_lane(
        "lane_t1_cutoff",
        "track_1",
        "filter",
        "cutoff_hz_norm",
        &[(0, 0.5, CurveShape::SCurve), (960, 0.8, CurveShape::Linear)],
    )?)?;
    snap.insert_lane(build_lane(
        "lane_t2_gain",
        "track_2",
        "mixer",
        "gain_db",
        &[(0, -12.0, CurveShape::Linear)],
    )?)?;
    Ok(snap)
}

#[test]
fn fnv1a_hash_is_deterministic_and_normalizes_signed_zero() {
    let mut h1 = Fnv1a64::new();
    h1.write_str("lane_1");
    h1.write_f64_canonical(-0.0);
    h1.write_bool(true);
    h1.write_u32(48000);
    h1.write_i32(-120);

    let mut h2 = Fnv1a64::default();
    h2.write_str("lane_1");
    h2.write_f64_canonical(0.0);
    h2.write_bool(true);
    h2.write_u32(48000);
    h2.write_i32(-120);

    assert_eq!(h1.finish(), h2.finish());
    assert_ne!(h1.finish(), 0);
}

#[test]
fn diff_classifies_added_removed_modified_and_over_threshold() -> Result<(), SnapshotDiffError> {
    let base = build_sample_base()?;
    let mut target = base.clone();
    target.snapshot_id = "snap_target".to_owned();
    target.revision = 2;

    if let Some(lane) = target.lanes.get_mut("lane_t1_gain") {
        lane.points.remove(&480);
        lane.insert_point(AutomationPointEntry::new(0, -5.998, CurveShape::Linear))?;
        lane.insert_point(AutomationPointEntry::new(
            960,
            2.5,
            CurveShape::Exponential { tension_milli: 250 },
        ))?;
        lane.insert_point(AutomationPointEntry::new(1440, 1.0, CurveShape::Step))?;
    }

    target.lanes.remove("lane_t2_gain");
    target.insert_lane(build_lane(
        "lane_t3_pan",
        "track_3",
        "mixer",
        "pan",
        &[(0, 0.0, CurveShape::Linear)],
    )?)?;

    let config = DiffConfig::new(DEFAULT_CHANGE_THRESHOLD)?;
    let report = compute_snapshot_diff(&base, &target, &config)?;

    assert_eq!(report.summary.added_lanes, 1);
    assert_eq!(report.summary.removed_lanes, 1);
    assert_eq!(report.summary.over_threshold_lanes, 1);
    assert_eq!(report.summary.unchanged_lanes, 1);
    assert_eq!(report.summary.modified_lanes, 0);
    assert_eq!(report.summary.total_point_added, 2);
    assert_eq!(report.summary.total_point_removed, 2);
    assert_eq!(report.summary.total_point_modified, 1);
    assert_eq!(report.summary.total_point_over_threshold, 1);
    assert!(!report.lanes.contains_key("lane_t1_cutoff"));

    let gain_diff =
        report
            .lanes
            .get("lane_t1_gain")
            .ok_or(SnapshotDiffError::TargetLaneMissing {
                lane_id: "lane_t1_gain".to_owned(),
            })?;
    assert_eq!(gain_diff.kind, LaneChangeKind::OverThreshold);
    assert_eq!(gain_diff.over_threshold_count, 1);
    assert!((gain_diff.max_abs_delta - 2.5).abs() < 1e-9);
    assert_eq!(
        gain_diff.point_diffs.get(&0).map(|d| d.kind),
        Some(PointChangeKind::Modified)
    );
    assert_eq!(
        gain_diff.point_diffs.get(&480).map(|d| d.kind),
        Some(PointChangeKind::Removed)
    );
    assert_eq!(
        gain_diff.point_diffs.get(&960).map(|d| d.kind),
        Some(PointChangeKind::OverThreshold)
    );
    assert_eq!(
        gain_diff.point_diffs.get(&1440).map(|d| d.kind),
        Some(PointChangeKind::Added)
    );

    let report_repeat = compute_snapshot_diff(&base, &target, &config)?;
    assert_eq!(report.diff_fingerprint, report_repeat.diff_fingerprint);
    Ok(())
}

#[test]
fn diff_respects_include_unchanged_and_ignore_disabled() -> Result<(), SnapshotDiffError> {
    let mut base = build_sample_base()?;
    let mut target = base.clone();
    if let Some(lane) = base.lanes.get_mut("lane_t2_gain") {
        lane.enabled = false;
    }
    if let Some(lane) = target.lanes.get_mut("lane_t2_gain") {
        lane.enabled = false;
        lane.insert_point(AutomationPointEntry::new(0, -18.0, CurveShape::Linear))?;
    }

    let config = DiffConfig {
        value_threshold: 0.01,
        include_unchanged: true,
        ignore_disabled_lanes: true,
    };
    let report = compute_snapshot_diff(&base, &target, &config)?;
    assert!(!report.lanes.contains_key("lane_t2_gain"));
    assert_eq!(report.summary.unchanged_lanes, 2);
    assert_eq!(report.lanes.len(), 2);
    Ok(())
}

#[test]
fn scoped_rollback_by_track_and_param_group_works() -> Result<(), SnapshotDiffError> {
    let target = build_sample_base()?;
    let mut current = target.clone();
    current.snapshot_id = "snap_current".to_owned();
    current.revision = 5;

    if let Some(lane) = current.lanes.get_mut("lane_t1_gain") {
        lane.insert_point(AutomationPointEntry::new(0, 3.0, CurveShape::Linear))?;
    }
    if let Some(lane) = current.lanes.get_mut("lane_t1_cutoff") {
        lane.insert_point(AutomationPointEntry::new(0, 0.9, CurveShape::SCurve))?;
    }
    if let Some(lane) = current.lanes.get_mut("lane_t2_gain") {
        lane.insert_point(AutomationPointEntry::new(0, -24.0, CurveShape::Linear))?;
    }
    current.insert_lane(build_lane(
        "lane_t1_new",
        "track_1",
        "mixer",
        "send_1",
        &[(0, -6.0, CurveShape::Linear)],
    )?)?;

    let mut track_ids = BTreeSet::new();
    track_ids.insert("track_1".to_owned());
    let mut param_groups = BTreeSet::new();
    param_groups.insert("mixer".to_owned());
    let scope = RollbackScope::TracksAndParamGroups {
        track_ids,
        param_groups,
    };

    let plan = plan_rollback(
        &target,
        &current,
        None,
        &scope,
        ConflictPolicy::StrictAbort,
        Some(current.fingerprint()),
    )?;
    assert_eq!(plan.actions.len(), 2);
    assert_eq!(
        plan.actions.get("lane_t1_gain").map(|a| a.action),
        Some(RollbackActionKind::RestoreLane)
    );
    assert_eq!(
        plan.actions.get("lane_t1_new").map(|a| a.action),
        Some(RollbackActionKind::RemoveAddedLane)
    );

    let applied = apply_rollback_plan(&target, &current, &plan)?;
    assert_eq!(applied.fingerprint(), plan.predicted_result_fingerprint);
    assert_eq!(applied.revision, 6);
    assert!(!applied.lanes.contains_key("lane_t1_new"));
    assert_eq!(
        applied
            .lanes
            .get("lane_t1_gain")
            .and_then(|l| l.points.get(&0))
            .map(|p| p.value),
        Some(-6.0)
    );
    assert_eq!(
        applied
            .lanes
            .get("lane_t1_cutoff")
            .and_then(|l| l.points.get(&0))
            .map(|p| p.value),
        Some(0.9)
    );
    assert_eq!(
        applied
            .lanes
            .get("lane_t2_gain")
            .and_then(|l| l.points.get(&0))
            .map(|p| p.value),
        Some(-24.0)
    );
    Ok(())
}

#[test]
fn global_rollback_and_conflict_policies() -> Result<(), SnapshotDiffError> {
    let target = build_sample_base()?;
    let mut current = target.clone();
    current.snapshot_id = "snap_current".to_owned();
    if let Some(lane) = current.lanes.get_mut("lane_t1_gain") {
        lane.locked = true;
        lane.insert_point(AutomationPointEntry::new(0, 6.0, CurveShape::Linear))?;
    }
    if let Some(lane) = current.lanes.get_mut("lane_t2_gain") {
        lane.insert_point(AutomationPointEntry::new(0, -18.0, CurveShape::Linear))?;
    }

    let strict_err = plan_rollback(
        &target,
        &current,
        None,
        &RollbackScope::Global,
        ConflictPolicy::StrictAbort,
        None,
    );
    assert!(matches!(
        strict_err,
        Err(SnapshotDiffError::ConflictDetected { .. })
    ));

    let skip_plan = plan_rollback(
        &target,
        &current,
        None,
        &RollbackScope::Global,
        ConflictPolicy::SkipConflicted,
        None,
    )?;
    assert_eq!(skip_plan.skipped_conflicts.len(), 1);
    assert!(skip_plan.skipped_conflicts.contains_key("lane_t1_gain"));
    let skip_applied = apply_rollback_plan(&target, &current, &skip_plan)?;
    assert_eq!(
        skip_applied.fingerprint(),
        skip_plan.predicted_result_fingerprint
    );
    assert_eq!(
        skip_applied
            .lanes
            .get("lane_t1_gain")
            .and_then(|l| l.points.get(&0))
            .map(|p| p.value),
        Some(6.0)
    );
    assert_eq!(
        skip_applied
            .lanes
            .get("lane_t2_gain")
            .and_then(|l| l.points.get(&0))
            .map(|p| p.value),
        Some(-12.0)
    );

    let force_plan = plan_rollback(
        &target,
        &current,
        None,
        &RollbackScope::Global,
        ConflictPolicy::ForceOverride,
        None,
    )?;
    let force_applied = apply_rollback_plan(&target, &current, &force_plan)?;
    assert_eq!(force_applied.fingerprint(), target.fingerprint());
    Ok(())
}

#[test]
fn rollback_detects_concurrent_baseline_modification_and_fingerprint_mismatch()
-> Result<(), SnapshotDiffError> {
    let target = build_sample_base()?;
    let baseline = target.clone();
    let mut current = target.clone();
    if let Some(lane) = current.lanes.get_mut("lane_t2_gain") {
        lane.insert_point(AutomationPointEntry::new(0, -15.0, CurveShape::Linear))?;
    }

    let mismatch_err = plan_rollback(
        &target,
        &current,
        Some(&baseline),
        &RollbackScope::Global,
        ConflictPolicy::StrictAbort,
        Some(0xdead_beef),
    );
    assert!(matches!(
        mismatch_err,
        Err(SnapshotDiffError::BaseFingerprintMismatch { .. })
    ));

    let concurrent_err = plan_rollback(
        &target,
        &current,
        Some(&baseline),
        &RollbackScope::Global,
        ConflictPolicy::StrictAbort,
        Some(current.fingerprint()),
    );
    assert!(matches!(
        concurrent_err,
        Err(SnapshotDiffError::ConflictDetected { .. })
    ));
    Ok(())
}

#[test]
fn scope_filters_for_tracks_param_groups_and_lanes() -> Result<(), SnapshotDiffError> {
    let target = build_sample_base()?;
    let mut current = target.clone();
    if let Some(lane) = current.lanes.get_mut("lane_t1_gain") {
        lane.insert_point(AutomationPointEntry::new(0, -1.0, CurveShape::Linear))?;
    }
    if let Some(lane) = current.lanes.get_mut("lane_t1_cutoff") {
        lane.insert_point(AutomationPointEntry::new(0, 0.2, CurveShape::SCurve))?;
    }
    if let Some(lane) = current.lanes.get_mut("lane_t2_gain") {
        lane.insert_point(AutomationPointEntry::new(0, -2.0, CurveShape::Linear))?;
    }

    let mut tracks = BTreeSet::new();
    tracks.insert("track_2".to_owned());
    let track_plan = plan_rollback(
        &target,
        &current,
        None,
        &RollbackScope::Tracks { track_ids: tracks },
        ConflictPolicy::StrictAbort,
        None,
    )?;
    assert_eq!(track_plan.actions.len(), 1);
    assert!(track_plan.actions.contains_key("lane_t2_gain"));

    let mut groups = BTreeSet::new();
    groups.insert("filter".to_owned());
    let group_plan = plan_rollback(
        &target,
        &current,
        None,
        &RollbackScope::ParamGroups {
            param_groups: groups,
        },
        ConflictPolicy::StrictAbort,
        None,
    )?;
    assert_eq!(group_plan.actions.len(), 1);
    assert!(group_plan.actions.contains_key("lane_t1_cutoff"));

    let mut lane_ids = BTreeSet::new();
    lane_ids.insert("lane_t1_gain".to_owned());
    let lane_plan = plan_rollback(
        &target,
        &current,
        None,
        &RollbackScope::Lanes { lane_ids },
        ConflictPolicy::StrictAbort,
        None,
    )?;
    assert_eq!(lane_plan.actions.len(), 1);
    assert!(lane_plan.actions.contains_key("lane_t1_gain"));

    let empty_err = plan_rollback(
        &target,
        &current,
        None,
        &RollbackScope::Tracks {
            track_ids: BTreeSet::new(),
        },
        ConflictPolicy::StrictAbort,
        None,
    );
    assert!(matches!(
        empty_err,
        Err(SnapshotDiffError::EmptyRollbackScope)
    ));
    Ok(())
}

#[test]
fn validation_and_chinese_error_messages() {
    assert!(AutomationSnapshot::new("", 0, 48000).is_err());
    assert!(AutomationSnapshot::new("s", 0, 0).is_err());
    assert!(AutomationLaneSnapshot::new("", "t", "g", "k", 0.0, 1.0).is_err());
    assert!(AutomationLaneSnapshot::new("l", "", "g", "k", 0.0, 1.0).is_err());
    assert!(AutomationLaneSnapshot::new("l", "t", "", "k", 0.0, 1.0).is_err());
    assert!(AutomationLaneSnapshot::new("l", "t", "g", "", 0.0, 1.0).is_err());
    assert!(AutomationLaneSnapshot::new("l", "t", "g", "k", 2.0, 1.0).is_err());
    assert!(AutomationLaneSnapshot::new("l", "t", "g", "k", f64::NAN, 1.0).is_err());
    assert!(DiffConfig::new(-0.1).is_err());
    assert!(DiffConfig::new(f64::INFINITY).is_err());

    let mut lane = match AutomationLaneSnapshot::new("l", "t", "g", "k", 0.0, 1.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(!err.to_string().is_empty());
            return;
        }
    };
    assert!(matches!(
        lane.insert_point(AutomationPointEntry::new(0, 1.5, CurveShape::Linear)),
        Err(SnapshotDiffError::OutOfRangeValue { .. })
    ));
    assert!(matches!(
        lane.insert_point(AutomationPointEntry::new(0, f64::NAN, CurveShape::Linear)),
        Err(SnapshotDiffError::NonFiniteValue { .. })
    ));
    assert!(matches!(
        lane.insert_point(AutomationPointEntry::new(
            0,
            0.5,
            CurveShape::Exponential {
                tension_milli: 1500
            }
        )),
        Err(SnapshotDiffError::InvalidCurveTension { .. })
    ));

    let sample_errors = [
        SnapshotDiffError::EmptySnapshotId,
        SnapshotDiffError::EmptyLaneId,
        SnapshotDiffError::EmptyTrackId,
        SnapshotDiffError::EmptyParamGroup,
        SnapshotDiffError::EmptyParamKey,
        SnapshotDiffError::SnapshotLimitExceeded {
            count: 5000,
            max: 4096,
        },
        SnapshotDiffError::PointLimitExceeded {
            lane_id: "l".to_owned(),
            count: MAX_POINTS_PER_LANE + 1,
            max: MAX_POINTS_PER_LANE,
        },
        SnapshotDiffError::BaseFingerprintMismatch {
            expected: 1,
            actual: 2,
        },
        SnapshotDiffError::ConflictDetected {
            lane_id: "l".to_owned(),
            reason: "测试冲突".to_owned(),
        },
        SnapshotDiffError::TargetLaneMissing {
            lane_id: "l".to_owned(),
        },
        SnapshotDiffError::EmptyRollbackScope,
        SnapshotDiffError::InvalidSampleRate { sample_rate_hz: 0 },
    ];
    for err in sample_errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
