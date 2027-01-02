use super::{
    AutoReturnConfig, AutomationWriteEngine, AutomationWriteMode, ConflictResolution, LaneError,
    RampCurve, WriteDowngradeTarget,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn test_touch_auto_return_ramp_smoothly_returns() -> Result<(), LaneError> {
    let mut engine = AutomationWriteEngine::new(10_000.0, ConflictResolution::RejectConflict)?;
    engine.register_lane(1, 0.2, AutomationWriteMode::Touch)?;
    engine.seed_envelope_point(1, 0.0, 0.2)?;
    engine.seed_envelope_point(1, 2_000.0, 0.2)?;
    let cfg = AutoReturnConfig::new(400.0, RampCurve::Linear)?;
    engine.set_auto_return(1, cfg)?;

    engine.start_playback(100.0)?;
    engine.begin_write(1, 10, 1, 0.8)?;
    engine.advance_playhead(500.0)?;
    engine.update_write(1, 10, 0.8)?;

    let released = engine.release_fader(1, 10)?;
    assert!(released.is_some());
    if let Some(ramp) = released {
        assert!(approx_eq(ramp.start_value, 0.8, 1e-6));
        assert!(approx_eq(ramp.target_value, 0.2, 1e-6));
        assert!(approx_eq(ramp.sample_at(700.0), 0.5, 1e-6));
        assert!(approx_eq(ramp.sample_at(900.0), 0.2, 1e-6));
    }

    engine.advance_playhead(700.0)?;
    assert!(approx_eq(engine.evaluate_lane(1, 700.0)?, 0.5, 1e-6));

    engine.advance_playhead(900.0)?;
    assert!(approx_eq(engine.evaluate_lane(1, 900.0)?, 0.2, 1e-6));
    assert!(engine.lane(1)?.touch_return.is_none());
    Ok(())
}

#[test]
fn test_latch_hold_and_punch_to_end() -> Result<(), LaneError> {
    let mut engine = AutomationWriteEngine::new(5_000.0, ConflictResolution::RejectConflict)?;
    engine.register_lane(2, 0.3, AutomationWriteMode::Latch)?;
    engine.seed_envelope_point(2, 0.0, 0.3)?;
    engine.seed_envelope_point(2, 2_000.0, 0.1)?;
    engine.seed_envelope_point(2, 5_000.0, 0.9)?;

    engine.start_playback(500.0)?;
    engine.begin_write(2, 20, 1, 0.75)?;
    let released = engine.release_fader(2, 20)?;
    assert!(released.is_none());

    engine.advance_playhead(1_500.0)?;
    assert!(approx_eq(engine.evaluate_lane(2, 1_500.0)?, 0.75, 1e-6));

    let _removed = engine.punch_to_end(2)?;
    assert!(approx_eq(engine.evaluate_lane(2, 5_000.0)?, 0.75, 1e-6));
    Ok(())
}

#[test]
fn test_write_downgrades_after_stop_to_touch_or_latch() -> Result<(), LaneError> {
    let mut engine = AutomationWriteEngine::new(5_000.0, ConflictResolution::RejectConflict)?;
    engine.register_lane(3, 0.5, AutomationWriteMode::Write)?;
    engine.register_lane(4, 0.5, AutomationWriteMode::Write)?;
    engine.set_write_downgrade_target(3, WriteDowngradeTarget::Touch)?;
    engine.set_write_downgrade_target(4, WriteDowngradeTarget::Latch)?;

    engine.start_playback(0.0)?;
    let downgraded = engine.stop_playback();
    assert_eq!(
        downgraded,
        vec![
            (3, AutomationWriteMode::Touch),
            (4, AutomationWriteMode::Latch)
        ]
    );
    Ok(())
}

#[test]
fn test_trim_delta_overlay_and_clamping() -> Result<(), LaneError> {
    let mut engine = AutomationWriteEngine::new(4_000.0, ConflictResolution::RejectConflict)?;
    engine.register_lane(5, 0.4, AutomationWriteMode::Trim)?;
    engine.seed_envelope_point(5, 0.0, 0.4)?;
    engine.seed_envelope_point(5, 1_000.0, 0.9)?;
    engine.seed_envelope_point(5, 2_000.0, 0.2)?;

    engine.apply_trim_delta(5, 0.0, 1_500.0, 0.2)?;
    assert!(approx_eq(engine.evaluate_lane(5, 0.0)?, 0.6, 1e-6));
    assert!(approx_eq(engine.evaluate_lane(5, 1_000.0)?, 1.0, 1e-6));
    assert!(approx_eq(engine.evaluate_lane(5, 2_000.0)?, 0.2, 1e-6));
    Ok(())
}

#[test]
fn test_preview_sandbox_stage_punch_and_discard() -> Result<(), LaneError> {
    let mut engine = AutomationWriteEngine::new(4_000.0, ConflictResolution::RejectConflict)?;
    engine.register_lane(6, 0.5, AutomationWriteMode::Preview)?;
    engine.seed_envelope_point(6, 0.0, 0.5)?;
    engine.seed_envelope_point(6, 1_000.0, 0.5)?;

    engine.stage_preview_point(6, 500.0, 0.85)?;
    engine.stage_preview_delta(6, 0.0, 1_000.0, 0.1)?;
    assert!(approx_eq(engine.evaluate_lane(6, 500.0)?, 0.5, 1e-6));

    let applied = engine.punch_preview(6)?;
    assert_eq!(applied, 2);
    assert!(approx_eq(engine.evaluate_lane(6, 500.0)?, 0.85, 1e-6));
    assert!(approx_eq(engine.evaluate_lane(6, 0.0)?, 0.6, 1e-6));

    assert_eq!(
        engine.punch_preview(6),
        Err(LaneError::PreviewBufferEmpty { lane_id: 6 })
    );

    engine.stage_preview_point(6, 800.0, 0.1)?;
    assert!(engine.discard_preview(6)?);
    assert_eq!(engine.preview_sandbox().staged_point_count(6), 0);
    Ok(())
}

#[test]
fn test_concurrent_write_conflict_policies() -> Result<(), LaneError> {
    let mut reject_engine =
        AutomationWriteEngine::new(4_000.0, ConflictResolution::RejectConflict)?;
    reject_engine.register_lane(7, 0.5, AutomationWriteMode::Touch)?;
    reject_engine.start_playback(100.0)?;
    reject_engine.begin_write(7, 1, 5, 0.6)?;
    assert_eq!(
        reject_engine.begin_write(7, 2, 10, 0.9),
        Err(LaneError::ConcurrentWriteConflict {
            lane_id: 7,
            existing_writer_id: 1,
            incoming_writer_id: 2,
        })
    );
    assert_eq!(reject_engine.conflict_records().len(), 1);
    assert!(!reject_engine.conflict_records()[0].incoming_accepted);

    let mut prio_engine =
        AutomationWriteEngine::new(4_000.0, ConflictResolution::HigherPriorityWins)?;
    prio_engine.register_lane(7, 0.5, AutomationWriteMode::Touch)?;
    prio_engine.start_playback(100.0)?;
    prio_engine.begin_write(7, 1, 5, 0.6)?;
    prio_engine.begin_write(7, 2, 10, 0.9)?;
    assert_eq!(prio_engine.conflict_records().len(), 1);
    assert!(prio_engine.conflict_records()[0].incoming_accepted);
    assert!(approx_eq(prio_engine.evaluate_lane(7, 100.0)?, 0.9, 1e-6));
    Ok(())
}

#[test]
fn test_read_only_and_chinese_error_messages() -> Result<(), LaneError> {
    let mut engine = AutomationWriteEngine::new(4_000.0, ConflictResolution::LatestWriterWins)?;
    engine.register_lane(8, 0.5, AutomationWriteMode::Read)?;
    engine.start_playback(0.0)?;
    let err = engine.begin_write(8, 1, 1, 0.2);
    assert_eq!(err, Err(LaneError::ReadOnlyMode { lane_id: 8 }));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("读取模式"));
        assert!(msg.contains("禁止写入"));
    }
    assert!(!engine.armed_lane_ids().contains(&8));
    Ok(())
}
