use super::*;

type TestResult = Result<(), String>;

fn to_err<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

#[test]
fn test_six_state_transition_matrix_and_labels() -> TestResult {
    let states = [
        LooperState::Idle,
        LooperState::Record,
        LooperState::Play,
        LooperState::Overdub,
        LooperState::Mute,
        LooperState::Clear,
    ];
    for (idx, state) in states.iter().enumerate() {
        assert_eq!(usize::from(state.code_id()), idx);
        assert!(!state.as_zh_label().is_empty());
    }
    assert!(LooperState::Idle.can_transition_to(LooperState::Record));
    assert!(!LooperState::Idle.can_transition_to(LooperState::Play));
    assert!(!LooperState::Idle.can_transition_to(LooperState::Overdub));
    assert!(LooperState::Record.can_transition_to(LooperState::Play));
    assert!(LooperState::Record.can_transition_to(LooperState::Overdub));
    assert!(LooperState::Play.can_transition_to(LooperState::Mute));
    assert!(LooperState::Mute.can_transition_to(LooperState::Play));
    assert!(!LooperState::Mute.can_transition_to(LooperState::Overdub));
    assert!(LooperState::Clear.can_transition_to(LooperState::Idle));
    assert!(LooperState::Clear.can_transition_to(LooperState::Record));
    Ok(())
}

#[test]
fn test_config_validation_rejects_invalid_parameters() -> TestResult {
    let mut bad_sr = LooperSpecConfig::default_spec();
    bad_sr.sample_rate_hz = 4_000;
    assert!(matches!(
        bad_sr.validate(),
        Err(LooperSpecError::InvalidSampleRate(4_000))
    ));

    let mut bad_ts = LooperSpecConfig::default_spec();
    bad_ts.time_signature = TimeSignature {
        numerator: 4,
        denominator: 3,
    };
    assert!(matches!(
        bad_ts.validate(),
        Err(LooperSpecError::InvalidTimeSignature(4, 3))
    ));

    let mut bad_bounds = LooperSpecConfig::default_spec();
    bad_bounds.tempo_bounds.min_bpm = 190.0;
    assert!(matches!(
        bad_bounds.validate(),
        Err(LooperSpecError::InvalidTempoBounds(_, _, _))
    ));

    let mut bad_len = LooperSpecConfig::default_spec();
    bad_len.min_loop_samples = bad_len.max_loop_samples;
    assert!(matches!(
        bad_len.validate(),
        Err(LooperSpecError::LoopLengthOutOfRange(_, _, _))
    ));

    let mut bad_fb = LooperSpecConfig::default_spec();
    bad_fb.feedback.decay_db_per_cycle = 1.5;
    assert!(matches!(
        bad_fb.validate(),
        Err(LooperSpecError::InvalidFeedbackConfig(_))
    ));

    let mut bad_fade = LooperSpecConfig::default_spec();
    bad_fade.crossfade.fade_samples = 4;
    assert!(matches!(
        bad_fade.validate(),
        Err(LooperSpecError::InvalidCrossfadeConfig(_))
    ));

    let mut bad_pedal = LooperSpecConfig::default_spec();
    bad_pedal.footswitch.long_press_threshold_ms = bad_pedal.footswitch.double_tap_window_ms;
    assert!(matches!(
        bad_pedal.validate(),
        Err(LooperSpecError::InvalidFootswitchTiming(_))
    ));
    Ok(())
}

#[test]
fn test_reverse_host_bpm_inference_exact_and_octave_folding() -> TestResult {
    let ts = TimeSignature::four_four();
    let bounds = HostTempoBounds::default_live_stage();

    let res = infer_host_bpm_from_first_track(192_000, 48_000, ts, bounds, None).map_err(to_err)?;
    assert!((res.inferred_bpm - 120.0).abs() < 0.15);
    assert!((res.candidate_bars - 2.0).abs() < 1e-6);
    assert!((res.candidate_beats - 8.0).abs() < 1e-6);
    assert!(res.rounding_residual_ms < 1.0);
    assert!(res.confidence_score > 0.85);
    assert!(res.candidates_evaluated >= 4);

    let waltz_ts = TimeSignature {
        numerator: 3,
        denominator: 4,
    };
    let waltz_res = infer_host_bpm_from_first_track(384_000, 48_000, waltz_ts, bounds, Some(90.0))
        .map_err(to_err)?;
    assert!((waltz_res.inferred_bpm - 90.0).abs() < 0.15);

    let err_zero = infer_host_bpm_from_first_track(0, 48_000, ts, bounds, None);
    assert!(matches!(
        err_zero,
        Err(LooperSpecError::ReverseTempoInferenceFailed(_))
    ));
    Ok(())
}

#[test]
fn test_seam_crossfade_curves_and_click_guard() -> TestResult {
    let mut cfg = CrossfadeContractConfig::default_click_free();
    for curve in [
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::Linear,
        CrossfadeCurve::SCurve,
    ] {
        assert!(!curve.as_zh_label().is_empty());
        cfg.curve = curve;
        let eval = evaluate_seam_crossfade(cfg, 96_000, 0.45, -0.45).map_err(to_err)?;
        assert!(eval.click_free_verified);
        assert!(eval.post_fade_max_step <= cfg.max_seam_step_delta);
        if curve == CrossfadeCurve::EqualPower {
            assert!((eval.midpoint_energy_sum - 1.0).abs() < 1e-6);
        }
    }

    let mut strict_cfg = CrossfadeContractConfig::default_click_free();
    strict_cfg.fade_samples = 8;
    strict_cfg.max_seam_step_delta = 0.02;
    let err = evaluate_seam_crossfade(strict_cfg, 96_000, 0.9, -0.9);
    assert!(matches!(
        err,
        Err(LooperSpecError::SeamDiscontinuityExceeded(_, _))
    ));

    let too_short =
        evaluate_seam_crossfade(CrossfadeContractConfig::default_click_free(), 200, 0.1, 0.1);
    assert!(matches!(
        too_short,
        Err(LooperSpecError::InvalidCrossfadeConfig(_))
    ));
    Ok(())
}

#[test]
fn test_feedback_decay_projection_and_modes() -> TestResult {
    let cfg = FeedbackDecayConfig::default_tape_decay();
    let proj = cfg.project_decay(10).map_err(to_err)?;
    assert!(proj.runaway_protected);
    assert!(!proj.reached_floor);
    assert!((proj.gain_db_after_cycles - (-15.0)).abs() < 0.05);
    let half_life = proj
        .half_life_cycles
        .ok_or_else(|| "缺失半衰周期".to_string())?;
    assert!((half_life - 4.0137).abs() < 0.05);
    let floor_cycles = proj
        .cycles_to_floor
        .ok_or_else(|| "缺失底噪衰减周期".to_string())?;
    assert_eq!(floor_cycles, 40);

    let deep = cfg.project_decay(45).map_err(to_err)?;
    assert!(deep.reached_floor);

    assert!(!FeedbackDecayMode::Off.applies_in_state(LooperState::Overdub));
    assert!(FeedbackDecayMode::OverdubOnly.applies_in_state(LooperState::Overdub));
    assert!(!FeedbackDecayMode::OverdubOnly.applies_in_state(LooperState::Play));
    assert!(FeedbackDecayMode::PlayAndOverdub.applies_in_state(LooperState::Play));
    Ok(())
}

#[test]
fn test_overdub_layer_stack_undo_redo_and_branch_truncation() -> TestResult {
    let mut stack = OverdubLayerStack::new(4).map_err(to_err)?;
    assert!(!stack.has_base_track());
    assert!(matches!(
        stack.undo(),
        Err(LooperSpecError::BaseTrackMissing)
    ));

    let base_id = stack.push_base_track(0, 0.8, "首轨吉他").map_err(to_err)?;
    assert_eq!(base_id, 1);
    assert!(matches!(stack.undo(), Err(LooperSpecError::NothingToUndo)));

    let l2 = stack
        .commit_overdub_layer(96_000, 1, 0.6, 0.9, "叠录贝斯")
        .map_err(to_err)?;
    let l3 = stack
        .commit_overdub_layer(192_000, 2, 0.5, 0.85, "叠录合成器")
        .map_err(to_err)?;
    assert_eq!(l2.active_layer_count, 2);
    assert_eq!(l3.active_layer_count, 3);
    assert!(stack.can_undo());
    assert!(!stack.can_redo());

    let undone = stack.undo().map_err(to_err)?;
    assert_eq!(undone, l3.committed_layer_id);
    assert_eq!(stack.active_count(), 2);
    assert_eq!(stack.redo_count(), 1);
    assert_eq!(stack.undo_operations, 1);

    let redone = stack.redo().map_err(to_err)?;
    assert_eq!(redone, l3.committed_layer_id);
    assert_eq!(stack.active_count(), 3);
    assert_eq!(stack.redo_operations, 1);

    stack.undo().map_err(to_err)?;
    let branch = stack
        .commit_overdub_layer(288_000, 1, 0.55, 0.9, "新分支主音")
        .map_err(to_err)?;
    assert_eq!(branch.truncated_redo_layers, 1);
    assert!(!stack.can_redo());

    stack
        .set_layer_muted(l2.committed_layer_id, true)
        .map_err(to_err)?;
    assert!(matches!(
        stack.set_layer_muted(999, true),
        Err(LooperSpecError::LayerNotFound(999))
    ));
    let summary = stack.summary();
    assert_eq!(summary.active_count, 3);
    assert_eq!(
        summary.visibility_by_id.get(&l2.committed_layer_id),
        Some(&false)
    );
    assert!(summary.composite_linear_peak > 0.0);
    Ok(())
}

#[test]
fn test_footswitch_decoder_single_double_long_and_debounce() -> TestResult {
    let cfg = FootswitchTimingConfig::default_stage_pedal();
    let mut dec = FootswitchDecoder::new(cfg).map_err(to_err)?;

    assert_eq!(
        dec.feed(FootswitchRawEvent::Press { timestamp_ms: 100 })
            .map_err(to_err)?,
        None
    );
    assert!(dec.is_pressed);
    assert_eq!(
        dec.feed(FootswitchRawEvent::Release { timestamp_ms: 110 })
            .map_err(to_err)?,
        None
    );
    assert!(dec.is_pressed);
    assert_eq!(
        dec.feed(FootswitchRawEvent::Release { timestamp_ms: 150 })
            .map_err(to_err)?,
        None
    );
    assert!(!dec.is_pressed);
    assert!(dec.has_pending_tap());
    assert_eq!(
        dec.feed(FootswitchRawEvent::Tick { timestamp_ms: 430 })
            .map_err(to_err)?,
        Some(FootswitchGesture::SingleTap)
    );

    assert_eq!(
        dec.feed(FootswitchRawEvent::Press { timestamp_ms: 600 })
            .map_err(to_err)?,
        None
    );
    assert_eq!(
        dec.feed(FootswitchRawEvent::Release { timestamp_ms: 650 })
            .map_err(to_err)?,
        None
    );
    assert_eq!(
        dec.feed(FootswitchRawEvent::Press { timestamp_ms: 720 })
            .map_err(to_err)?,
        None
    );
    assert_eq!(
        dec.feed(FootswitchRawEvent::Release { timestamp_ms: 770 })
            .map_err(to_err)?,
        Some(FootswitchGesture::DoubleTap)
    );

    assert_eq!(
        dec.feed(FootswitchRawEvent::Press {
            timestamp_ms: 1_000
        })
        .map_err(to_err)?,
        None
    );
    assert_eq!(
        dec.feed(FootswitchRawEvent::Tick {
            timestamp_ms: 1_650
        })
        .map_err(to_err)?,
        Some(FootswitchGesture::LongPress)
    );
    assert_eq!(
        dec.feed(FootswitchRawEvent::Release {
            timestamp_ms: 1_750
        })
        .map_err(to_err)?,
        None
    );

    let back_err = dec.feed(FootswitchRawEvent::Tick {
        timestamp_ms: 1_700,
    });
    assert!(matches!(
        back_err,
        Err(LooperSpecError::NonMonotonicTimestamp(1_750, 1_700))
    ));
    Ok(())
}

#[test]
fn test_quantized_trigger_alignment_and_footswitch_commands() -> TestResult {
    for grid in [
        QuantizeGrid::Immediate,
        QuantizeGrid::Beat,
        QuantizeGrid::Bar,
        QuantizeGrid::LoopCycle,
    ] {
        assert!(!grid.as_zh_label().is_empty());
        assert!(grid.code_id() <= 3);
    }

    let beat_sched = compute_quantized_trigger_sample(
        QuantizeGrid::Beat,
        10_000,
        0,
        Some(192_000),
        Some(24_000),
        Some(96_000),
    );
    assert_eq!(beat_sched, 24_000);

    let bar_sched = compute_quantized_trigger_sample(
        QuantizeGrid::Bar,
        100_000,
        0,
        Some(192_000),
        Some(24_000),
        Some(96_000),
    );
    assert_eq!(bar_sched, 192_000);

    assert_eq!(
        resolve_footswitch_command(
            LooperState::Record,
            FootswitchGesture::SingleTap,
            false,
            false,
            FirstTrackFinishMode::TransitionToOverdub
        ),
        FootswitchCommand::FinishFirstRecordToOverdub
    );
    assert_eq!(
        resolve_footswitch_command(
            LooperState::Play,
            FootswitchGesture::LongPress,
            true,
            false,
            FirstTrackFinishMode::TransitionToPlay
        ),
        FootswitchCommand::UndoLastLayer
    );
    Ok(())
}

#[test]
fn test_live_looper_engine_full_lifecycle_quantized_overdub_decay_and_clear() -> TestResult {
    let mut cfg = LooperSpecConfig::default_spec();
    cfg.feedback.mode = FeedbackDecayMode::OverdubOnly;
    cfg.feedback.decay_db_per_cycle = -2.0;
    cfg.footswitch.default_quantize = QuantizeGrid::Bar;

    let mut engine = LiveLooperEngine::new(cfg).map_err(to_err)?;
    assert_eq!(engine.state, LooperState::Idle);
    assert_eq!(engine.config.sample_rate_hz, 48_000);
    engine.validate_invariants().map_err(to_err)?;

    engine
        .dispatch_command(FootswitchCommand::StartFirstRecord, None)
        .map_err(to_err)?;
    assert_eq!(engine.state, LooperState::Record);

    engine.advance_samples(192_000).map_err(to_err)?;
    engine
        .finish_first_track_record(LooperState::Play, 0.2, -0.2, 0.8)
        .map_err(to_err)?;
    assert_eq!(engine.state, LooperState::Play);
    assert_eq!(engine.loop_length_samples, Some(192_000));
    assert!(engine.inferred_tempo.is_some());
    assert!(engine.last_seam_eval.is_some());

    engine.advance_samples(10_000).map_err(to_err)?;
    engine
        .dispatch_command(FootswitchCommand::ToggleOverdub, Some(QuantizeGrid::Bar))
        .map_err(to_err)?;
    assert_eq!(engine.state, LooperState::Play);
    let pending = engine
        .pending_transition
        .as_ref()
        .ok_or_else(|| "应存在小节量化待执行迁移".to_string())?;
    assert_eq!(pending.target_state, LooperState::Overdub);
    assert_eq!(pending.scheduled_sample, 192_000 + 96_000);

    let adv_to_overdub = engine.advance_samples(86_000).map_err(to_err)?;
    assert_eq!(adv_to_overdub.current_state, LooperState::Overdub);
    assert_eq!(adv_to_overdub.executed_transitions.len(), 1);
    assert!(engine.pending_transition.is_none());

    let adv_overdub_cycle = engine.advance_samples(192_000).map_err(to_err)?;
    assert_eq!(adv_overdub_cycle.completed_loop_cycles, 1);
    assert_eq!(adv_overdub_cycle.feedback_decay_applied_cycles, 1);
    assert_eq!(engine.total_completed_cycles, 1);
    assert!(engine.layer_stack.active_layers()[0].feedback_gain_applied < 1.0);

    engine
        .dispatch_command(
            FootswitchCommand::ToggleOverdub,
            Some(QuantizeGrid::Immediate),
        )
        .map_err(to_err)?;
    assert_eq!(engine.state, LooperState::Play);
    assert_eq!(engine.layer_stack.active_count(), 2);

    let undone_id = engine.layer_stack.undo().map_err(to_err)?;
    assert_eq!(engine.layer_stack.active_count(), 1);
    let redone_id = engine.layer_stack.redo().map_err(to_err)?;
    assert_eq!(undone_id, redone_id);
    assert_eq!(engine.layer_stack.active_count(), 2);

    engine
        .dispatch_command(FootswitchCommand::ToggleMute, Some(QuantizeGrid::LoopCycle))
        .map_err(to_err)?;
    assert!(engine.pending_transition.is_some());
    engine
        .dispatch_command(FootswitchCommand::CancelPendingTransition, None)
        .map_err(to_err)?;
    assert!(engine.pending_transition.is_none());

    let digest_before = engine.compute_state_digest();
    let diag = engine.diagnostics_snapshot();
    assert_eq!(diag.get("当前状态").map(String::as_str), Some("循环播放"));
    assert!(diag.contains_key("状态摘要FNV1A"));

    engine
        .dispatch_command(FootswitchCommand::TriggerClear, None)
        .map_err(to_err)?;
    assert_eq!(engine.state, LooperState::Idle);
    assert_eq!(engine.loop_length_samples, None);
    assert_eq!(engine.playhead_phase_samples, 0);
    assert_ne!(digest_before, engine.compute_state_digest());
    assert!(!engine.transition_history.is_empty());
    engine.validate_invariants().map_err(to_err)?;
    Ok(())
}

#[test]
fn test_footswitch_end_to_end_feed_and_chinese_error_display() -> TestResult {
    let mut engine = LiveLooperEngine::new(LooperSpecConfig::default_spec()).map_err(to_err)?;
    assert_eq!(
        engine
            .feed_footswitch_event(FootswitchRawEvent::Press { timestamp_ms: 10 }, None)
            .map_err(to_err)?,
        None
    );
    assert_eq!(
        engine
            .feed_footswitch_event(FootswitchRawEvent::Release { timestamp_ms: 60 }, None)
            .map_err(to_err)?,
        None
    );
    let cmd = engine
        .feed_footswitch_event(FootswitchRawEvent::Tick { timestamp_ms: 360 }, None)
        .map_err(to_err)?;
    assert_eq!(cmd, Some(FootswitchCommand::StartFirstRecord));
    assert_eq!(engine.state, LooperState::Record);
    assert_eq!(engine.transport_sample, 0);

    let err_msg =
        LooperSpecError::IllegalStateTransition(LooperState::Idle, LooperState::Play).to_string();
    assert!(err_msg.contains("非法状态迁移"));
    assert!(err_msg.contains("空闲待机"));
    assert!(err_msg.contains("循环播放"));
    Ok(())
}
