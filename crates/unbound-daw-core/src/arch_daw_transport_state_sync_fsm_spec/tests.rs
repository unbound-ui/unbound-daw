use super::{
    AuditCategory, BatchCommand, ClockLockState, CrossfadeCurve, CrossfadeWindow,
    ExternalClockConfig, ExternalClockSource, LoopRegion, PreRollTarget, PunchRegion,
    TransportError, TransportState, TransportStateSyncEngine, TransportTransactionBatch,
    TransportTrigger,
};

fn build_engine() -> TransportStateSyncEngine {
    match TransportStateSyncEngine::new(48000, 64) {
        Ok(engine) => engine,
        Err(err) => {
            assert!(false, "初始化引擎失败：{}", err);
            loop {}
        }
    }
}

#[test]
fn test_fsm_legal_transitions_and_illegal_guards() {
    let mut engine = build_engine();
    assert_eq!(engine.snapshot().state, TransportState::Stopped);
    assert!(engine.can_transition(TransportState::Stopped, TransportTrigger::Play));
    assert!(!engine.can_transition(TransportState::Stopped, TransportTrigger::EnterPunchIn));

    let stopped_triggers = engine.legal_triggers_for(TransportState::Stopped);
    assert!(stopped_triggers.contains(&TransportTrigger::Play));
    assert!(stopped_triggers.contains(&TransportTrigger::StartPreRoll));
    assert!(!stopped_triggers.contains(&TransportTrigger::Resume));

    let illegal = engine.apply_trigger(TransportTrigger::Pause);
    assert!(matches!(
        illegal,
        Err(TransportError::IllegalTransition {
            from: TransportState::Stopped,
            trigger: TransportTrigger::Pause
        })
    ));

    let unarm_record = engine.apply_trigger(TransportTrigger::Record);
    assert_eq!(unarm_record, Err(TransportError::RecordArmRequired));

    let unconfigured_preroll = engine.apply_trigger(TransportTrigger::StartPreRoll);
    assert_eq!(
        unconfigured_preroll,
        Err(TransportError::PreRollNotConfigured)
    );

    assert!(engine.apply_trigger(TransportTrigger::Play).is_ok());
    assert_eq!(engine.snapshot().state, TransportState::Playing);

    let punch_without_arm = engine.apply_trigger(TransportTrigger::EnterPunchIn);
    assert_eq!(punch_without_arm, Err(TransportError::RecordArmRequired));

    assert!(engine.apply_trigger(TransportTrigger::Pause).is_ok());
    assert_eq!(engine.snapshot().state, TransportState::Paused);
    assert!(engine.apply_trigger(TransportTrigger::Resume).is_ok());
    assert_eq!(engine.snapshot().state, TransportState::Playing);

    assert!(engine.apply_trigger(TransportTrigger::BeginLocate).is_ok());
    assert_eq!(engine.snapshot().state, TransportState::Locating);
    assert!(
        engine
            .apply_trigger(TransportTrigger::CompleteLocate)
            .is_ok()
    );
    assert_eq!(engine.snapshot().state, TransportState::Playing);

    assert!(engine.apply_trigger(TransportTrigger::Stop).is_ok());
    assert_eq!(engine.snapshot().state, TransportState::Stopped);
}

#[test]
fn test_lock_free_double_buffer_sync_and_coalescing() {
    let mut engine = build_engine();
    let mut audio_last_seen = 1u64;
    assert!(!engine.bridge().has_pending_audio_sync());

    assert!(engine.apply_trigger(TransportTrigger::Play).is_ok());
    assert!(
        engine
            .seek_with_crossfade(4096, 128, CrossfadeCurve::EqualPower)
            .is_ok()
    );
    assert!(engine.apply_trigger(TransportTrigger::Pause).is_ok());

    assert_eq!(engine.bridge().published_generation(), 4);
    assert_eq!(engine.bridge().audio_acknowledged_generation(), 1);
    assert!(engine.bridge().has_pending_audio_sync());

    let (snap, obs) = engine.poll_audio_thread(&mut audio_last_seen);
    assert_eq!(snap.generation, 4);
    assert_eq!(snap.state, TransportState::Paused);
    assert_eq!(snap.sample_position, 4096);
    assert!(obs.updated);
    assert_eq!(obs.coalesced_generations, 2);
    assert_eq!(audio_last_seen, 4);
    assert!(!engine.bridge().has_pending_audio_sync());

    let (_, obs_second) = engine.poll_audio_thread(&mut audio_last_seen);
    assert!(!obs_second.updated);
    assert_eq!(obs_second.coalesced_generations, 0);
}

#[test]
fn test_seek_crossfade_window_curves_and_progression() {
    let linear = match CrossfadeWindow::new(1000, 5000, 100, CrossfadeCurve::Linear) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "创建线性淡变失败：{}", err);
            return;
        }
    };
    let (l_out, l_in) = linear.gains_at_offset(25);
    assert!((l_out - 0.75).abs() < 1e-9);
    assert!((l_in - 0.25).abs() < 1e-9);

    let eq = match CrossfadeWindow::new(1000, 5000, 100, CrossfadeCurve::EqualPower) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "创建等功率淡变失败：{}", err);
            return;
        }
    };
    let (e_out, e_in) = eq.gains_at_offset(50);
    assert!((e_out * e_out + e_in * e_in - 1.0).abs() < 1e-9);

    let mut scurve = match CrossfadeWindow::new(0, 2048, 64, CrossfadeCurve::SCurve) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "创建平滑曲线淡变失败：{}", err);
            return;
        }
    };
    let (s_out, s_in) = scurve.gains_at_offset(32);
    assert!((s_out - 0.5).abs() < 1e-9);
    assert!((s_in - 0.5).abs() < 1e-9);
    assert_eq!(scurve.advance(40), 40);
    assert!(!scurve.is_finished());
    assert_eq!(scurve.advance(40), 24);
    assert!(scurve.is_finished());

    assert!(matches!(
        CrossfadeWindow::new(0, 100, 0, CrossfadeCurve::Linear),
        Err(TransportError::InvalidCrossfadeLength {
            requested_samples: 0,
            ..
        })
    ));
}

#[test]
fn test_loop_wrap_sample_accurate_multi_segment_alignment() {
    let mut engine = build_engine();
    let batch = TransportTransactionBatch {
        batch_id: 101,
        expected_generation: engine.snapshot().generation,
        commands: vec![
            BatchCommand::ConfigureLoop(LoopRegion {
                start_sample: 1000,
                end_sample: 1128,
                enabled: true,
                boundary_crossfade_samples: 32,
            }),
            BatchCommand::SeekTo {
                target_sample: 1100,
                crossfade_samples: 0,
                curve: CrossfadeCurve::Linear,
            },
            BatchCommand::Trigger(TransportTrigger::Play),
        ],
    };
    assert!(engine.execute_transaction_batch(&batch).is_ok());

    let schedule = match engine.advance_audio_block(256) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "推进音频块失败：{}", err);
            return;
        }
    };
    assert_eq!(schedule.segments.len(), 3);
    assert_eq!(schedule.segments[0].start_sample, 1100);
    assert_eq!(schedule.segments[0].end_sample, 1128);
    assert_eq!(schedule.segments[0].frame_count, 28);
    assert_eq!(schedule.segments[1].start_sample, 1000);
    assert_eq!(schedule.segments[1].end_sample, 1128);
    assert_eq!(schedule.segments[1].frame_count, 128);
    assert!(schedule.segments[1].crossfade_active);
    assert_eq!(schedule.segments[2].start_sample, 1000);
    assert_eq!(schedule.segments[2].end_sample, 1100);
    assert_eq!(schedule.segments[2].frame_count, 100);
    assert_eq!(schedule.loop_wraps.len(), 2);
    assert_eq!(schedule.loop_wraps[0].buffer_offset, 28);
    assert!(schedule.loop_wraps[0].crossfade_triggered);
    assert_eq!(schedule.loop_wraps[1].buffer_offset, 156);
    assert_eq!(schedule.final_sample_position, 1100);
}

#[test]
fn test_preroll_and_punch_in_out_exact_block_splitting() {
    let mut engine = build_engine();
    let batch = TransportTransactionBatch {
        batch_id: 202,
        expected_generation: engine.snapshot().generation,
        commands: vec![
            BatchCommand::SetRecordArmed(true),
            BatchCommand::ConfigurePreRoll {
                pre_roll_samples: 64,
                target: PreRollTarget::Playing,
            },
            BatchCommand::ConfigurePunch(PunchRegion {
                punch_in_sample: 100,
                punch_out_sample: 180,
                enabled: true,
            }),
            BatchCommand::SeekTo {
                target_sample: 60,
                crossfade_samples: 0,
                curve: CrossfadeCurve::Linear,
            },
            BatchCommand::Trigger(TransportTrigger::StartPreRoll),
        ],
    };
    assert!(engine.execute_transaction_batch(&batch).is_ok());

    let schedule = match engine.advance_audio_block(256) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "推进预卷与插录块失败：{}", err);
            return;
        }
    };
    assert_eq!(schedule.segments.len(), 4);
    assert_eq!(schedule.segments[0].state, TransportState::PreRoll);
    assert_eq!(schedule.segments[0].frame_count, 64);
    assert_eq!(schedule.segments[1].state, TransportState::Playing);
    assert_eq!(schedule.segments[1].start_sample, 60);
    assert_eq!(schedule.segments[1].end_sample, 100);
    assert_eq!(schedule.segments[2].state, TransportState::PunchIn);
    assert_eq!(schedule.segments[2].start_sample, 100);
    assert_eq!(schedule.segments[2].end_sample, 180);
    assert_eq!(schedule.segments[3].state, TransportState::Playing);
    assert_eq!(schedule.segments[3].start_sample, 180);
    assert_eq!(schedule.segments[3].end_sample, 252);
    assert_eq!(schedule.final_state, TransportState::Playing);
    assert_eq!(schedule.remaining_pre_roll_samples, 0);
}

#[test]
fn test_atomic_batch_rollback_on_mid_failure_and_generation_conflict() {
    let mut engine = build_engine();
    let initial_snapshot = engine.snapshot();

    let failing_batch = TransportTransactionBatch {
        batch_id: 301,
        expected_generation: initial_snapshot.generation,
        commands: vec![
            BatchCommand::SetRecordArmed(true),
            BatchCommand::SeekTo {
                target_sample: 8192,
                crossfade_samples: 0,
                curve: CrossfadeCurve::Linear,
            },
            BatchCommand::ConfigureLoop(LoopRegion {
                start_sample: 500,
                end_sample: 510,
                enabled: true,
                boundary_crossfade_samples: 0,
            }),
        ],
    };
    let mid_err = engine.execute_transaction_batch(&failing_batch);
    assert!(matches!(
        mid_err,
        Err(TransportError::BatchCommandFailed {
            command_index: 2,
            ..
        })
    ));
    assert_eq!(engine.snapshot(), initial_snapshot);
    assert_eq!(
        engine.bridge().published_generation(),
        initial_snapshot.generation
    );

    let stale_batch = TransportTransactionBatch {
        batch_id: 302,
        expected_generation: initial_snapshot.generation + 99,
        commands: vec![BatchCommand::Trigger(TransportTrigger::Play)],
    };
    let conflict_err = engine.execute_transaction_batch(&stale_batch);
    assert_eq!(
        conflict_err,
        Err(TransportError::GenerationConflict {
            expected: initial_snapshot.generation + 99,
            actual: initial_snapshot.generation,
        })
    );
    assert_eq!(engine.snapshot(), initial_snapshot);
    assert_eq!(
        engine
            .audit_log()
            .category_count(AuditCategory::TransactionRolledBack),
        2
    );
}

#[test]
fn test_external_clock_slave_lock_phase_and_override_guard() {
    let mut engine = build_engine();
    let clock_cfg = ExternalClockConfig {
        source: ExternalClockSource::WordClock,
        slave_mode_enforced: true,
        max_phase_tolerance_samples: 4,
        max_drift_ppm: 25.0,
        lock_threshold_ticks: 2,
        max_holdover_ticks: 2,
    };
    let batch = TransportTransactionBatch {
        batch_id: 401,
        expected_generation: engine.snapshot().generation,
        commands: vec![BatchCommand::SetExternalClock(clock_cfg)],
    };
    assert!(engine.execute_transaction_batch(&batch).is_ok());
    assert_eq!(engine.clock_sync().lock_state, ClockLockState::Acquiring);

    let blocked = engine.apply_trigger(TransportTrigger::Play);
    assert_eq!(
        blocked,
        Err(TransportError::ExternalClockSlaveLocked {
            lock_state: ClockLockState::Acquiring
        })
    );

    assert_eq!(
        engine.ingest_external_clock_pulse(1, 5.0),
        Ok(ClockLockState::Acquiring)
    );
    assert_eq!(
        engine.ingest_external_clock_pulse(-2, 4.0),
        Ok(ClockLockState::Locked)
    );
    assert_eq!(
        engine.ingest_external_clock_pulse(10, 35.0),
        Ok(ClockLockState::DriftWarning)
    );
    assert_eq!(
        engine.ingest_missing_external_clock_pulse(),
        ClockLockState::Holdover
    );
    assert_eq!(
        engine.ingest_missing_external_clock_pulse(),
        ClockLockState::Lost
    );

    assert!(engine.apply_trigger(TransportTrigger::Play).is_ok());
    assert_eq!(engine.snapshot().state, TransportState::Playing);
}

#[test]
fn test_audit_log_bounded_eviction_and_chinese_error_messages() {
    let mut engine = match TransportStateSyncEngine::new(48000, 4) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建小容量审计引擎失败：{}", err);
            return;
        }
    };
    for _ in 0..5 {
        assert!(engine.apply_trigger(TransportTrigger::Play).is_ok());
        assert!(engine.apply_trigger(TransportTrigger::Stop).is_ok());
    }
    assert_eq!(engine.audit_log().len(), 4);
    assert!(!engine.audit_log().is_empty());
    assert_eq!(
        engine
            .audit_log()
            .category_count(AuditCategory::StateTransition),
        10
    );
    let recent = engine.audit_log().entries_since_generation(9);
    assert!(!recent.is_empty());
    let transitions = engine
        .audit_log()
        .entries_by_category(AuditCategory::StateTransition);
    assert!(!transitions.is_empty());

    let sample_errors = [
        TransportError::RecordArmRequired,
        TransportError::PreRollNotConfigured,
        TransportError::PunchRegionNotEnabled,
        TransportError::InvalidLoopRegion {
            start_sample: 100,
            end_sample: 50,
        },
        TransportError::LoopTooShort {
            actual_samples: 16,
            min_samples: 64,
        },
        TransportError::InvalidPunchRegion {
            punch_in_sample: 200,
            punch_out_sample: 100,
        },
        TransportError::CrossfadeExceedsLoopHalf {
            crossfade_samples: 80,
            loop_length_samples: 100,
        },
        TransportError::EmptyTransactionBatch,
        TransportError::InvalidClockConfig,
        TransportError::InternalClockCannotEnforceSlave,
        TransportError::InvalidClockMeasurement,
        TransportError::InvalidSampleRate { sample_rate_hz: 0 },
        TransportError::BlockWrapLimitExceeded { max_segments: 64 },
    ];
    for err in sample_errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}
