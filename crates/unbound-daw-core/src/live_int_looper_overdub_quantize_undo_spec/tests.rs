use super::{
    LooperCommand, LooperSession, LooperSpecError, LooperState, OverdubFeedbackPolicy,
    QuantizeGrid, TempoSyncPolicy, TimeSignature, TransportClock, derive_bpm_from_first_track,
};

fn build_session(bpm: f64, policy: TempoSyncPolicy) -> LooperSession {
    let sig = TimeSignature::new(4, 4).ok();
    let ts = match sig {
        Some(v) => v,
        None => TimeSignature {
            numerator: 4,
            denominator: 4,
        },
    };
    let clock = match TransportClock::new(48_000, bpm, ts, 0) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建时钟失败：{err}");
            loop {}
        }
    };
    match LooperSession::new(clock, policy) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "创建会话失败：{err}");
            loop {}
        }
    }
}

#[test]
fn clock_and_quantize_boundaries_work() {
    let sig = TimeSignature::new(4, 4);
    assert!(sig.is_ok());
    let ts = match sig {
        Ok(v) => v,
        Err(_) => return,
    };
    let clock = TransportClock::new(48_000, 120.0, ts, 0);
    assert!(clock.is_ok());
    let c = match clock {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(c.frames_per_beat(), 24_000);
    assert_eq!(c.frames_per_bar(), 96_000);
    assert_eq!(
        c.next_quantized_frame(10_000, QuantizeGrid::Beat),
        Ok(24_000)
    );
    assert_eq!(
        c.next_quantized_frame(24_000, QuantizeGrid::Beat),
        Ok(24_000)
    );
    assert_eq!(
        c.next_quantized_frame(10_000, QuantizeGrid::HalfBar),
        Ok(48_000)
    );
    assert_eq!(
        c.next_quantized_frame(10_000, QuantizeGrid::Bar),
        Ok(96_000)
    );
    assert_eq!(
        c.next_quantized_frame(100_000, QuantizeGrid::MultiBar(2)),
        Ok(192_000)
    );
    assert_eq!(c.bar_and_beat_at(96_000 + 24_000), (2, 2));
}

#[test]
fn record_overdub_undo_redo_lifecycle() {
    let mut session = build_session(120.0, TempoSyncPolicy::FixedMasterTempo);
    assert!(
        session
            .add_track(
                1,
                8,
                OverdubFeedbackPolicy::DecayPerPass {
                    feedback_ratio: 0.85
                }
            )
            .is_ok()
    );

    assert!(session.apply_immediate(1, LooperCommand::Record).is_ok());
    assert_eq!(
        session.track(1).map(|t| t.state()),
        Some(LooperState::Recording)
    );

    assert!(session.advance_to_frame(96_000).is_ok());
    assert!(session.apply_immediate(1, LooperCommand::Play).is_ok());
    assert_eq!(
        session.track(1).map(|t| t.state()),
        Some(LooperState::Playing)
    );
    assert_eq!(session.track(1).map(|t| t.layer_count()), Some(1));
    assert_eq!(
        session.track(1).and_then(|t| t.loop_length_frames()),
        Some(96_000)
    );

    assert!(session.apply_immediate(1, LooperCommand::Overdub).is_ok());
    assert_eq!(
        session.track(1).map(|t| t.state()),
        Some(LooperState::Overdubbing)
    );
    assert!(session.advance_to_frame(192_000).is_ok());
    assert!(session.apply_immediate(1, LooperCommand::Play).is_ok());
    assert_eq!(session.track(1).map(|t| t.layer_count()), Some(2));
    assert_eq!(session.track(1).map(|t| t.redo_count()), Some(0));

    assert!(session.apply_immediate(1, LooperCommand::Undo).is_ok());
    assert_eq!(session.track(1).map(|t| t.layer_count()), Some(1));
    assert_eq!(session.track(1).map(|t| t.redo_count()), Some(1));

    assert!(session.apply_immediate(1, LooperCommand::Redo).is_ok());
    assert_eq!(session.track(1).map(|t| t.layer_count()), Some(2));
    assert_eq!(session.track(1).map(|t| t.redo_count()), Some(0));

    assert!(session.apply_immediate(1, LooperCommand::Undo).is_ok());
    assert!(session.apply_immediate(1, LooperCommand::Undo).is_ok());
    assert_eq!(
        session.track(1).map(|t| t.state()),
        Some(LooperState::Empty)
    );
    assert_eq!(
        session.apply_immediate(1, LooperCommand::Undo),
        Err(LooperSpecError::CannotUndoEmpty(1))
    );
}

#[test]
fn quantized_bar_trigger_arms_and_executes_at_boundary() {
    let mut session = build_session(120.0, TempoSyncPolicy::FixedMasterTempo);
    assert!(
        session
            .add_track(1, 4, OverdubFeedbackPolicy::PreserveOriginal)
            .is_ok()
    );
    assert!(session.advance_to_frame(12_345).is_ok());

    let scheduled = session.schedule_command(1, LooperCommand::Record, QuantizeGrid::Bar);
    assert!(scheduled.is_ok());
    assert_eq!(scheduled.map(|a| a.scheduled_frame), Ok(96_000));
    assert_eq!(
        session.track(1).map(|t| t.state()),
        Some(LooperState::ArmedRecord)
    );

    let early = session.advance_to_frame(95_999);
    assert_eq!(early.map(|v| v.len()), Ok(0));
    assert_eq!(
        session.track(1).map(|t| t.state()),
        Some(LooperState::ArmedRecord)
    );

    let fired = session.advance_to_frame(96_000);
    assert_eq!(fired.map(|v| v.len()), Ok(1));
    assert_eq!(
        session.track(1).map(|t| t.state()),
        Some(LooperState::Recording)
    );
}

#[test]
fn first_track_tempo_sync_and_octave_folding() {
    let sig = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    let fast = derive_bpm_from_first_track(48_000, 48_000, sig, 80.0, 160.0, Some(1));
    assert!(fast.is_ok());
    if let Ok(res) = fast {
        assert!(res.octave_adjusted);
        assert!((res.derived_bpm - 120.0).abs() < 1e-6);
        assert!((res.original_bpm - 240.0).abs() < 1e-6);
    }

    let mut session = build_session(
        100.0,
        TempoSyncPolicy::SyncFromFirstTrack {
            min_bpm: 75.0,
            max_bpm: 150.0,
            target_bars: Some(2),
        },
    );
    assert!(
        session
            .add_track(1, 6, OverdubFeedbackPolicy::PreserveOriginal)
            .is_ok()
    );
    assert!(
        session
            .add_track(2, 6, OverdubFeedbackPolicy::PreserveOriginal)
            .is_ok()
    );

    assert!(session.apply_immediate(1, LooperCommand::Record).is_ok());
    assert!(session.advance_to_frame(192_000).is_ok());
    assert!(session.apply_immediate(1, LooperCommand::Play).is_ok());

    assert_eq!(session.master_track_id(), Some(1));
    assert!((session.clock().bpm() - 120.0).abs() < 1e-6);
    assert_eq!(session.clock().frames_per_bar(), 96_000);

    let audit = session.audit_integrity();
    assert!(audit.integrity_ok);
    assert_eq!(audit.master_track_id, Some(1));
    assert_eq!(audit.playing_tracks, 1);
}

#[test]
fn mute_unmute_and_integrity_audit() {
    let mut session = build_session(120.0, TempoSyncPolicy::FixedMasterTempo);
    assert!(
        session
            .add_track(1, 4, OverdubFeedbackPolicy::ReplaceLayer)
            .is_ok()
    );
    assert!(session.apply_immediate(1, LooperCommand::Record).is_ok());
    assert!(session.advance_to_frame(48_000).is_ok());
    assert!(session.apply_immediate(1, LooperCommand::Play).is_ok());
    assert!(session.apply_immediate(1, LooperCommand::Mute).is_ok());
    assert_eq!(
        session.track(1).map(|t| t.state()),
        Some(LooperState::Muted)
    );
    assert!(session.audit_integrity().integrity_ok);
    assert_eq!(session.audit_integrity().muted_tracks, 1);

    assert!(session.apply_immediate(1, LooperCommand::Unmute).is_ok());
    assert_eq!(
        session.track(1).map(|t| t.state()),
        Some(LooperState::Playing)
    );
    assert_eq!(session.audit_integrity().muted_tracks, 0);
}

#[test]
fn validation_and_error_messages_are_chinese() {
    let err_sr = TransportClock::new(
        1_000,
        120.0,
        TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        0,
    );
    assert!(err_sr.is_err());
    if let Err(e) = err_sr {
        assert!(e.to_string().contains("采样率无效"));
    }

    let err_sig = TimeSignature::new(4, 3);
    assert!(err_sig.is_err());
    if let Err(e) = err_sig {
        assert!(e.to_string().contains("拍号无效"));
    }

    let err_grid = QuantizeGrid::MultiBar(0).validate();
    assert!(err_grid.is_err());
    if let Err(e) = err_grid {
        assert!(e.to_string().contains("量化小节数无效"));
    }
}
