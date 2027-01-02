use super::{
    DragMode, DragTarget, FaderZone, OperationKind, PluginKind, PluginRackGuard, PluginSlot,
    PluginSlotId, RackGuardError, RackState, RackTrack, SidechainRef, SidechainRepairKind, TrackId,
};

fn build_sample_guard() -> Result<PluginRackGuard, RackGuardError> {
    let mut state = RackState::new();
    let mut t1 = RackTrack::new(TrackId(1), "主旋律", 8);
    t1.fader_split_index = 2;
    t1.slots.push(PluginSlot::new(
        PluginSlotId(1),
        "arp",
        "琶音器",
        PluginKind::MidiEffect,
    ));
    t1.slots.push(PluginSlot::new(
        PluginSlotId(2),
        "synth",
        "合成器",
        PluginKind::Instrument,
    ));
    t1.slots.push(PluginSlot::new(
        PluginSlotId(3),
        "eq",
        "均衡器",
        PluginKind::AudioEffect,
    ));
    t1.slots.push(PluginSlot::new(
        PluginSlotId(4),
        "comp",
        "压缩器",
        PluginKind::AudioEffect,
    ));
    state.add_track(t1)?;

    let mut t2 = RackTrack::new(TrackId(2), "鼓组", 8);
    t2.fader_split_index = 1;
    t2.slots.push(PluginSlot::new(
        PluginSlotId(5),
        "drum",
        "鼓机",
        PluginKind::Instrument,
    ));
    t2.slots.push(PluginSlot::new(
        PluginSlotId(6),
        "lim",
        "限制器",
        PluginKind::AudioEffect,
    ));
    state.add_track(t2)?;

    PluginRackGuard::new(state, 16)
}

#[test]
fn test_same_track_audio_effect_reorder() -> Result<(), RackGuardError> {
    let mut guard = build_sample_guard()?;
    let outcome = guard.apply(DragTarget::SameTrackReorder {
        track_id: TrackId(1),
        slot_id: PluginSlotId(4),
        target_index: 2,
        target_zone: FaderZone::PostFader,
    })?;
    assert_eq!(outcome.operation, OperationKind::SameTrackReorder);
    assert_eq!(outcome.final_index, Some(2));
    let t1 = match guard.state().tracks.get(&TrackId(1)) {
        Some(t) => t,
        None => {
            return Err(RackGuardError::TrackNotFound {
                track_id: TrackId(1),
            });
        }
    };
    let ids: Vec<u64> = t1.slots.iter().map(|s| s.id.0).collect();
    assert_eq!(ids, vec![1, 2, 4, 3]);
    assert_eq!(t1.fader_split_index, 2);
    Ok(())
}

#[test]
fn test_instrument_cannot_move_after_audio_effect() -> Result<(), RackGuardError> {
    let mut guard = build_sample_guard()?;
    let res = guard.apply(DragTarget::SameTrackReorder {
        track_id: TrackId(1),
        slot_id: PluginSlotId(2),
        target_index: 3,
        target_zone: FaderZone::PostFader,
    });
    assert!(matches!(
        res,
        Err(RackGuardError::PreFaderPluginCrossedDivider { .. })
    ));
    if let Err(err) = res {
        assert!(err.message().contains("推子前区域"));
    }
    Ok(())
}

#[test]
fn test_audio_effect_cannot_move_before_instrument() -> Result<(), RackGuardError> {
    let mut guard = build_sample_guard()?;
    let res = guard.apply(DragTarget::SameTrackReorder {
        track_id: TrackId(1),
        slot_id: PluginSlotId(3),
        target_index: 1,
        target_zone: FaderZone::PreFader,
    });
    assert!(matches!(
        res,
        Err(RackGuardError::InstrumentAfterAudioEffect { .. })
    ));
    if let Err(err) = res {
        assert!(err.message().contains("必须位于音频效果器"));
    }
    Ok(())
}

#[test]
fn test_fader_divider_protection_and_lock() -> Result<(), RackGuardError> {
    let mut guard = build_sample_guard()?;
    let res = guard.apply(DragTarget::MoveFaderDivider {
        track_id: TrackId(1),
        new_split_index: 1,
    });
    assert!(matches!(
        res,
        Err(RackGuardError::PreFaderPluginCrossedDivider { .. })
    ));

    let moved = guard.apply(DragTarget::MoveFaderDivider {
        track_id: TrackId(1),
        new_split_index: 3,
    })?;
    assert_eq!(moved.fader_split_after, Some(3));

    let mut state = guard.state().clone();
    if let Some(t1) = state.tracks.get_mut(&TrackId(1)) {
        t1.fader_divider_locked = true;
    }
    let mut locked_guard = PluginRackGuard::new(state, 8)?;
    let locked_res = locked_guard.apply(DragTarget::MoveFaderDivider {
        track_id: TrackId(1),
        new_split_index: 2,
    });
    assert!(matches!(
        locked_res,
        Err(RackGuardError::FaderDividerLocked { .. })
    ));
    Ok(())
}

#[test]
fn test_cross_track_clone_and_move_with_sidechain_remap() -> Result<(), RackGuardError> {
    let mut guard = build_sample_guard()?;
    guard.apply(DragTarget::SetSidechain {
        track_id: TrackId(2),
        slot_id: PluginSlotId(6),
        reference: Some(SidechainRef {
            source_track: TrackId(1),
            source_slot: PluginSlotId(3),
            channel_pair: 0,
        }),
    })?;

    let clone_out = guard.apply(DragTarget::CrossTrackTransfer {
        source_track: TrackId(1),
        slot_id: PluginSlotId(4),
        target_track: TrackId(2),
        target_index: 2,
        target_zone: FaderZone::PostFader,
        mode: DragMode::Clone,
    })?;
    assert_eq!(clone_out.operation, OperationKind::CrossTrackClone);
    assert_ne!(clone_out.affected_slot_id, Some(PluginSlotId(4)));

    let move_out = guard.apply(DragTarget::CrossTrackTransfer {
        source_track: TrackId(1),
        slot_id: PluginSlotId(3),
        target_track: TrackId(2),
        target_index: 1,
        target_zone: FaderZone::PostFader,
        mode: DragMode::Move,
    })?;
    assert_eq!(move_out.operation, OperationKind::CrossTrackMove);
    assert!(move_out.repairs.iter().any(|r| matches!(
        r.kind,
        SidechainRepairKind::RemappedSourceTrack {
            old_track: TrackId(1),
            new_track: TrackId(2)
        }
    )));
    Ok(())
}

#[test]
fn test_sidechain_cycle_and_self_loop_rejected() -> Result<(), RackGuardError> {
    let mut guard = build_sample_guard()?;
    let self_res = guard.apply(DragTarget::SetSidechain {
        track_id: TrackId(1),
        slot_id: PluginSlotId(3),
        reference: Some(SidechainRef {
            source_track: TrackId(1),
            source_slot: PluginSlotId(3),
            channel_pair: 0,
        }),
    });
    assert!(matches!(
        self_res,
        Err(RackGuardError::SidechainSelfReference { .. })
    ));

    guard.apply(DragTarget::SetSidechain {
        track_id: TrackId(1),
        slot_id: PluginSlotId(3),
        reference: Some(SidechainRef {
            source_track: TrackId(2),
            source_slot: PluginSlotId(6),
            channel_pair: 0,
        }),
    })?;
    let cycle_res = guard.apply(DragTarget::SetSidechain {
        track_id: TrackId(2),
        slot_id: PluginSlotId(6),
        reference: Some(SidechainRef {
            source_track: TrackId(1),
            source_slot: PluginSlotId(3),
            channel_pair: 0,
        }),
    });
    assert!(matches!(
        cycle_res,
        Err(RackGuardError::SidechainCycleDetected { .. })
    ));
    if let Err(err) = cycle_res {
        assert!(err.message().contains("反馈环路"));
    }
    Ok(())
}

#[test]
fn test_sidechain_repair_on_reorder_and_remove() -> Result<(), RackGuardError> {
    let mut guard = build_sample_guard()?;
    guard.apply(DragTarget::SetSidechain {
        track_id: TrackId(1),
        slot_id: PluginSlotId(4),
        reference: Some(SidechainRef {
            source_track: TrackId(1),
            source_slot: PluginSlotId(3),
            channel_pair: 0,
        }),
    })?;

    let reorder_out = guard.apply(DragTarget::SameTrackReorder {
        track_id: TrackId(1),
        slot_id: PluginSlotId(3),
        target_index: 3,
        target_zone: FaderZone::PostFader,
    })?;
    assert!(
        reorder_out
            .repairs
            .iter()
            .any(|r| r.kind == SidechainRepairKind::ClearedBrokenOrder)
    );

    guard.apply(DragTarget::SetSidechain {
        track_id: TrackId(2),
        slot_id: PluginSlotId(6),
        reference: Some(SidechainRef {
            source_track: TrackId(1),
            source_slot: PluginSlotId(3),
            channel_pair: 0,
        }),
    })?;
    let remove_out = guard.apply(DragTarget::RemoveSlot {
        track_id: TrackId(1),
        slot_id: PluginSlotId(3),
    })?;
    assert!(
        remove_out
            .repairs
            .iter()
            .any(|r| r.kind == SidechainRepairKind::ClearedMissingSource)
    );
    Ok(())
}

#[test]
fn test_undo_and_redo_transaction_log() -> Result<(), RackGuardError> {
    let mut guard = build_sample_guard()?;
    let initial = guard.state().clone();

    guard.apply(DragTarget::SameTrackReorder {
        track_id: TrackId(1),
        slot_id: PluginSlotId(4),
        target_index: 2,
        target_zone: FaderZone::PostFader,
    })?;
    guard.apply(DragTarget::RemoveSlot {
        track_id: TrackId(2),
        slot_id: PluginSlotId(6),
    })?;
    assert_eq!(guard.undo_len(), 2);
    assert_eq!(guard.redo_len(), 0);
    assert_ne!(guard.state(), &initial);

    guard.undo()?;
    guard.undo()?;
    assert_eq!(guard.state(), &initial);
    assert_eq!(guard.undo_len(), 0);
    assert_eq!(guard.redo_len(), 2);

    assert!(matches!(guard.undo(), Err(RackGuardError::NothingToUndo)));

    guard.redo()?;
    assert_eq!(guard.undo_len(), 1);
    assert_eq!(guard.redo_len(), 1);
    Ok(())
}

#[test]
fn test_cross_track_instrument_limit_guard() -> Result<(), RackGuardError> {
    let mut guard = build_sample_guard()?;
    let res = guard.apply(DragTarget::CrossTrackTransfer {
        source_track: TrackId(1),
        slot_id: PluginSlotId(2),
        target_track: TrackId(2),
        target_index: 0,
        target_zone: FaderZone::PreFader,
        mode: DragMode::Move,
    });
    assert!(matches!(
        res,
        Err(RackGuardError::InstrumentLimitExceeded { .. })
    ));
    if let Err(err) = res {
        assert!(err.message().contains("乐器插件数量已达到上限"));
    }
    Ok(())
}
