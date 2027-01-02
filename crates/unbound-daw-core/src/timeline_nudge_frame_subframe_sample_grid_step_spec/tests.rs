use super::{
    BoundaryClampMode, ClampReason, NudgeDirection, NudgeError, NudgeItem, NudgeLockPolicy,
    NudgeOperation, NudgeRemainderAccumulator, NudgeSession, NudgeTargetKind, NudgeUnit,
    TimecodeFrameRate, TimelineNudgeConfig, snap_nudge_to_grid,
};
use std::collections::BTreeSet;

fn make_clip(id: &str, start: u64, len: u64, src_off: u64, src_total: Option<u64>) -> NudgeItem {
    NudgeItem {
        id: id.to_string(),
        kind: NudgeTargetKind::Clip,
        track_id: "track-1".to_string(),
        start_sample: start,
        length_samples: len,
        sync_offset_samples: 0,
        source_offset_samples: src_off,
        source_total_samples: src_total,
        min_length_samples: 100,
        locked: false,
    }
}

#[test]
fn test_frame_and_subframe_zero_drift_accumulation() -> Result<(), NudgeError> {
    let mut cfg = TimelineNudgeConfig::default_48k_30fps();
    cfg.frame_rate = TimecodeFrameRate::Fps2997Drop;
    cfg.subframes_per_frame = 100;

    let mut acc = NudgeRemainderAccumulator::new();
    let mut total_delta: i128 = 0;
    for _ in 0..300 {
        total_delta += acc.accumulate_step(
            NudgeUnit::Frames { count: 1 },
            NudgeDirection::Right,
            1,
            &cfg,
        )?;
    }
    assert_eq!(total_delta, 480_480);
    assert_eq!(acc.numerator(), 0);

    for _ in 0..100 {
        total_delta += acc.accumulate_step(
            NudgeUnit::Subframes { count: 1 },
            NudgeDirection::Left,
            1,
            &cfg,
        )?;
    }
    assert_eq!(total_delta, 478_878);
    assert_eq!(
        acc.numerator().unsigned_abs() * 2 <= acc.denominator(),
        true
    );
    Ok(())
}

#[test]
fn test_musical_note_and_tick_resolution() -> Result<(), NudgeError> {
    let cfg = TimelineNudgeConfig::default_48k_30fps();
    let q_samples = NudgeUnit::MusicalNoteValue {
        numerator: 1,
        denominator: 4,
    }
    .resolve_step_samples_rounded(&cfg, 1)?;
    assert_eq!(q_samples, 24_000);

    let tick_samples =
        NudgeUnit::MusicalTicks { ticks: 480 }.resolve_step_samples_rounded(&cfg, 1)?;
    assert_eq!(tick_samples, 12_000);

    let ms_unit = NudgeUnit::milliseconds(25)?;
    assert_eq!(ms_unit.resolve_step_samples_rounded(&cfg, 2)?, 2_400);
    Ok(())
}

#[test]
fn test_rigid_selection_clamp_preserves_spacing() -> Result<(), NudgeError> {
    let mut cfg = TimelineNudgeConfig::default_48k_30fps();
    cfg.timeline_min_sample = 0;
    cfg.timeline_max_sample = 10_000;
    let mut session = NudgeSession::new(cfg)?;
    session.insert_item(make_clip("c1", 500, 1_000, 0, None))?;
    session.insert_item(make_clip("c2", 2_500, 1_000, 0, None))?;

    let mut sel = BTreeSet::new();
    sel.insert("c1".to_string());
    sel.insert("c2".to_string());

    let (report, snap) = session.nudge_selection(
        &sel,
        NudgeUnit::Samples { count: 800 },
        NudgeDirection::Left,
        1,
        NudgeOperation::MovePosition,
        BoundaryClampMode::ClampSelectionRigid,
        NudgeLockPolicy::RejectIfAnyLocked,
    )?;

    assert_eq!(report.requested_delta_samples, -800);
    assert_eq!(report.effective_delta_samples, -500);
    assert_eq!(session.items.get("c1").map(|v| v.start_sample), Some(0));
    assert_eq!(session.items.get("c2").map(|v| v.start_sample), Some(2_000));
    assert!(report.clamped_ids.contains("c1"));
    assert_eq!(
        report
            .outcomes
            .get("c1")
            .map(|o| o.clamp_reasons.contains(&ClampReason::TimelineMin)),
        Some(true)
    );

    session.undo_nudge(&snap);
    assert_eq!(session.items.get("c1").map(|v| v.start_sample), Some(500));
    assert_eq!(session.items.get("c2").map(|v| v.start_sample), Some(2_500));

    session.redo_nudge(&snap);
    assert_eq!(session.items.get("c1").map(|v| v.start_sample), Some(0));
    assert_eq!(session.items.get("c2").map(|v| v.start_sample), Some(2_000));
    Ok(())
}

#[test]
fn test_individual_clamp_and_reject_mode() -> Result<(), NudgeError> {
    let mut cfg = TimelineNudgeConfig::default_48k_30fps();
    cfg.timeline_max_sample = 5_000;
    let mut session = NudgeSession::new(cfg)?;
    session.insert_item(make_clip("c1", 3_800, 1_000, 0, None))?;
    session.insert_item(make_clip("c2", 1_000, 1_000, 0, None))?;

    let mut sel = BTreeSet::new();
    sel.insert("c1".to_string());
    sel.insert("c2".to_string());

    let reject_err = session.nudge_selection(
        &sel,
        NudgeUnit::Samples { count: 500 },
        NudgeDirection::Right,
        1,
        NudgeOperation::MovePosition,
        BoundaryClampMode::RejectOutOfBounds,
        NudgeLockPolicy::RejectIfAnyLocked,
    );
    assert!(matches!(reject_err, Err(NudgeError::OutOfBounds { .. })));

    let (report, _) = session.nudge_selection(
        &sel,
        NudgeUnit::Samples { count: 500 },
        NudgeDirection::Right,
        1,
        NudgeOperation::MovePosition,
        BoundaryClampMode::ClampIndividual,
        NudgeLockPolicy::RejectIfAnyLocked,
    )?;
    assert_eq!(session.items.get("c1").map(|v| v.start_sample), Some(4_000));
    assert_eq!(session.items.get("c2").map(|v| v.start_sample), Some(1_500));
    assert!(report.clamped_ids.contains("c1"));
    assert!(!report.clamped_ids.contains("c2"));
    Ok(())
}

#[test]
fn test_content_slip_and_trim_bounds() -> Result<(), NudgeError> {
    let cfg = TimelineNudgeConfig::default_48k_30fps();
    let mut session = NudgeSession::new(cfg)?;
    session.insert_item(make_clip("c1", 1_000, 500, 200, Some(1_000)))?;

    let mut sel = BTreeSet::new();
    sel.insert("c1".to_string());

    let (slip_report, _) = session.nudge_selection(
        &sel,
        NudgeUnit::Samples { count: 400 },
        NudgeDirection::Right,
        1,
        NudgeOperation::NudgeContent,
        BoundaryClampMode::ClampIndividual,
        NudgeLockPolicy::RejectIfAnyLocked,
    )?;
    assert_eq!(
        session.items.get("c1").map(|v| v.source_offset_samples),
        Some(500)
    );
    assert!(slip_report.clamped_ids.contains("c1"));

    let (trim_report, _) = session.nudge_selection(
        &sel,
        NudgeUnit::Samples { count: 600 },
        NudgeDirection::Left,
        1,
        NudgeOperation::TrimStart,
        BoundaryClampMode::ClampIndividual,
        NudgeLockPolicy::RejectIfAnyLocked,
    )?;
    assert_eq!(session.items.get("c1").map(|v| v.start_sample), Some(500));
    assert_eq!(
        session.items.get("c1").map(|v| v.length_samples),
        Some(1_000)
    );
    assert_eq!(
        session.items.get("c1").map(|v| v.source_offset_samples),
        Some(0)
    );
    assert_eq!(
        trim_report
            .outcomes
            .get("c1")
            .map(|o| o.clamp_reasons.contains(&ClampReason::SourceStart)),
        Some(true)
    );

    let (end_report, _) = session.nudge_selection(
        &sel,
        NudgeUnit::Samples { count: 950 },
        NudgeDirection::Left,
        1,
        NudgeOperation::TrimEnd,
        BoundaryClampMode::ClampIndividual,
        NudgeLockPolicy::RejectIfAnyLocked,
    )?;
    assert_eq!(session.items.get("c1").map(|v| v.length_samples), Some(100));
    assert_eq!(
        end_report
            .outcomes
            .get("c1")
            .map(|o| o.clamp_reasons.contains(&ClampReason::MinLength)),
        Some(true)
    );
    Ok(())
}

#[test]
fn test_lock_policy_and_grid_snap_nudge() -> Result<(), NudgeError> {
    let cfg = TimelineNudgeConfig::default_48k_30fps();
    let mut session = NudgeSession::new(cfg)?;
    let mut locked_clip = make_clip("locked", 2_000, 1_000, 0, None);
    locked_clip.locked = true;
    session.insert_item(locked_clip)?;
    session.insert_item(make_clip("free", 1_300, 1_000, 0, None))?;

    let mut sel = BTreeSet::new();
    sel.insert("locked".to_string());
    sel.insert("free".to_string());

    let blocked = session.nudge_selection(
        &sel,
        NudgeUnit::Samples { count: 200 },
        NudgeDirection::Right,
        1,
        NudgeOperation::MovePosition,
        BoundaryClampMode::ClampIndividual,
        NudgeLockPolicy::RejectIfAnyLocked,
    );
    assert!(matches!(blocked, Err(NudgeError::LockedItemBlocked(_))));

    let (report, _) = session.nudge_selection(
        &sel,
        NudgeUnit::Samples { count: 200 },
        NudgeDirection::Right,
        1,
        NudgeOperation::MovePosition,
        BoundaryClampMode::ClampIndividual,
        NudgeLockPolicy::SkipLockedItems,
    )?;
    assert!(report.skipped_locked_ids.contains("locked"));
    assert_eq!(
        session.items.get("locked").map(|v| v.start_sample),
        Some(2_000)
    );
    assert_eq!(
        session.items.get("free").map(|v| v.start_sample),
        Some(1_500)
    );

    assert_eq!(
        snap_nudge_to_grid(1_300, 1_000, 0, NudgeDirection::Right)?,
        2_000
    );
    assert_eq!(
        snap_nudge_to_grid(1_300, 1_000, 0, NudgeDirection::Left)?,
        1_000
    );
    assert_eq!(
        snap_nudge_to_grid(2_000, 1_000, 0, NudgeDirection::Right)?,
        3_000
    );
    assert_eq!(
        snap_nudge_to_grid(2_000, 1_000, 0, NudgeDirection::Left)?,
        1_000
    );
    assert!(report.summary_zh().contains("已处理 2 个对象"));
    Ok(())
}

#[test]
fn test_chinese_error_messages_and_validation() {
    let mut cfg = TimelineNudgeConfig::default_48k_30fps();
    cfg.sample_rate_hz = 100;
    let err = NudgeSession::new(cfg);
    assert!(matches!(err, Err(NudgeError::InvalidConfig(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("微移配置无效"));
    }

    let step_err = NudgeUnit::Samples { count: 0 }
        .resolve_step_samples_rounded(&TimelineNudgeConfig::default_48k_30fps(), 1);
    assert!(matches!(step_err, Err(NudgeError::InvalidStep(_))));
    if let Err(e) = step_err {
        assert!(e.to_string().contains("采样点步进必须大于 0"));
    }

    let fr_label = TimecodeFrameRate::Fps2997Drop.label_zh();
    assert!(fr_label.contains("29.97"));
    assert!(TimecodeFrameRate::Fps2997Drop.is_drop_frame());
    assert!(!TimecodeFrameRate::Fps30.is_drop_frame());
}
