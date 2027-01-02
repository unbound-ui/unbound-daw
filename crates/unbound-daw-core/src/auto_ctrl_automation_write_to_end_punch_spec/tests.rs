use std::error::Error;

use super::{
    AutomationWriteToEndEngine, CurveKind, PunchBoundaryPolicy, WriteToEndError, WriteToTarget,
};

fn setup_engine() -> Result<AutomationWriteToEndEngine, Box<dyn Error>> {
    let mut engine = AutomationWriteToEndEngine::new(PunchBoundaryPolicy::default())?;
    engine.register_lane("trk_1_vol", "音量", 0.7)?;
    engine.insert_point("trk_1_vol", 0, 0.2, CurveKind::Linear)?;
    engine.insert_point("trk_1_vol", 1000, 0.6, CurveKind::Linear)?;
    engine.insert_point("trk_1_vol", 1500, 0.8, CurveKind::Linear)?;
    engine.insert_point("trk_1_vol", 2000, 0.4, CurveKind::Linear)?;
    engine.insert_point("trk_1_vol", 3000, 0.9, CurveKind::Linear)?;
    Ok(engine)
}

#[test]
fn write_to_selection_inserts_boundary_anchors_and_preserves_outside() -> Result<(), Box<dyn Error>>
{
    let mut engine = setup_engine()?;
    let target = WriteToTarget::Selection {
        start_tick: 1000,
        end_tick: 2000,
    };
    engine.begin_preview(target, 1000)?;
    engine.set_preview_value("trk_1_vol", 0.25)?;
    let report = engine.commit_preview_write("选区压缩预览写入", 2000)?;

    assert_eq!(report.total_removed, 3);
    assert_eq!(report.total_inserted, 4);
    assert!(engine.verify_outside_unchanged(report.snapshot_id, 1)?);

    let lane = engine.lane("trk_1_vol").ok_or("测试中应能读取已注册通道")?;
    assert_eq!(lane.points.get(&0).map(|p| p.value), Some(0.2));
    assert_eq!(lane.points.get(&3000).map(|p| p.value), Some(0.9));
    assert_eq!(lane.points.get(&1000).map(|p| p.value), Some(0.25));
    assert_eq!(lane.points.get(&2000).map(|p| p.value), Some(0.25));
    assert!(lane.points.contains_key(&999));
    assert!(lane.points.contains_key(&2001));
    assert!(!lane.points.contains_key(&1500));
    Ok(())
}

#[test]
fn write_to_end_skips_post_anchor_when_no_points_after_end() -> Result<(), Box<dyn Error>> {
    let mut engine = setup_engine()?;
    let target = WriteToTarget::ToEnd {
        start_tick: 1200,
        session_end_tick: 4000,
    };
    engine.begin_preview(target, 1200)?;
    engine.set_preview_value("trk_1_vol", 0.5)?;
    let report = engine.commit_preview_write("写入至工程结尾", 4000)?;

    assert_eq!(report.total_removed, 3);
    assert_eq!(report.total_inserted, 3);
    assert!(engine.verify_outside_unchanged(report.snapshot_id, 1)?);

    let lane = engine.lane("trk_1_vol").ok_or("测试中应能读取已注册通道")?;
    assert!(lane.points.contains_key(&1199));
    assert_eq!(lane.points.get(&1200).map(|p| p.value), Some(0.5));
    assert_eq!(lane.points.get(&4000).map(|p| p.value), Some(0.5));
    assert!(!lane.points.contains_key(&4001));
    Ok(())
}

#[test]
fn rollback_restores_exact_fingerprint_and_points() -> Result<(), Box<dyn Error>> {
    let mut engine = setup_engine()?;
    let fp_before = engine.canonical_fingerprint();

    engine.begin_preview(
        WriteToTarget::Selection {
            start_tick: 500,
            end_tick: 2500,
        },
        500,
    )?;
    engine.set_preview_value("trk_1_vol", 0.1)?;
    let report = engine.commit_preview_write("待回退写入", 2500)?;
    assert_ne!(engine.canonical_fingerprint(), fp_before);

    let rollback = engine.rollback_to_snapshot(report.snapshot_id)?;
    assert_eq!(rollback.restored_lane_count, 1);
    assert_eq!(rollback.restored_point_count, 5);
    assert_eq!(rollback.fingerprint, fp_before);
    assert_eq!(engine.canonical_fingerprint(), fp_before);
    Ok(())
}

#[test]
fn locked_lane_and_invalid_range_return_chinese_errors() -> Result<(), Box<dyn Error>> {
    let mut engine = setup_engine()?;
    let err_range = engine.begin_preview(
        WriteToTarget::Selection {
            start_tick: 2000,
            end_tick: 2000,
        },
        0,
    );
    assert!(matches!(err_range, Err(WriteToEndError::InvalidRange(_))));
    if let Err(err) = err_range {
        assert!(err.to_string().contains("起始刻"));
    }

    engine.set_lane_locked("trk_1_vol", true)?;
    engine.begin_preview(WriteToTarget::FromStartToPlayhead { end_tick: 1500 }, 1500)?;
    let err_locked = engine.set_preview_value("trk_1_vol", 0.3);
    assert!(matches!(err_locked, Err(WriteToEndError::LaneLocked(_))));
    if let Err(err) = err_locked {
        assert!(err.to_string().contains("已锁定"));
    }
    Ok(())
}

#[test]
fn snapshot_history_is_bounded_and_evicts_oldest() -> Result<(), Box<dyn Error>> {
    let policy = PunchBoundaryPolicy {
        max_snapshot_history: 2,
        ..PunchBoundaryPolicy::default()
    };
    let mut engine = AutomationWriteToEndEngine::new(policy)?;
    engine.register_lane("bus_pan", "声像", 0.5)?;
    engine.insert_point("bus_pan", 0, 0.5, CurveKind::Linear)?;
    engine.insert_point("bus_pan", 1000, 0.5, CurveKind::Linear)?;

    let mut ids = Vec::new();
    for step in 0..3u64 {
        engine.begin_preview(
            WriteToTarget::Selection {
                start_tick: 100 + step * 10,
                end_tick: 500 + step * 10,
            },
            100,
        )?;
        engine.set_preview_value("bus_pan", 0.2 + step as f64 * 0.1)?;
        let report = engine.commit_preview_write("循环快照测试", 500)?;
        ids.push(report.snapshot_id);
    }

    assert_eq!(engine.snapshot_count(), 2);
    assert!(engine.snapshot(ids[0]).is_none());
    assert!(engine.snapshot(ids[1]).is_some());
    assert!(engine.snapshot(ids[2]).is_some());
    assert_eq!(engine.latest_snapshot_id(), Some(ids[2]));
    Ok(())
}

#[test]
fn preview_lifecycle_and_value_validation() -> Result<(), Box<dyn Error>> {
    let mut engine = setup_engine()?;
    assert!(matches!(
        engine.commit_preview_write("无预览提交", 100),
        Err(WriteToEndError::PreviewNotActive)
    ));
    engine.begin_preview(
        WriteToTarget::Selection {
            start_tick: 100,
            end_tick: 200,
        },
        100,
    )?;
    assert!(matches!(
        engine.begin_preview(WriteToTarget::FromStartToPlayhead { end_tick: 300 }, 100),
        Err(WriteToEndError::PreviewAlreadyActive)
    ));
    assert!(matches!(
        engine.commit_preview_write("空捕获提交", 200),
        Err(WriteToEndError::EmptyPreviewCapture)
    ));
    assert!(matches!(
        engine.set_preview_value("trk_1_vol", f64::NAN),
        Err(WriteToEndError::InvalidValue(_))
    ));
    assert!(matches!(
        engine.set_preview_value("trk_1_vol", 1.5),
        Err(WriteToEndError::InvalidValue(_))
    ));
    engine.cancel_preview()?;
    assert!(engine.preview().is_none());
    Ok(())
}

#[test]
fn policy_validation_rejects_invalid_bounds() {
    let invalid_range = PunchBoundaryPolicy {
        min_normalized_value: 1.0,
        max_normalized_value: 0.5,
        ..PunchBoundaryPolicy::default()
    };
    assert!(matches!(
        AutomationWriteToEndEngine::new(invalid_range),
        Err(WriteToEndError::InvalidPolicy(_))
    ));

    let zero_history = PunchBoundaryPolicy {
        max_snapshot_history: 0,
        ..PunchBoundaryPolicy::default()
    };
    assert!(matches!(
        AutomationWriteToEndEngine::new(zero_history),
        Err(WriteToEndError::InvalidPolicy(_))
    ));
}
