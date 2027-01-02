use super::{
    AppliedLooperEvent, DiagnosticSeverity, LayerStatus, LoopLayerKind, LooperSyncConfig,
    LooperSyncError, LooperSyncSpec, LooperTimingSpec, LooperTrackId, OverdubBlendPolicy,
    QuantizeMode, UndoScope,
};

fn default_timing() -> LooperTimingSpec {
    let result = LooperTimingSpec::new(48_000, 120_000, 4, 4, 480);
    assert!(result.is_ok());
    match result {
        Ok(spec) => spec,
        Err(_) => LooperTimingSpec {
            sample_rate_hz: 48_000,
            bpm_milli: 120_000,
            beats_per_bar: 4,
            beat_unit: 4,
            ticks_per_beat: 480,
        },
    }
}

fn default_sync(config: LooperSyncConfig) -> LooperSyncSpec {
    let result = LooperSyncSpec::new(default_timing(), config);
    assert!(result.is_ok());
    match result {
        Ok(spec) => spec,
        Err(_) => LooperSyncSpec {
            timing: default_timing(),
            config: LooperSyncConfig::default(),
            tracks: std::collections::BTreeMap::new(),
            pending: std::collections::BTreeMap::new(),
            next_layer_id: 1,
            next_action_id: 1,
            current_frame: 0,
        },
    }
}

#[test]
fn timing_validation_rejects_invalid_parameters() {
    assert!(LooperTimingSpec::new(4_000, 120_000, 4, 4, 480).is_err());
    assert!(LooperTimingSpec::new(48_000, 10_000, 4, 4, 480).is_err());
    assert!(LooperTimingSpec::new(48_000, 120_000, 0, 4, 480).is_err());
    assert!(LooperTimingSpec::new(48_000, 120_000, 4, 3, 480).is_err());
    assert!(LooperTimingSpec::new(48_000, 120_000, 4, 4, 0).is_err());
}

#[test]
fn bar_quantization_snaps_beat_half_bar_and_bar() {
    let timing = default_timing();
    assert_eq!(timing.frames_per_beat(), 24_000);
    assert_eq!(timing.frames_per_half_bar(), 48_000);
    assert_eq!(timing.frames_per_bar(), 96_000);

    assert_eq!(timing.snap_frame(10_000, QuantizeMode::Immediate), 10_000);
    assert_eq!(timing.snap_frame(10_000, QuantizeMode::NextBeat), 24_000);
    assert_eq!(timing.snap_frame(24_000, QuantizeMode::NextBeat), 24_000);
    assert_eq!(timing.snap_frame(25_000, QuantizeMode::NextHalfBar), 48_000);
    assert_eq!(timing.snap_frame(25_000, QuantizeMode::NextBar), 96_000);
    assert_eq!(timing.bar_index_of(96_000), 1);
}

#[test]
fn register_track_and_duplicate_rejection() {
    let mut sync = default_sync(LooperSyncConfig::default());
    let track_id = LooperTrackId(1);
    let registered = sync.register_track(track_id, 2, true, OverdubBlendPolicy::balanced());
    assert!(registered.is_ok());

    let duplicate = sync.register_track(track_id, 2, true, OverdubBlendPolicy::balanced());
    assert_eq!(
        duplicate,
        Err(LooperSyncError::TrackAlreadyExists(track_id))
    );

    let invalid_bars =
        sync.register_track(LooperTrackId(2), 0, true, OverdubBlendPolicy::balanced());
    assert_eq!(invalid_bars, Err(LooperSyncError::InvalidBaseBars(0)));
}

#[test]
fn overdub_commit_and_layer_limit_enforcement() {
    let config = LooperSyncConfig {
        max_layers_per_track: 2,
        ..LooperSyncConfig::default()
    };
    let mut sync = default_sync(config);
    let tid = LooperTrackId(10);
    assert!(
        sync.register_track(tid, 1, true, OverdubBlendPolicy::balanced())
            .is_ok()
    );

    let action = sync.schedule_overdub_commit(
        tid,
        12_000,
        QuantizeMode::NextBar,
        OverdubBlendPolicy::balanced(),
        450,
        "吉他叠录".to_string(),
    );
    assert!(action.is_ok());

    let early = sync.advance_to_frame(50_000);
    assert!(early.is_empty());

    let applied = sync.advance_to_frame(96_000);
    assert_eq!(applied.len(), 1);
    assert!(matches!(
        applied[0],
        AppliedLooperEvent::OverdubCommitted {
            track_id,
            applied_frame: 96_000,
            ..
        } if track_id == tid
    ));

    let blocked = sync.schedule_overdub_commit(
        tid,
        97_000,
        QuantizeMode::NextBar,
        OverdubBlendPolicy::balanced(),
        300,
        "超限叠录".to_string(),
    );
    assert_eq!(
        blocked,
        Err(LooperSyncError::LayerLimitReached {
            track_id: tid,
            limit: 2,
        })
    );
}

#[test]
fn overdub_feedback_decay_and_headroom_diagnostic() {
    let mut sync = default_sync(LooperSyncConfig::default());
    let tid = LooperTrackId(2);
    let hot_policy = OverdubBlendPolicy {
        feedback_permille: 1_000,
        input_gain_permille: 1_000,
        max_peak_permille: 900,
    };
    assert!(sync.register_track(tid, 1, true, hot_policy).is_ok());
    assert!(
        sync.schedule_overdub_commit(
            tid,
            0,
            QuantizeMode::Immediate,
            hot_policy,
            500,
            "高增益叠录".to_string(),
        )
        .is_ok()
    );

    let events = sync.advance_to_frame(0);
    assert_eq!(events.len(), 1);
    assert!(matches!(
        events[0],
        AppliedLooperEvent::OverdubCommitted {
            headroom_warning: true,
            estimated_peak_permille: 1_100,
            ..
        }
    ));

    let diags = sync.verify_invariants();
    assert!(
        diags
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Warning)
    );
}

#[test]
fn multiply_bar_aligned_extension_and_invalid_factor() {
    let config = LooperSyncConfig {
        max_multiply_factor: 4,
        ..LooperSyncConfig::default()
    };
    let mut sync = default_sync(config);
    let tid = LooperTrackId(3);
    assert!(
        sync.register_track(tid, 2, true, OverdubBlendPolicy::balanced())
            .is_ok()
    );

    let bad = sync.schedule_multiply(tid, 0, QuantizeMode::NextBar, 8, "非法倍增".to_string());
    assert_eq!(
        bad,
        Err(LooperSyncError::InvalidMultiplyFactor {
            requested: 8,
            max_allowed: 4,
        })
    );

    assert!(
        sync.schedule_multiply(
            tid,
            10_000,
            QuantizeMode::NextBar,
            3,
            "三倍扩展".to_string()
        )
        .is_ok()
    );
    let events = sync.advance_to_frame(96_000);
    assert_eq!(events.len(), 1);
    assert!(matches!(
        events[0],
        AppliedLooperEvent::MultiplyApplied {
            previous_factor: 1,
            new_factor: 3,
            new_length_frames: 576_000,
            ..
        }
    ));

    let track = sync.track(tid);
    assert!(track.is_some());
    if let Some(t) = track {
        assert_eq!(t.cycle_factor, 3);
        assert_eq!(t.effective_bars(), 6);
        assert_eq!(t.phase_in_loop(576_000 + 123), 123);
    }
}

#[test]
fn quantized_undo_waits_until_bar_boundary_then_reverts_overdub() {
    let mut sync = default_sync(LooperSyncConfig::default());
    let tid = LooperTrackId(4);
    assert!(
        sync.register_track(tid, 1, true, OverdubBlendPolicy::balanced())
            .is_ok()
    );
    assert!(
        sync.schedule_overdub_commit(
            tid,
            0,
            QuantizeMode::Immediate,
            OverdubBlendPolicy::balanced(),
            400,
            "键盘和弦".to_string(),
        )
        .is_ok()
    );
    sync.advance_to_frame(0);

    assert!(
        sync.schedule_undo(tid, 5_000, QuantizeMode::NextBar, UndoScope::TrackOnly)
            .is_ok()
    );

    assert!(sync.advance_to_frame(95_999).is_empty());
    if let Some(t) = sync.track(tid) {
        assert_eq!(t.active_layer_count(), 2);
    }

    let undo_events = sync.advance_to_frame(96_000);
    assert_eq!(undo_events.len(), 1);
    assert!(matches!(
        undo_events[0],
        AppliedLooperEvent::UndoExecuted {
            applied_frame: 96_000,
            ..
        }
    ));

    if let Some(t) = sync.track(tid) {
        assert_eq!(t.active_layer_count(), 1);
        assert_eq!(t.estimated_peak_permille, 600);
        assert!(
            t.layers
                .iter()
                .any(|l| { l.kind == LoopLayerKind::Overdub && l.status == LayerStatus::Undone })
        );
    }
}

#[test]
fn quantized_undo_and_redo_for_multiply_restores_cycle_factor() {
    let mut sync = default_sync(LooperSyncConfig::default());
    let tid = LooperTrackId(5);
    assert!(
        sync.register_track(tid, 1, true, OverdubBlendPolicy::balanced())
            .is_ok()
    );
    assert!(
        sync.schedule_multiply(tid, 0, QuantizeMode::Immediate, 4, "四倍扩展".to_string())
            .is_ok()
    );
    sync.advance_to_frame(0);

    assert!(
        sync.schedule_undo(tid, 0, QuantizeMode::Immediate, UndoScope::TrackOnly)
            .is_ok()
    );
    sync.advance_to_frame(0);
    if let Some(t) = sync.track(tid) {
        assert_eq!(t.cycle_factor, 1);
        assert_eq!(t.current_length_frames, 96_000);
    }

    assert!(
        sync.schedule_redo(tid, 10_000, QuantizeMode::NextBar, UndoScope::TrackOnly)
            .is_ok()
    );
    sync.advance_to_frame(96_000);
    if let Some(t) = sync.track(tid) {
        assert_eq!(t.cycle_factor, 4);
        assert_eq!(t.current_length_frames, 384_000);
    }
}

#[test]
fn new_mutation_clears_redo_stack() {
    let mut sync = default_sync(LooperSyncConfig::default());
    let tid = LooperTrackId(6);
    assert!(
        sync.register_track(tid, 1, true, OverdubBlendPolicy::balanced())
            .is_ok()
    );
    assert!(
        sync.schedule_overdub_commit(
            tid,
            0,
            QuantizeMode::Immediate,
            OverdubBlendPolicy::balanced(),
            300,
            "第一次叠录".to_string(),
        )
        .is_ok()
    );
    sync.advance_to_frame(0);

    assert!(
        sync.schedule_undo(tid, 0, QuantizeMode::Immediate, UndoScope::TrackOnly)
            .is_ok()
    );
    sync.advance_to_frame(0);
    if let Some(t) = sync.track(tid) {
        assert_eq!(t.redo_stack.len(), 1);
    }

    assert!(
        sync.schedule_overdub_commit(
            tid,
            0,
            QuantizeMode::Immediate,
            OverdubBlendPolicy::balanced(),
            200,
            "新叠录覆盖重做栈".to_string(),
        )
        .is_ok()
    );
    sync.advance_to_frame(0);
    assert_eq!(
        sync.schedule_redo(tid, 0, QuantizeMode::Immediate, UndoScope::TrackOnly),
        Err(LooperSyncError::RedoStackEmpty(tid))
    );
}

#[test]
fn cancel_pending_quantized_action_before_due_frame() {
    let mut sync = default_sync(LooperSyncConfig::default());
    let tid = LooperTrackId(7);
    assert!(
        sync.register_track(tid, 1, true, OverdubBlendPolicy::balanced())
            .is_ok()
    );

    let scheduled = sync.schedule_overdub_commit(
        tid,
        1_000,
        QuantizeMode::NextBar,
        OverdubBlendPolicy::balanced(),
        250,
        "待取消叠录".to_string(),
    );
    assert!(scheduled.is_ok());
    if let Ok(action_id) = scheduled {
        assert_eq!(sync.pending_count(), 1);
        assert!(sync.cancel_pending(action_id).is_ok());
        assert_eq!(sync.pending_count(), 0);
        assert_eq!(
            sync.cancel_pending(action_id),
            Err(LooperSyncError::PendingActionNotFound(action_id))
        );
    }

    assert!(sync.advance_to_frame(96_000).is_empty());
}

#[test]
fn multi_track_bar_phase_sync_and_invariant_verification() {
    let mut sync = default_sync(LooperSyncConfig::default());
    let t1 = LooperTrackId(1);
    let t2 = LooperTrackId(2);
    assert!(
        sync.register_track(t1, 1, true, OverdubBlendPolicy::balanced())
            .is_ok()
    );
    assert!(
        sync.register_track(t2, 2, true, OverdubBlendPolicy::balanced())
            .is_ok()
    );

    for tid in [t1, t2] {
        assert!(
            sync.schedule_overdub_commit(
                tid,
                0,
                QuantizeMode::Immediate,
                OverdubBlendPolicy::balanced(),
                200,
                "同步叠录".to_string(),
            )
            .is_ok()
        );
    }
    sync.advance_to_frame(0);

    assert!(
        sync.schedule_undo(t1, 0, QuantizeMode::NextBar, UndoScope::AllSyncedTracks)
            .is_ok()
    );
    let events = sync.advance_to_frame(96_000);
    assert_eq!(events.len(), 2);

    let diags = sync.verify_invariants();
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].severity, DiagnosticSeverity::Info);
}

#[test]
fn chinese_error_and_diagnostic_messages_present() {
    let err = LooperSyncError::UndoStackEmpty(LooperTrackId(9));
    let msg = format!("{}", err);
    assert!(msg.contains("循环轨道"));
    assert!(msg.contains("撤销"));

    let sync = default_sync(LooperSyncConfig::default());
    let diags = sync.verify_invariants();
    assert!(!diags.is_empty());
    assert!(diags[0].message.contains("校验"));
}
