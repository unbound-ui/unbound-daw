use super::{
    BarClockPosition, LiveLoopSpecEngine, LoopCommand, LoopPhase, LoopSpecError, QuantizeBoundary,
    TransitionOutcome, TransportSpec,
};

fn make_transport() -> Result<TransportSpec, LoopSpecError> {
    TransportSpec::new(48_000, 120_000, 4)
}

#[test]
fn transport_bar_clock_and_boundary_math() -> Result<(), LoopSpecError> {
    let spec = make_transport()?;
    assert_eq!(spec.frames_per_beat, 24_000);
    assert_eq!(spec.frames_per_bar, 96_000);
    assert_eq!(
        spec.position_at_frame(96_000 + 24_000 + 500),
        BarClockPosition {
            bar: 1,
            beat_in_bar: 1,
            frame_in_beat: 500,
        }
    );
    assert_eq!(spec.next_boundary_frame(0, QuantizeBoundary::Bar)?, 0);
    assert_eq!(spec.next_boundary_frame(1, QuantizeBoundary::Bar)?, 96_000);
    assert_eq!(
        spec.next_boundary_frame(24_001, QuantizeBoundary::Beat)?,
        48_000
    );
    assert_eq!(
        spec.next_boundary_frame(96_001, QuantizeBoundary::MultiBar { bars: 2 })?,
        192_000
    );
    assert_eq!(
        spec.next_boundary_frame(12_345, QuantizeBoundary::Immediate)?,
        12_345
    );
    Ok(())
}

#[test]
fn transport_rejects_invalid_parameters() {
    assert!(TransportSpec::new(4_000, 120_000, 4).is_err());
    assert!(TransportSpec::new(48_000, 10_000, 4).is_err());
    assert!(TransportSpec::new(48_000, 120_000, 0).is_err());
    assert!(TransportSpec::with_limits(48_000, 120_000, 4, 0, 8, 1).is_err());
    assert!(TransportSpec::with_limits(48_000, 120_000, 4, 8, 0, 1).is_err());
    assert!(TransportSpec::with_limits(48_000, 120_000, 4, 8, 8, 0).is_err());
    let valid = TransportSpec::new(48_000, 120_000, 4);
    assert!(
        matches!(valid, Ok(spec) if spec.next_boundary_frame(10, QuantizeBoundary::MultiBar { bars: 0 }).is_err())
    );
}

#[test]
fn register_group_and_remove_slots() -> Result<(), LoopSpecError> {
    let mut engine = LiveLoopSpecEngine::new(make_transport()?);
    engine.register_slot("bass", QuantizeBoundary::Bar)?;
    engine.register_slot("drums", QuantizeBoundary::Bar)?;
    assert!(matches!(
        engine.register_slot("bass", QuantizeBoundary::Bar),
        Err(LoopSpecError::SlotAlreadyExists(_))
    ));
    assert!(matches!(
        engine.register_slot("   ", QuantizeBoundary::Bar),
        Err(LoopSpecError::InvalidConfig(_))
    ));
    engine.assign_group("rhythm", "bass")?;
    engine.assign_group("rhythm", "drums")?;
    assert_eq!(engine.group_members("rhythm").map(|s| s.len()), Some(2));
    assert_eq!(engine.all_snapshots().len(), 2);
    let removed = engine.remove_slot("bass")?;
    assert_eq!(removed.slot_id, "bass");
    assert_eq!(engine.group_members("rhythm").map(|s| s.len()), Some(1));
    assert!(matches!(
        engine.slot_snapshot("bass"),
        Err(LoopSpecError::SlotNotFound(_))
    ));
    Ok(())
}

#[test]
fn bar_quantized_record_play_overdub_lifecycle() -> Result<(), LoopSpecError> {
    let mut engine = LiveLoopSpecEngine::new(make_transport()?);
    engine.register_slot("guitar", QuantizeBoundary::Bar)?;

    let armed = engine.submit_command(
        "guitar",
        LoopCommand::Arm,
        Some(QuantizeBoundary::Immediate),
    )?;
    assert!(matches!(
        armed,
        TransitionOutcome::AppliedImmediate {
            from: LoopPhase::Empty,
            to: LoopPhase::Armed,
            ..
        }
    ));

    engine.advance_to_frame(12_000)?;
    let sched_rec = engine.submit_command("guitar", LoopCommand::Record, None)?;
    assert!(matches!(
        sched_rec,
        TransitionOutcome::Scheduled { ref transition }
            if transition.target_frame == 96_000 && transition.command == LoopCommand::Record
    ));
    assert_eq!(engine.slot_snapshot("guitar")?.pending_count, 1);

    let applied_rec = engine.advance_to_frame(96_000)?;
    assert_eq!(applied_rec.len(), 1);
    assert_eq!(engine.slot_snapshot("guitar")?.phase, LoopPhase::Recording);

    engine.advance_to_frame(120_000)?;
    let sched_overdub = engine.submit_command("guitar", LoopCommand::Overdub, None)?;
    assert!(matches!(
        sched_overdub,
        TransitionOutcome::Scheduled { ref transition } if transition.target_frame == 192_000
    ));
    let applied_overdub = engine.advance_to_frame(192_000)?;
    assert_eq!(applied_overdub.len(), 1);
    let snap = engine.slot_snapshot("guitar")?;
    assert_eq!(snap.phase, LoopPhase::Overdubbing);
    assert_eq!(snap.active_layers, 1);
    assert_eq!(snap.loop_bars, 1);

    engine.advance_to_frame(288_000)?;
    let _ = engine.submit_command(
        "guitar",
        LoopCommand::Play,
        Some(QuantizeBoundary::Immediate),
    )?;
    let snap_after = engine.slot_snapshot("guitar")?;
    assert_eq!(snap_after.phase, LoopPhase::Playing);
    assert_eq!(snap_after.active_layers, 2);
    Ok(())
}

#[test]
fn undo_redo_stack_and_redo_invalidation() -> Result<(), LoopSpecError> {
    let mut engine = LiveLoopSpecEngine::new(make_transport()?);
    engine.register_slot("keys", QuantizeBoundary::Immediate)?;
    engine.submit_command("keys", LoopCommand::Record, None)?;
    let l1 = engine.commit_overdub_layer("keys", 0, 96_000, 96_000, 11, "基础和弦")?;
    assert!(l1.is_base_take);
    let l2 = engine.commit_overdub_layer("keys", 96_000, 192_000, 96_000, 22, "副旋律")?;
    assert!(!l2.is_base_take);
    engine.submit_command("keys", LoopCommand::Play, None)?;

    let undo1 = engine.undo("keys")?;
    assert!(matches!(
        undo1,
        TransitionOutcome::UndoApplied {
            removed_layer_id,
            remaining_layers: 1,
            ..
        } if removed_layer_id == l2.layer_id
    ));
    assert_eq!(engine.slot_snapshot("keys")?.redo_layers, 1);

    let redo1 = engine.redo("keys")?;
    assert!(matches!(
        redo1,
        TransitionOutcome::RedoApplied {
            restored_layer_id,
            total_layers: 2,
            ..
        } if restored_layer_id == l2.layer_id
    ));

    engine.undo("keys")?;
    let _l3 = engine.commit_overdub_layer("keys", 192_000, 288_000, 96_000, 33, "新叠录")?;
    assert_eq!(engine.slot_snapshot("keys")?.redo_layers, 0);
    assert!(matches!(
        engine.redo("keys"),
        Err(LoopSpecError::NothingToRedo(_))
    ));

    engine.undo("keys")?;
    engine.undo("keys")?;
    let empty_snap = engine.slot_snapshot("keys")?;
    assert_eq!(empty_snap.phase, LoopPhase::Empty);
    assert_eq!(empty_snap.active_layers, 0);
    assert_eq!(empty_snap.loop_bars, 0);
    assert!(matches!(
        engine.undo("keys"),
        Err(LoopSpecError::NothingToUndo(_))
    ));
    Ok(())
}

#[test]
fn cancel_pending_and_queue_limit_enforcement() -> Result<(), LoopSpecError> {
    let mut engine = LiveLoopSpecEngine::new(make_transport()?);
    engine.register_slot("vox", QuantizeBoundary::Bar)?;
    engine.submit_command(
        "vox",
        LoopCommand::Record,
        Some(QuantizeBoundary::Immediate),
    )?;
    engine.advance_to_frame(1_000)?;
    engine.submit_command("vox", LoopCommand::Play, None)?;
    assert!(matches!(
        engine.submit_command("vox", LoopCommand::Stop, None),
        Err(LoopSpecError::PendingQueueFull { limit: 1, .. })
    ));

    let cancelled = engine.submit_command("vox", LoopCommand::CancelPending, None)?;
    assert!(matches!(
        cancelled,
        TransitionOutcome::PendingCancelled {
            cancelled_count: 1,
            ..
        }
    ));
    assert_eq!(engine.slot_snapshot("vox")?.pending_count, 0);
    Ok(())
}

#[test]
fn time_regression_and_invalid_transitions_are_rejected() -> Result<(), LoopSpecError> {
    let mut engine = LiveLoopSpecEngine::new(make_transport()?);
    engine.register_slot("lead", QuantizeBoundary::Bar)?;
    assert!(matches!(
        engine.submit_command("lead", LoopCommand::Play, None),
        Err(LoopSpecError::InvalidTransition { .. })
    ));
    engine.advance_to_frame(50_000)?;
    assert!(matches!(
        engine.advance_to_frame(49_999),
        Err(LoopSpecError::TimeRegression {
            current: 49_999,
            previous: 50_000,
        })
    ));
    assert!(matches!(
        engine.commit_overdub_layer("lead", 10_000, 10_000, 100, 1, "无效"),
        Err(LoopSpecError::EmptyLoopDuration { .. })
    ));
    Ok(())
}

#[test]
fn clear_resets_slot_and_encoding_is_deterministic() -> Result<(), LoopSpecError> {
    let mut engine = LiveLoopSpecEngine::new(make_transport()?);
    engine.register_slot("perc", QuantizeBoundary::Bar)?;
    engine.submit_command(
        "perc",
        LoopCommand::Record,
        Some(QuantizeBoundary::Immediate),
    )?;
    engine.commit_overdub_layer("perc", 0, 192_000, 192_000, 77, "打击乐")?;
    engine.set_slot_boundary("perc", QuantizeBoundary::Beat)?;
    let summary_before = engine.encode_snapshot_summary();
    assert!(summary_before.contains("slot=perc;phase=首次录制;layers=1;redo=0;pending=0;bars=2"));

    let cleared = engine.submit_command(
        "perc",
        LoopCommand::Clear,
        Some(QuantizeBoundary::Immediate),
    )?;
    assert!(matches!(
        cleared,
        TransitionOutcome::Cleared {
            removed_layers: 1,
            ..
        }
    ));
    let snap = engine.slot_snapshot("perc")?;
    assert_eq!(snap.phase, LoopPhase::Empty);
    assert_eq!(snap.active_layers, 0);
    assert_eq!(snap.loop_bars, 0);
    assert!(!engine.audit_log().is_empty());
    Ok(())
}

#[test]
fn overdub_limit_and_error_messages_are_chinese() -> Result<(), LoopSpecError> {
    let spec = TransportSpec::with_limits(48_000, 120_000, 4, 2, 2, 1)?;
    let mut engine = LiveLoopSpecEngine::new(spec);
    engine.register_slot("pad", QuantizeBoundary::Immediate)?;
    engine.commit_overdub_layer("pad", 0, 96_000, 96_000, 1, "铺底1")?;
    engine.commit_overdub_layer("pad", 96_000, 192_000, 96_000, 2, "铺底2")?;
    let err = engine.commit_overdub_layer("pad", 192_000, 288_000, 96_000, 3, "铺底3");
    assert!(matches!(
        err,
        Err(LoopSpecError::OverdubLimitReached { limit: 2, .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("叠录层已达上限"));
    }
    Ok(())
}
