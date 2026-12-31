use super::{
    AutomationSnapshot, EnvelopeLane, EnvelopePoint, GlideShape, PunchRange, PunchState,
    PunchTargetKind, ReboundMode, SnapshotEntry, SnapshotPunchEngine, SnapshotPunchError,
};

fn build_sample_engine() -> Result<SnapshotPunchEngine, SnapshotPunchError> {
    let mut engine = SnapshotPunchEngine::new();
    let vol_lane = EnvelopeLane::new(
        "track_1_vol",
        PunchTargetKind::TrackVolume,
        vec![
            EnvelopePoint::new(0, 0.2)?,
            EnvelopePoint::new(500, 0.4)?,
            EnvelopePoint::new(1000, 0.8)?,
        ],
    )?;
    let pan_lane = EnvelopeLane::new(
        "track_1_pan",
        PunchTargetKind::TrackPan,
        vec![EnvelopePoint::new(0, 0.5)?, EnvelopePoint::new(1000, 0.5)?],
    )?;
    let send_lane = EnvelopeLane::new(
        "track_1_send",
        PunchTargetKind::SendLevel,
        vec![EnvelopePoint::new(0, 0.1)?],
    )?;
    let plugin_lane = EnvelopeLane::new(
        "track_1_plugin",
        PunchTargetKind::PluginParam,
        vec![EnvelopePoint::new(0, 0.6)?],
    )?;
    let macro_lane = EnvelopeLane::new(
        "track_1_macro",
        PunchTargetKind::MacroKnob,
        vec![EnvelopePoint::new(0, 0.9)?],
    )?;
    engine.register_lane(vol_lane)?;
    engine.register_lane(pan_lane)?;
    engine.register_lane(send_lane)?;
    engine.register_lane(plugin_lane)?;
    engine.register_lane(macro_lane)?;
    Ok(engine)
}

#[test]
fn test_capture_preview_commit_and_rollback() -> Result<(), SnapshotPunchError> {
    let mut engine = build_sample_engine()?;
    assert_eq!(engine.state(), PunchState::Idle);
    assert_eq!(engine.state().label(), "空闲");

    let snap = engine.capture_snapshot("snap_chorus", "副歌快照", 1000, None)?;
    assert_eq!(snap.enabled_count(), 5);
    assert!(engine.snapshot("snap_chorus").is_some());

    let range = PunchRange::new(
        200,
        800,
        100,
        100,
        GlideShape::SCurve,
        ReboundMode::ReturnToOriginal,
    )?;
    assert_eq!(range.span_frames(), 600);
    engine.begin_preview("snap_chorus", range)?;
    assert_eq!(engine.state(), PunchState::Previewing);
    assert_eq!(engine.state().label(), "预览中");

    let mid_preview = engine.evaluate_preview("track_1_vol", 500)?;
    assert!((mid_preview - 0.8).abs() < 1e-9);
    let outside_preview = engine.evaluate_preview("track_1_vol", 100)?;
    assert!((outside_preview - 0.24).abs() < 1e-9);

    engine.arm_punch()?;
    assert_eq!(engine.state(), PunchState::Armed);
    assert_eq!(engine.state().label(), "就绪待写");

    let record = engine.commit_punch()?;
    assert_eq!(engine.state(), PunchState::Committed);
    assert_eq!(engine.state().label(), "已提交");
    assert_eq!(engine.history().len(), 1);
    assert_ne!(record.checksum, 0);
    let vol_item = record
        .items
        .get("track_1_vol")
        .ok_or(SnapshotPunchError::LaneNotFound {
            lane_id: "track_1_vol".to_owned(),
        })?;
    assert_eq!(vol_item.touched_frame_count, 600);
    assert!(vol_item.delta_peak > 0.3);

    let after_commit = engine
        .lane("track_1_vol")
        .ok_or(SnapshotPunchError::LaneNotFound {
            lane_id: "track_1_vol".to_owned(),
        })?;
    assert!((after_commit.evaluate_at(500) - 0.8).abs() < 1e-9);
    assert!((after_commit.evaluate_at(0) - 0.2).abs() < 1e-9);
    assert!((after_commit.evaluate_at(1000) - 0.8).abs() < 1e-9);
    assert!(after_commit.point_count() >= 4);
    assert!(!after_commit.slice_range(200, 800).is_empty());

    let rolled = engine.rollback_last()?;
    assert_eq!(rolled.commit_id, record.commit_id);
    assert_eq!(engine.state(), PunchState::RolledBack);
    assert_eq!(engine.state().label(), "已回滚");
    let restored = engine
        .lane("track_1_vol")
        .ok_or(SnapshotPunchError::LaneNotFound {
            lane_id: "track_1_vol".to_owned(),
        })?;
    assert!((restored.evaluate_at(500) - 0.4).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_hold_and_blend_return_modes() -> Result<(), SnapshotPunchError> {
    let mut engine = build_sample_engine()?;
    let selected = vec!["track_1_vol".to_owned()];
    engine.capture_snapshot("snap_hold", "保持快照", 1000, Some(&selected))?;

    let hold_range = PunchRange::new(
        200,
        600,
        50,
        50,
        GlideShape::EqualPower,
        ReboundMode::HoldAfterPunch,
    )?;
    assert!((hold_range.weight_at(700) - 1.0).abs() < 1e-9);
    assert!(hold_range.weight_at(225) > 0.5);
    assert!((hold_range.weight_at(580) - 1.0).abs() < 1e-9);

    engine.begin_preview("snap_hold", hold_range)?;
    engine.commit_punch()?;
    let held_lane = engine
        .lane("track_1_vol")
        .ok_or(SnapshotPunchError::LaneNotFound {
            lane_id: "track_1_vol".to_owned(),
        })?;
    assert!((held_lane.evaluate_at(900) - 0.8).abs() < 1e-9);

    let blend_range = PunchRange::new(
        200,
        600,
        0,
        100,
        GlideShape::Linear,
        ReboundMode::BlendReturn,
    )?;
    assert!((blend_range.weight_at(550) - 0.5).abs() < 1e-9);
    assert!((blend_range.weight_at(650) - 0.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_snapshot_entry_toggle_and_cancel() -> Result<(), SnapshotPunchError> {
    let mut engine = build_sample_engine()?;
    let entry = SnapshotEntry::new("track_1_vol", PunchTargetKind::TrackVolume, 0.95, true)?;
    let mut snap = AutomationSnapshot::new("snap_manual", "手动快照", 300, vec![entry])?;
    snap.set_entry_enabled("track_1_vol", false)?;
    assert_eq!(snap.enabled_count(), 0);
    assert_eq!(snap.entries().len(), 1);
    engine.register_snapshot(snap)?;

    let range = PunchRange::new(
        100,
        400,
        0,
        0,
        GlideShape::Linear,
        ReboundMode::ReturnToOriginal,
    )?;
    engine.begin_preview("snap_manual", range)?;
    let untouched = engine.evaluate_preview("track_1_vol", 250)?;
    assert!((untouched - 0.3).abs() < 1e-9);
    engine.cancel_preview()?;
    assert_eq!(engine.state(), PunchState::Idle);
    Ok(())
}

#[test]
fn test_validation_and_chinese_errors() {
    let empty_id = EnvelopeLane::new("   ", PunchTargetKind::TrackVolume, vec![]);
    assert!(matches!(
        empty_id,
        Err(SnapshotPunchError::EmptyIdentifier { .. })
    ));
    if let Err(err) = empty_id {
        assert!(err.to_string().contains("不能为空"));
    }

    let non_finite = EnvelopePoint::new(10, f64::NAN);
    assert!(matches!(
        non_finite,
        Err(SnapshotPunchError::NonFiniteValue { .. })
    ));
    if let Err(err) = non_finite {
        assert!(err.to_string().contains("有限值"));
    }

    let out_of_range = EnvelopePoint::new(10, 1.5);
    assert!(matches!(
        out_of_range,
        Err(SnapshotPunchError::ValueOutOfRange { .. })
    ));
    if let Err(err) = out_of_range {
        assert!(err.to_string().contains("超出允许范围"));
    }

    let bad_range = PunchRange::new(
        500,
        500,
        0,
        0,
        GlideShape::Linear,
        ReboundMode::ReturnToOriginal,
    );
    assert!(matches!(
        bad_range,
        Err(SnapshotPunchError::InvalidRange { .. })
    ));

    let ramp_too_long = PunchRange::new(
        100,
        200,
        60,
        60,
        GlideShape::Linear,
        ReboundMode::ReturnToOriginal,
    );
    assert!(matches!(
        ramp_too_long,
        Err(SnapshotPunchError::RampTooLong { .. })
    ));

    let bad_order = EnvelopeLane::new(
        "bad_lane",
        PunchTargetKind::TrackVolume,
        vec![
            EnvelopePoint {
                frame: 100,
                value: 0.2,
            },
            EnvelopePoint {
                frame: 100,
                value: 0.3,
            },
        ],
    );
    assert!(matches!(
        bad_order,
        Err(SnapshotPunchError::InvalidPointsOrder)
    ));

    let empty_snap = AutomationSnapshot::new("s1", "空快照", 0, vec![]);
    assert!(matches!(
        empty_snap,
        Err(SnapshotPunchError::EmptySnapshotEntries)
    ));

    let mut engine = SnapshotPunchEngine::new();
    assert!(matches!(
        engine.commit_punch(),
        Err(SnapshotPunchError::NoActiveSession)
    ));
    assert!(matches!(
        engine.arm_punch(),
        Err(SnapshotPunchError::InvalidStateTransition { .. })
    ));
    assert!(matches!(
        engine.cancel_preview(),
        Err(SnapshotPunchError::InvalidStateTransition { .. })
    ));
    assert!(matches!(
        engine.begin_preview(
            "missing",
            PunchRange {
                start_frame: 0,
                end_frame: 10,
                pre_ramp_frames: 0,
                post_ramp_frames: 0,
                glide_shape: GlideShape::Linear,
                rebound_mode: ReboundMode::ReturnToOriginal,
            }
        ),
        Err(SnapshotPunchError::SnapshotNotFound { .. })
    ));
    assert!(matches!(
        engine.evaluate_preview("missing_lane", 0),
        Err(SnapshotPunchError::LaneNotFound { .. })
    ));
}

#[test]
fn test_duplicate_snapshot_rejected() -> Result<(), SnapshotPunchError> {
    let mut engine = build_sample_engine()?;
    engine.capture_snapshot("dup_id", "首个快照", 0, None)?;
    let dup = engine.capture_snapshot("dup_id", "重复快照", 100, None);
    assert!(matches!(
        dup,
        Err(SnapshotPunchError::DuplicateSnapshotId { .. })
    ));
    if let Err(err) = dup {
        assert!(err.to_string().contains("已存在"));
    }
    Ok(())
}

#[test]
fn test_default_engine_and_empty_lane_eval() -> Result<(), SnapshotPunchError> {
    let engine = SnapshotPunchEngine::default();
    assert_eq!(engine.state(), PunchState::Idle);
    let empty_lane = EnvelopeLane::new("empty", PunchTargetKind::TrackVolume, vec![])?;
    assert!((empty_lane.evaluate_at(42) - 0.0).abs() < 1e-9);
    assert!(empty_lane.points().is_empty());
    Ok(())
}
