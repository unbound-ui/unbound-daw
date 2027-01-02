use super::*;

fn default_fsm() -> FootControllerLooperFsm {
    let mut fsm = FootControllerLooperFsm::new(LooperConfig::default()).ok();
    match fsm.as_mut() {
        Some(ctrl) => {
            let _ = ctrl.create_track(1, true);
        }
        None => {}
    }
    fsm.unwrap_or_else(
        || match FootControllerLooperFsm::new(LooperConfig::default()) {
            Ok(v) => v,
            Err(_) => loop {},
        },
    )
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = LooperConfig::default();
    cfg.bpm_millies = 10_000;
    assert!(matches!(
        FootControllerLooperFsm::new(cfg.clone()),
        Err(LooperError::TempoOutOfRange {
            bpm_millies: 10_000
        })
    ));

    cfg = LooperConfig::default();
    cfg.meter.beat_unit = 3;
    assert!(matches!(
        FootControllerLooperFsm::new(cfg),
        Err(LooperError::InvalidConfig(_))
    ));

    let mut cfg2 = LooperConfig::default();
    cfg2.quantize = QuantizeGrid::Bars(0);
    assert!(matches!(
        FootControllerLooperFsm::new(cfg2),
        Err(LooperError::InvalidConfig(_))
    ));
}

#[test]
fn single_button_rec_play_overdub_undo_redo_flow() {
    let mut fsm = default_fsm();
    let bar = fsm.bar_ticks();
    assert_eq!(bar, 3840);

    let act = fsm
        .handle_pedal(1, PedalEvent::Single(SingleButtonGesture::Tap))
        .ok()
        .flatten();
    assert_eq!(act, Some(TransitionAction::StartBaseRecord));
    assert_eq!(
        fsm.track_snapshot(1).ok().map(|s| s.state),
        Some(LooperState::Recording)
    );

    let _ = fsm.advance_to(bar * 2);
    let act2 = fsm
        .handle_pedal(1, PedalEvent::Single(SingleButtonGesture::Tap))
        .ok()
        .flatten();
    assert_eq!(act2, Some(TransitionAction::CloseBaseRecordAndPlay));

    let snap = fsm.track_snapshot(1).ok();
    assert_eq!(snap.as_ref().map(|s| s.state), Some(LooperState::Playing));
    assert_eq!(snap.as_ref().map(|s| s.base_length_ticks), Some(bar * 2));
    assert_eq!(snap.as_ref().map(|s| s.active_layer_count), Some(1));
    assert_eq!(fsm.master_track_id(), Some(1));

    let act3 = fsm
        .handle_pedal(1, PedalEvent::Single(SingleButtonGesture::Tap))
        .ok()
        .flatten();
    assert_eq!(act3, Some(TransitionAction::StartOverdub));
    let _ = fsm.advance_to(bar * 3);
    let act4 = fsm
        .handle_pedal(1, PedalEvent::Single(SingleButtonGesture::Tap))
        .ok()
        .flatten();
    assert_eq!(act4, Some(TransitionAction::CommitOverdubAndPlay));
    assert_eq!(
        fsm.track_snapshot(1).ok().map(|s| s.active_layer_count),
        Some(2)
    );

    let undo_act = fsm
        .handle_pedal(1, PedalEvent::Single(SingleButtonGesture::LongPress))
        .ok()
        .flatten();
    assert_eq!(undo_act, Some(TransitionAction::UndoLastLayer));
    assert_eq!(
        fsm.track_snapshot(1).ok().map(|s| s.active_layer_count),
        Some(1)
    );
    assert_eq!(
        fsm.track_snapshot(1).ok().map(|s| s.redo_layer_count),
        Some(1)
    );

    let redo_id = fsm.redo(1).ok();
    assert_eq!(redo_id, Some(2));
    assert_eq!(
        fsm.track_snapshot(1).ok().map(|s| s.active_layer_count),
        Some(2)
    );
    assert_eq!(
        fsm.track_snapshot(1).ok().map(|s| s.redo_layer_count),
        Some(0)
    );
}

#[test]
fn quantized_bar_transition_waits_for_boundary() {
    let mut fsm = default_fsm();
    let bar = fsm.bar_ticks();
    let _ = fsm.advance_to(1000);

    let queued = fsm
        .handle_pedal(1, PedalEvent::Single(SingleButtonGesture::Tap))
        .ok()
        .flatten();
    assert_eq!(queued, None);

    let snap_armed = fsm.track_snapshot(1).ok();
    assert_eq!(
        snap_armed.as_ref().map(|s| s.state),
        Some(LooperState::Armed)
    );
    assert_eq!(
        snap_armed
            .as_ref()
            .and_then(|s| s.pending_transition.as_ref())
            .map(|p| p.trigger_tick),
        Some(bar)
    );

    let conflict = fsm.handle_pedal(1, PedalEvent::Single(SingleButtonGesture::Tap));
    assert!(matches!(
        conflict,
        Err(LooperError::PendingActionConflict { track_id: 1 })
    ));

    let executed_before = fsm.advance_to(bar - 1).ok();
    assert_eq!(executed_before.as_ref().map(|v| v.len()), Some(0));

    let executed_at = fsm.advance_to(bar).ok();
    assert_eq!(executed_at.as_ref().map(|v| v.len()), Some(1));
    assert_eq!(
        fsm.track_snapshot(1).ok().map(|s| s.state),
        Some(LooperState::Recording)
    );
}

#[test]
fn half_speed_reverse_and_multiply_sync() {
    let mut fsm = default_fsm();
    assert!(fsm.create_track(2, true).is_ok());
    let bar = fsm.bar_ticks();

    let _ = fsm.handle_pedal(1, PedalEvent::Multi(MultiButtonPedal::RecPlayOverdub));
    let _ = fsm.advance_to(bar);
    let _ = fsm.handle_pedal(1, PedalEvent::Multi(MultiButtonPedal::RecPlayOverdub));

    assert_eq!(
        fsm.track_snapshot(2).ok().map(|s| s.base_length_ticks),
        Some(bar)
    );
    assert_eq!(fsm.synced_tracks().len(), 2);

    let new_len = fsm.multiply_track_length(1, 4).ok();
    assert_eq!(new_len, Some(bar * 4));
    assert_eq!(fsm.effective_loop_duration_ticks(1).ok(), Some(bar * 4));

    let rate = fsm.toggle_half_speed(1).ok();
    assert_eq!(rate, Some(PlaybackRate::Half));
    assert_eq!(fsm.effective_loop_duration_ticks(1).ok(), Some(bar * 8));

    let _ = fsm.advance_to(bar + 200);
    assert_eq!(
        fsm.track_snapshot(1).ok().map(|s| s.playhead_ticks),
        Some(100)
    );

    let dir = fsm.toggle_reverse(1).ok();
    assert_eq!(dir, Some(PlaybackDirection::Reverse));
    let _ = fsm.advance_to(bar + 260);
    assert_eq!(
        fsm.track_snapshot(1).ok().map(|s| s.playhead_ticks),
        Some(70)
    );
}

#[test]
fn multi_button_multiply_and_stop_clear() {
    let mut fsm = default_fsm();
    let bar = fsm.bar_ticks();

    let _ = fsm.handle_pedal(1, PedalEvent::Multi(MultiButtonPedal::RecPlayOverdub));
    let _ = fsm.advance_to(bar);
    let _ = fsm.handle_pedal(1, PedalEvent::Multi(MultiButtonPedal::RecPlayOverdub));

    let _ = fsm.handle_pedal(1, PedalEvent::Multi(MultiButtonPedal::Multiply));
    let _ = fsm.advance_to(bar * 3);
    let _ = fsm.handle_pedal(1, PedalEvent::Multi(MultiButtonPedal::Multiply));

    let snap = fsm.track_snapshot(1).ok();
    assert_eq!(snap.as_ref().map(|s| s.state), Some(LooperState::Playing));
    assert_eq!(snap.as_ref().map(|s| s.multiplier), Some(3));
    assert_eq!(snap.as_ref().map(|s| s.current_length_ticks), Some(bar * 3));

    let _ = fsm.handle_pedal(1, PedalEvent::Multi(MultiButtonPedal::StopClear));
    assert_eq!(
        fsm.track_snapshot(1).ok().map(|s| s.state),
        Some(LooperState::Stopped)
    );

    let _ = fsm.handle_pedal(1, PedalEvent::Multi(MultiButtonPedal::StopClear));
    assert_eq!(
        fsm.track_snapshot(1).ok().map(|s| s.state),
        Some(LooperState::Empty)
    );
    assert_eq!(fsm.master_track_id(), None);
}

#[test]
fn error_messages_are_chinese_and_history_is_recorded() {
    let err = LooperError::UndoStackEmpty;
    assert_eq!(err.to_string(), "撤销栈为空，无法继续撤销叠录层");

    let mut fsm = default_fsm();
    let bad = fsm.advance_to(0);
    assert!(bad.is_ok());
    let _ = fsm.advance_to(500);
    let back = fsm.advance_to(100);
    assert!(matches!(
        back,
        Err(LooperError::BackwardClock {
            current_tick: 500,
            target_tick: 100
        })
    ));
    let _ = fsm.handle_pedal(1, PedalEvent::ForceClear);
    assert!(!fsm.history().is_empty());
}
