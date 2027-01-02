use super::{
    LooperCommand, LooperFsmError, LooperOverdubEngine, LooperTrackState, MultiplyFactor,
    PedalConfig, PedalEdge, PedalGesture, PedalInputEvent, PedalMode, PedalRecognizer, PedalRole,
    QuantizeMode, TransportMeter,
};

fn build_meter_4_4() -> Result<TransportMeter, LooperFsmError> {
    TransportMeter::new(4, 1000)
}

#[test]
fn pedal_config_validation_rejects_invalid_thresholds() {
    let zero_debounce = PedalConfig {
        debounce_ms: 0,
        double_tap_window_ms: 200,
        long_press_ms: 600,
        mode: PedalMode::SinglePedal,
    };
    assert!(matches!(
        zero_debounce.validate(),
        Err(LooperFsmError::InvalidConfig(msg)) if msg.contains("防抖时间")
    ));

    let bad_double = PedalConfig {
        debounce_ms: 30,
        double_tap_window_ms: 30,
        long_press_ms: 600,
        mode: PedalMode::SinglePedal,
    };
    assert!(matches!(
        bad_double.validate(),
        Err(LooperFsmError::InvalidConfig(msg)) if msg.contains("双击判定窗口")
    ));

    let bad_long = PedalConfig {
        debounce_ms: 20,
        double_tap_window_ms: 300,
        long_press_ms: 300,
        mode: PedalMode::MultiPedal,
    };
    assert!(matches!(
        bad_long.validate(),
        Err(LooperFsmError::InvalidConfig(msg)) if msg.contains("长按判定阈值")
    ));
}

#[test]
fn single_pedal_debounce_filters_bounce_and_emits_short_press() -> Result<(), LooperFsmError> {
    let cfg = PedalConfig::default_config(PedalMode::SinglePedal);
    let mut rec = PedalRecognizer::new(cfg)?;

    let e1 = rec.process_edge(PedalInputEvent {
        pedal_id: 0,
        edge: PedalEdge::Press,
        timestamp_ms: 100,
    })?;
    assert!(e1.is_empty());
    assert!(rec.is_pressed(0));

    let bounce = rec.process_edge(PedalInputEvent {
        pedal_id: 0,
        edge: PedalEdge::Release,
        timestamp_ms: 105,
    })?;
    assert!(bounce.is_empty());
    assert!(rec.is_pressed(0));

    let rel = rec.process_edge(PedalInputEvent {
        pedal_id: 0,
        edge: PedalEdge::Release,
        timestamp_ms: 160,
    })?;
    assert!(rel.is_empty());
    assert!(!rec.is_pressed(0));

    let before_window = rec.tick(410)?;
    assert!(before_window.is_empty());

    let after_window = rec.tick(421)?;
    assert_eq!(after_window.len(), 1);
    assert_eq!(after_window[0].gesture, PedalGesture::ShortPress);
    assert_eq!(after_window[0].pedal_id, 0);
    Ok(())
}

#[test]
fn single_pedal_double_tap_and_long_press_detection() -> Result<(), LooperFsmError> {
    let cfg = PedalConfig::default_config(PedalMode::SinglePedal);
    let mut rec = PedalRecognizer::new(cfg)?;

    assert!(
        rec.process_edge(PedalInputEvent {
            pedal_id: 0,
            edge: PedalEdge::Press,
            timestamp_ms: 10,
        })?
        .is_empty()
    );
    assert!(
        rec.process_edge(PedalInputEvent {
            pedal_id: 0,
            edge: PedalEdge::Release,
            timestamp_ms: 60,
        })?
        .is_empty()
    );
    assert!(
        rec.process_edge(PedalInputEvent {
            pedal_id: 0,
            edge: PedalEdge::Press,
            timestamp_ms: 150,
        })?
        .is_empty()
    );
    let dt = rec.process_edge(PedalInputEvent {
        pedal_id: 0,
        edge: PedalEdge::Release,
        timestamp_ms: 210,
    })?;
    assert_eq!(dt.len(), 1);
    assert_eq!(dt[0].gesture, PedalGesture::DoubleTap);

    assert!(
        rec.process_edge(PedalInputEvent {
            pedal_id: 0,
            edge: PedalEdge::Press,
            timestamp_ms: 1000,
        })?
        .is_empty()
    );
    let early = rec.tick(1649)?;
    assert!(early.is_empty());
    let lp = rec.tick(1650)?;
    assert_eq!(lp.len(), 1);
    assert_eq!(lp[0].gesture, PedalGesture::LongPress);

    let on_release = rec.process_edge(PedalInputEvent {
        pedal_id: 0,
        edge: PedalEdge::Release,
        timestamp_ms: 1900,
    })?;
    assert!(on_release.is_empty());
    assert!(rec.tick(2500)?.is_empty());
    Ok(())
}

#[test]
fn non_monotonic_timestamp_and_unbound_pedal_return_chinese_errors() -> Result<(), LooperFsmError> {
    let cfg = PedalConfig::default_config(PedalMode::SinglePedal);
    let mut rec = PedalRecognizer::new(cfg)?;
    let _ = rec.tick(500)?;

    let err_ts = rec.tick(499);
    assert!(matches!(
        err_ts,
        Err(LooperFsmError::NonMonotonicTimestamp {
            previous_ms: 500,
            received_ms: 499
        })
    ));

    let err_pedal = rec.process_edge(PedalInputEvent {
        pedal_id: 9,
        edge: PedalEdge::Press,
        timestamp_ms: 510,
    });
    assert!(matches!(err_pedal, Err(LooperFsmError::UnboundPedal(9))));
    Ok(())
}

#[test]
fn full_lifecycle_record_play_overdub_undo_redo_clear() -> Result<(), LooperFsmError> {
    let meter = build_meter_4_4()?;
    let mut engine = LooperOverdubEngine::new(meter, QuantizeMode::Immediate, 2, 4)?;

    assert_eq!(engine.track(0)?.state(), LooperTrackState::Empty);

    let start = engine.issue_command(0, LooperCommand::StartRecord)?;
    assert!(matches!(start, Some(ev) if ev.next_state == LooperTrackState::Recording));
    let _ = engine.advance_samples(4000)?;

    let commit = engine.issue_command(0, LooperCommand::CommitRecord)?;
    assert!(matches!(commit, Some(ev) if ev.next_state == LooperTrackState::Playing));
    assert_eq!(engine.track(0)?.layer_count(), 1);
    assert_eq!(engine.master_track(), Some(0));
    assert_eq!(engine.master_base_length_samples(), 4000);

    let _ = engine.issue_command(0, LooperCommand::StartOverdub)?;
    assert_eq!(engine.track(0)?.state(), LooperTrackState::Overdubbing);
    let _ = engine.advance_samples(1000)?;
    assert_eq!(engine.track(0)?.playhead_sample(), 1000);
    let _ = engine.issue_command(0, LooperCommand::CommitOverdub)?;
    assert_eq!(engine.track(0)?.state(), LooperTrackState::Playing);
    assert_eq!(engine.track(0)?.layer_count(), 2);

    let _ = engine.issue_command(0, LooperCommand::StartOverdub)?;
    let _ = engine.issue_command(0, LooperCommand::CommitOverdub)?;
    assert_eq!(engine.track(0)?.layer_count(), 3);

    let _ = engine.issue_command(0, LooperCommand::Undo)?;
    assert_eq!(engine.track(0)?.layer_count(), 2);
    assert_eq!(engine.track(0)?.redo_count(), 1);

    let _ = engine.issue_command(0, LooperCommand::Redo)?;
    assert_eq!(engine.track(0)?.layer_count(), 3);
    assert_eq!(engine.track(0)?.redo_count(), 0);

    let _ = engine.issue_command(0, LooperCommand::Undo)?;
    let _ = engine.issue_command(0, LooperCommand::StartOverdub)?;
    let _ = engine.issue_command(0, LooperCommand::CommitOverdub)?;
    assert_eq!(engine.track(0)?.redo_count(), 0);

    let _ = engine.issue_command(0, LooperCommand::Undo)?;
    let _ = engine.issue_command(0, LooperCommand::Undo)?;
    assert_eq!(engine.track(0)?.layer_count(), 1);
    assert!(matches!(
        engine.issue_command(0, LooperCommand::Undo),
        Err(LooperFsmError::CannotUndoBaseLayer(0))
    ));

    let _ = engine.issue_command(0, LooperCommand::Clear)?;
    assert_eq!(engine.track(0)?.state(), LooperTrackState::Empty);
    assert_eq!(engine.track(0)?.layer_count(), 0);
    assert_eq!(engine.master_track(), None);
    Ok(())
}

#[test]
fn multi_track_multiply_sync_1x_2x_4x_and_master_promotion() -> Result<(), LooperFsmError> {
    let meter = build_meter_4_4()?;
    let mut engine = LooperOverdubEngine::new(meter, QuantizeMode::Immediate, 3, 4)?;

    let _ = engine.issue_command(0, LooperCommand::StartRecord)?;
    let _ = engine.advance_samples(4000)?;
    let _ = engine.issue_command(0, LooperCommand::CommitRecord)?;
    assert_eq!(engine.track(0)?.active_length_samples(), 4000);

    let _ = engine.issue_command(1, LooperCommand::SetMultiply(MultiplyFactor::TwoX))?;
    let _ = engine.issue_command(1, LooperCommand::StartRecord)?;
    let _ = engine.advance_samples(4000)?;
    let mismatch = engine.issue_command(1, LooperCommand::CommitRecord);
    assert!(matches!(
        mismatch,
        Err(LooperFsmError::SyncLengthMismatch {
            track_id: 1,
            target_samples: 8000,
            actual_samples: 4000
        })
    ));
    let _ = engine.advance_samples(4000)?;
    let _ = engine.issue_command(1, LooperCommand::CommitRecord)?;
    assert_eq!(engine.track(1)?.active_length_samples(), 8000);
    assert_eq!(engine.track(1)?.multiply(), MultiplyFactor::TwoX);

    let _ = engine.issue_command(2, LooperCommand::SetMultiply(MultiplyFactor::FourX))?;
    let _ = engine.issue_command(2, LooperCommand::StartRecord)?;
    let _ = engine.advance_samples(16000)?;
    let _ = engine.issue_command(2, LooperCommand::CommitRecord)?;
    assert_eq!(engine.track(2)?.active_length_samples(), 16000);
    assert_eq!(engine.track(2)?.multiply(), MultiplyFactor::FourX);

    let _ = engine.issue_command(0, LooperCommand::Clear)?;
    assert_eq!(engine.master_track(), Some(1));
    assert_eq!(engine.master_base_length_samples(), 4000);
    Ok(())
}

#[test]
fn bar_boundary_quantized_switching_defers_until_next_bar() -> Result<(), LooperFsmError> {
    let meter = build_meter_4_4()?;
    let mut engine = LooperOverdubEngine::new(meter, QuantizeMode::NextBar, 2, 4)?;

    let _ = engine.advance_samples(1200)?;
    assert_eq!(engine.current_sample(), 1200);

    let deferred_rec = engine.issue_command(0, LooperCommand::StartRecord)?;
    assert!(deferred_rec.is_none());
    assert_eq!(engine.track(0)?.state(), LooperTrackState::ArmedRecord);
    let pending = engine.pending_transition(0);
    assert!(matches!(pending, Some(p) if p.target_sample == 4000));

    let mid = engine.advance_samples(1000)?;
    assert!(mid.is_empty());
    assert_eq!(engine.track(0)?.state(), LooperTrackState::ArmedRecord);

    let boundary = engine.advance_samples(1800)?;
    assert_eq!(boundary.len(), 1);
    assert_eq!(boundary[0].applied_at_sample, 4000);
    assert_eq!(boundary[0].next_state, LooperTrackState::Recording);
    assert_eq!(engine.track(0)?.state(), LooperTrackState::Recording);

    let _ = engine.advance_samples(5000)?;
    let deferred_commit = engine.issue_command(0, LooperCommand::CommitRecord)?;
    assert!(deferred_commit.is_none());
    let done = engine.advance_samples(3000)?;
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].applied_at_sample, 12000);
    assert_eq!(engine.track(0)?.base_length_samples(), 8000);
    assert_eq!(engine.track(0)?.state(), LooperTrackState::Playing);

    let _ = engine.advance_samples(500)?;
    let deferred_mult =
        engine.issue_command(0, LooperCommand::SetMultiply(MultiplyFactor::TwoX))?;
    assert!(deferred_mult.is_none());
    let applied_mult = engine.advance_samples(3500)?;
    assert_eq!(applied_mult.len(), 1);
    assert_eq!(applied_mult[0].applied_at_sample, 16000);
    assert_eq!(engine.track(0)?.active_length_samples(), 16000);
    Ok(())
}

#[test]
fn multi_pedal_dispatch_drives_track_selection_mute_undo_clear() -> Result<(), LooperFsmError> {
    let cfg = PedalConfig::default_config(PedalMode::MultiPedal);
    let mut rec = PedalRecognizer::new(cfg)?;
    let meter = build_meter_4_4()?;
    let mut engine = LooperOverdubEngine::new(meter, QuantizeMode::Immediate, 2, 4)?;

    assert_eq!(rec.role_of(0), Some(PedalRole::RecordPlayOverdub));
    assert_eq!(rec.role_of(1), Some(PedalRole::UndoRedo));
    assert_eq!(rec.role_of(2), Some(PedalRole::StopClear));
    assert_eq!(rec.role_of(3), Some(PedalRole::TrackSelectNext));
    assert_eq!(rec.role_of(4), Some(PedalRole::MultiplyCycle));

    let _ = rec.process_edge(PedalInputEvent {
        pedal_id: 0,
        edge: PedalEdge::Press,
        timestamp_ms: 10,
    })?;
    let _ = rec.process_edge(PedalInputEvent {
        pedal_id: 0,
        edge: PedalEdge::Release,
        timestamp_ms: 60,
    })?;
    let gs = rec.tick(400)?;
    assert_eq!(gs.len(), 1);
    let _ = engine.dispatch_gesture(&rec, gs[0])?;
    assert_eq!(engine.track(0)?.state(), LooperTrackState::Recording);

    let _ = engine.advance_samples(4000)?;
    let _ = rec.process_edge(PedalInputEvent {
        pedal_id: 0,
        edge: PedalEdge::Press,
        timestamp_ms: 500,
    })?;
    let _ = rec.process_edge(PedalInputEvent {
        pedal_id: 0,
        edge: PedalEdge::Release,
        timestamp_ms: 550,
    })?;
    let gs2 = rec.tick(900)?;
    let _ = engine.dispatch_gesture(&rec, gs2[0])?;
    assert_eq!(engine.track(0)?.state(), LooperTrackState::Playing);

    let _ = rec.process_edge(PedalInputEvent {
        pedal_id: 3,
        edge: PedalEdge::Press,
        timestamp_ms: 1000,
    })?;
    let _ = rec.process_edge(PedalInputEvent {
        pedal_id: 3,
        edge: PedalEdge::Release,
        timestamp_ms: 1040,
    })?;
    let sel_gs = rec.tick(1400)?;
    let _ = engine.dispatch_gesture(&rec, sel_gs[0])?;
    assert_eq!(engine.selected_track(), 1);

    let snap = engine.snapshot();
    assert_eq!(snap.selected_track, 1);
    assert_eq!(snap.tracks.len(), 2);
    Ok(())
}
