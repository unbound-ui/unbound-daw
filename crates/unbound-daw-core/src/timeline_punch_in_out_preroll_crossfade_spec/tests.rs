use super::*;

fn sample_tempo() -> Result<TempoMapSpec, String> {
    let sig = TimeSignature::new(4, 4).map_err(|e| format!("{e}"))?;
    TempoMapSpec::new(48_000, 120.0, sig)
        .map_err(|e| format!("{e}"))?
        .with_ppq(960)
        .map_err(|e| format!("{e}"))
}

fn sample_track(track_id: u32, armed: bool, monitor_mode: InputMonitorMode) -> TrackArmState {
    TrackArmState {
        track_id,
        armed,
        locked: false,
        frozen: false,
        muted: false,
        input_channel_count: 2,
        monitor_mode,
    }
}

fn sample_session_config(
    loop_enabled: bool,
    max_passes: u32,
) -> Result<PunchSessionConfig, String> {
    let tempo = sample_tempo()?;
    let bar = tempo.samples_per_bar();
    Ok(PunchSessionConfig {
        tempo,
        roll: RollMeasureSpec {
            pre_roll_bars: 2,
            post_roll_bars: 1,
            count_in_bars: 1,
            count_in_metronome_enabled: true,
            pre_roll_metronome_enabled: true,
        },
        punch: PunchRangeSpec {
            punch_in_sample: bar * 4,
            punch_out_sample: bar * 8,
            min_punch_samples: 1_024,
            project_end_sample: bar * 16,
        },
        loop_cycle: LoopCycleSpec {
            enabled: loop_enabled,
            loop_start_sample: bar * 3,
            loop_end_sample: bar * 9,
            max_passes,
            overdub_mode: OverdubMode::TakeLaneStack,
        },
        pre_record: PreRecordConfig {
            enabled: true,
            capacity_samples: 4_096,
            channels: 2,
            lookback_samples: 1_024,
            latency_offset_samples: 64,
        },
        crossfade: PunchCrossfadeSpec {
            punch_in_fade_samples: 480,
            punch_out_fade_samples: 480,
            loop_seam_fade_samples: 240,
            curve: CrossfadeCurve::EqualPowerSineCosine,
            in_alignment: CrossfadeAlignment::CenteredOnBoundary,
            out_alignment: CrossfadeAlignment::CenteredOnBoundary,
            clamp_to_half_punch: true,
        },
        monitor_declick_samples: 256,
    })
}

#[test]
fn tempo_and_bar_beat_tick_conversions() -> Result<(), String> {
    let tempo = sample_tempo()?;
    assert_eq!(tempo.samples_per_bar(), 96_000);
    assert_eq!(tempo.bars_to_samples(2), 192_000);
    assert_eq!(tempo.ms_to_samples(10.0), 480);
    assert_eq!(tempo.ms_to_samples(-5.0), 0);

    let bbt = tempo.samples_to_bar_beat_tick(96_000 + 24_000 + 12_000);
    assert_eq!(
        bbt,
        BarBeatTick {
            bar: 2,
            beat: 2,
            tick: 480
        }
    );

    let sig_68 = TimeSignature::new(6, 8).map_err(|e| format!("{e}"))?;
    assert!((sig_68.quarter_notes_per_bar() - 3.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn tempo_and_signature_validation_errors_are_chinese() {
    if let Err(err) = TimeSignature::new(0, 3) {
        assert!(err.to_string().contains("拍号"));
    } else {
        assert!(TimeSignature::new(0, 3).is_err());
    }
    let Ok(ok_sig) = TimeSignature::new(4, 4) else {
        return;
    };
    if let Err(err) = TempoMapSpec::new(4_000, 120.0, ok_sig) {
        assert!(err.to_string().contains("采样率"));
    }
    if let Err(err) = TempoMapSpec::new(48_000, 1_500.0, ok_sig) {
        assert!(err.to_string().contains("工程速度"));
    }
    if let Err(err) = TempoMapSpec::new(48_000, 120.0, ok_sig).and_then(|t| t.with_ppq(0)) {
        assert!(err.to_string().contains("PPQ"));
    }
}

#[test]
fn pre_roll_and_post_roll_clamping_at_boundaries() -> Result<(), String> {
    let tempo = sample_tempo()?;
    let bar = tempo.samples_per_bar();
    let roll = RollMeasureSpec {
        pre_roll_bars: 4,
        post_roll_bars: 4,
        count_in_bars: 1,
        count_in_metronome_enabled: true,
        pre_roll_metronome_enabled: false,
    };
    roll.validate().map_err(|e| format!("{e}"))?;
    let punch = PunchRangeSpec {
        punch_in_sample: bar,
        punch_out_sample: bar * 3,
        min_punch_samples: 512,
        project_end_sample: bar * 4,
    };
    let bounds = roll.compute_transport_bounds(&punch, &tempo);
    assert_eq!(bounds.transport_start_sample, 0);
    assert!(bounds.pre_roll_clamped_at_zero);
    assert_eq!(bounds.effective_pre_roll_samples, bar);
    assert_eq!(bounds.transport_end_sample, bar * 4);
    assert!(bounds.post_roll_clamped_at_project_end);
    assert_eq!(bounds.effective_post_roll_samples, bar);
    Ok(())
}

#[test]
fn punch_and_loop_validation_rejects_invalid_configurations() {
    let reversed = PunchRangeSpec {
        punch_in_sample: 20_000,
        punch_out_sample: 10_000,
        min_punch_samples: 1_000,
        project_end_sample: 100_000,
    };
    assert!(matches!(
        reversed.validate(),
        Err(PunchSpecError::InvalidPunchRange(_, _))
    ));

    let short = PunchRangeSpec {
        punch_in_sample: 10_000,
        punch_out_sample: 10_500,
        min_punch_samples: 1_000,
        project_end_sample: 100_000,
    };
    assert!(matches!(
        short.validate(),
        Err(PunchSpecError::PunchRangeTooShort(_, _))
    ));

    let beyond = PunchRangeSpec {
        punch_in_sample: 10_000,
        punch_out_sample: 120_000,
        min_punch_samples: 1_000,
        project_end_sample: 100_000,
    };
    assert!(matches!(
        beyond.validate(),
        Err(PunchSpecError::PunchRangeExceedsProject(_, _))
    ));

    let valid = PunchRangeSpec {
        punch_in_sample: 20_000,
        punch_out_sample: 60_000,
        min_punch_samples: 1_000,
        project_end_sample: 100_000,
    };
    let outside = LoopCycleSpec {
        enabled: true,
        loop_start_sample: 25_000,
        loop_end_sample: 55_000,
        max_passes: 3,
        overdub_mode: OverdubMode::TakeLaneStack,
    };
    assert!(matches!(
        outside.validate(&valid),
        Err(PunchSpecError::PunchOutsideLoopRange(_, _, _, _))
    ));

    let zero_passes = LoopCycleSpec {
        enabled: true,
        loop_start_sample: 10_000,
        loop_end_sample: 80_000,
        max_passes: 0,
        overdub_mode: OverdubMode::TakeLaneStack,
    };
    assert!(matches!(
        zero_passes.validate(&valid),
        Err(PunchSpecError::InvalidLoopMaxPasses(0))
    ));
}

#[test]
fn pre_record_ring_buffer_wraparound_and_latency_extraction() -> Result<(), String> {
    let cfg = PreRecordConfig {
        enabled: true,
        capacity_samples: 8,
        channels: 2,
        lookback_samples: 4,
        latency_offset_samples: 2,
    };
    let mut ring = PreRecordRingBuffer::new(cfg).map_err(|e| format!("{e}"))?;
    let mut block = Vec::new();
    for frame in 1..=10 {
        block.push(frame as f32);
        block.push(-(frame as f32));
    }
    let pushed = ring
        .push_interleaved(100, &block)
        .map_err(|e| format!("{e}"))?;
    assert_eq!(pushed, 10);
    assert_eq!(ring.available_frames(), 8);
    assert_eq!(ring.telemetry().overwritten_frames, 2);

    let slice = ring.extract_preroll_capture(110, 4);
    assert_eq!(slice.captured_frames, 4);
    assert!(!slice.partial_capture);
    assert_eq!(slice.capture_start_sample, 106);
    assert_eq!(
        slice.samples,
        vec![5.0, -5.0, 6.0, -6.0, 7.0, -7.0, 8.0, -8.0]
    );

    let partial = ring.extract_preroll_capture(110, 8);
    assert!(partial.partial_capture);
    assert_eq!(partial.captured_frames, 6);
    assert_eq!(ring.telemetry().underrun_events, 1);

    assert!(matches!(
        ring.push_interleaved(110, &[0.1, 0.2, 0.3]),
        Err(PunchSpecError::BufferSampleMismatch(_, _))
    ));
    ring.reset();
    assert_eq!(ring.available_frames(), 0);
    Ok(())
}

#[test]
fn tape_style_auto_input_monitoring_state_machine() {
    let mut ctrl = AutoInputMonitorController::new(256);
    let track = sample_track(1, true, InputMonitorMode::AutoTapeStyle);
    ctrl.register_track(&track);

    assert_eq!(
        ctrl.evaluate_track(&track, TransportPhase::Stopped, false)
            .target_source,
        MonitorSource::LiveInput
    );
    let p_pre = ctrl.evaluate_track(&track, TransportPhase::PreRoll, false);
    assert_eq!(p_pre.target_source, MonitorSource::PlaybackTape);
    assert_eq!(p_pre.declick_ramp_samples, 256);

    ctrl.advance_ramps(128);
    if let Some(st) = ctrl.state(1) {
        assert_eq!(st.transition_remaining_samples, 128);
    }
    assert_eq!(
        ctrl.evaluate_track(&track, TransportPhase::RecordingPunchIn, true)
            .target_source,
        MonitorSource::LiveInput
    );
    let p_wrap = ctrl.evaluate_track(&track, TransportPhase::LoopWrapAround, false);
    assert_eq!(p_wrap.target_source, MonitorSource::BlendedCrossfade);
    assert!(p_wrap.live_input_active && p_wrap.playback_audible);

    let rec_only = sample_track(2, true, InputMonitorMode::RecordOnly);
    assert_eq!(
        AutoInputMonitorController::resolve_target_source(
            &rec_only,
            TransportPhase::Stopped,
            false
        ),
        MonitorSource::PlaybackTape
    );
    assert_eq!(
        AutoInputMonitorController::resolve_target_source(
            &rec_only,
            TransportPhase::RecordingPunchIn,
            true
        ),
        MonitorSource::LiveInput
    );

    let mut muted = sample_track(3, true, InputMonitorMode::AlwaysInput);
    muted.muted = true;
    assert_eq!(
        AutoInputMonitorController::resolve_target_source(&muted, TransportPhase::PreRoll, false),
        MonitorSource::Silence
    );
}

#[test]
fn crossfade_curves_blending_and_zero_crossing_search() -> Result<(), String> {
    let curves = [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPowerSineCosine,
        CrossfadeCurve::SmoothSCurve,
        CrossfadeCurve::ExponentialLog,
    ];
    for curve in curves {
        let win = CrossfadeWindow {
            start_sample: 1_000,
            end_sample: 1_480,
            length_samples: 480,
            curve,
            clamped: false,
        };
        assert!(win.verify_boundary_continuity());
        if let Some(pair) = win.gain_at_timeline_sample(1_240) {
            if curve == CrossfadeCurve::EqualPowerSineCosine {
                assert!((pair.power_sum - 1.0).abs() < 1e-6);
            }
            assert!(pair.outgoing_gain > 0.0 && pair.incoming_gain > 0.0);
        }
        assert!(win.gain_at_timeline_sample(999).is_none());

        let blended = win
            .blend_buffers(&vec![1.0_f32; 16], &vec![-1.0_f32; 16])
            .map_err(|e| format!("{e}"))?;
        assert!((blended[0] - 1.0).abs() < 1e-5);
        assert!((blended[15] + 1.0).abs() < 1e-5);
    }

    let wave = [-0.8_f32, -0.4, -0.05, 0.02, 0.5, 0.9];
    assert_eq!(CrossfadeWindow::find_nearest_zero_crossing(&wave, 1, 4), 3);
    Ok(())
}

#[test]
fn crossfade_render_plan_clamps_oversized_windows() -> Result<(), String> {
    let punch = PunchRangeSpec {
        punch_in_sample: 10_000,
        punch_out_sample: 12_000,
        min_punch_samples: 500,
        project_end_sample: 20_000,
    };
    let loop_cycle = LoopCycleSpec {
        enabled: true,
        loop_start_sample: 8_000,
        loop_end_sample: 16_000,
        max_passes: 2,
        overdub_mode: OverdubMode::TakeLaneStack,
    };
    let spec = PunchCrossfadeSpec {
        punch_in_fade_samples: 1_500,
        punch_out_fade_samples: 1_500,
        loop_seam_fade_samples: 3_000,
        curve: CrossfadeCurve::EqualPowerSineCosine,
        in_alignment: CrossfadeAlignment::PostBoundary,
        out_alignment: CrossfadeAlignment::PreBoundary,
        clamp_to_half_punch: true,
    };
    let plan = spec
        .compute_render_plan(&punch, &loop_cycle)
        .map_err(|e| format!("{e}"))?;
    assert!(plan.punch_in_window.clamped && plan.punch_out_window.clamped);
    assert_eq!(plan.punch_in_window.length_samples, 1_000);
    assert_eq!(plan.punch_out_window.length_samples, 1_000);
    if let Some(seam) = plan.loop_seam_window {
        assert!(seam.clamped && seam.length_samples == 2_000);
    }

    let strict_spec = PunchCrossfadeSpec {
        clamp_to_half_punch: false,
        ..spec
    };
    assert!(matches!(
        strict_spec.validate(punch.duration_samples()),
        Err(PunchSpecError::InvalidCrossfadeWindow(_, _, _))
    ));
    Ok(())
}

#[test]
fn full_auto_punch_session_with_count_in_preroll_loop_overdub_and_rollback() -> Result<(), String> {
    let config = sample_session_config(true, 2)?;
    let bar = config.tempo.samples_per_bar();
    let tracks = vec![
        sample_track(1, true, InputMonitorMode::AutoTapeStyle),
        sample_track(2, false, InputMonitorMode::Off),
    ];
    let mut engine = AutoPunchSessionEngine::new(config, tracks).map_err(|e| format!("{e}"))?;
    let report = engine.validate_session().map_err(|e| format!("{e}"))?;
    assert!(
        report.valid && report.armed_track_ids.contains(&1) && !report.armed_track_ids.contains(&2)
    );

    let snap0 = engine.start().map_err(|e| format!("{e}"))?;
    assert_eq!(snap0.phase, TransportPhase::CountIn);
    assert!(snap0.countdown.metronome_active && snap0.countdown.remaining_bars == 1);

    let snap1 = engine.advance_block(bar).map_err(|e| format!("{e}"))?;
    assert_eq!(snap1.phase, TransportPhase::PreRoll);
    assert_eq!(
        snap1.monitor_sources.get(&1),
        Some(&MonitorSource::PlaybackTape)
    );

    engine
        .feed_input_block(1, &vec![0.25_f32; 2_048 * 2])
        .map_err(|e| format!("{e}"))?;
    assert_eq!(
        engine.pre_record_telemetry(1).map(|t| t.buffered_frames),
        Some(2_048)
    );

    let snap2 = engine.advance_block(bar * 2).map_err(|e| format!("{e}"))?;
    assert_eq!(snap2.phase, TransportPhase::RecordingPunchIn);
    assert!(snap2.active_recording);
    assert_eq!(
        snap2.monitor_sources.get(&1),
        Some(&MonitorSource::LiveInput)
    );

    engine
        .feed_input_block(1, &vec![0.75_f32; 512 * 2])
        .map_err(|e| format!("{e}"))?;
    let snap3 = engine.advance_block(bar * 4).map_err(|e| format!("{e}"))?;
    assert_eq!(snap3.phase, TransportPhase::LoopWrapAround);
    assert_eq!(snap3.total_takes_committed, 1);

    let snap4 = engine.advance_block(bar).map_err(|e| format!("{e}"))?;
    assert_eq!(snap4.current_loop_pass, 2);
    assert_eq!(snap4.phase, TransportPhase::PreRoll);

    let snap5 = engine.advance_block(bar * 5).map_err(|e| format!("{e}"))?;
    assert_eq!(snap5.phase, TransportPhase::PunchOutPostRoll);
    assert_eq!(snap5.total_takes_committed, 2);

    let snap6 = engine.advance_block(bar).map_err(|e| format!("{e}"))?;
    assert_eq!(snap6.phase, TransportPhase::Completed);
    assert_eq!(engine.takes()[0].pre_record_prefix_frames, 1_024);
    assert!((engine.takes()[0].peak_linear - 0.75).abs() < 1e-6);

    let first_take_id = engine.takes()[0].take_id;
    engine
        .select_active_take(1, first_take_id)
        .map_err(|e| format!("{e}"))?;
    assert_eq!(engine.active_comp_takes(1).len(), 1);

    let removed = engine.rollback_last_pass().map_err(|e| format!("{e}"))?;
    assert_eq!(removed, 1);
    assert_eq!(engine.takes().len(), 1);
    assert!(engine.takes()[0].active_in_comp);
    assert!(!engine.events().is_empty());
    assert!(engine.crossfade_plan().effective_core_recording_samples > 0);
    assert_eq!(engine.transport_bounds().punch_in_sample, bar * 4);
    assert!(engine.monitor_controller().state(1).is_some());
    Ok(())
}

#[test]
fn replace_latest_mode_and_manual_stop_commit_partial_take() -> Result<(), String> {
    let mut config = sample_session_config(true, 2)?;
    config.roll.count_in_bars = 0;
    config.loop_cycle.overdub_mode = OverdubMode::ReplaceLatestTake;
    let bar = config.tempo.samples_per_bar();

    let mut engine = AutoPunchSessionEngine::new(
        config,
        vec![sample_track(10, true, InputMonitorMode::AutoTapeStyle)],
    )
    .map_err(|e| format!("{e}"))?;

    let _ = engine.start().map_err(|e| format!("{e}"))?;
    let _ = engine.advance_block(bar * 9).map_err(|e| format!("{e}"))?;
    let stopped = engine.stop().map_err(|e| format!("{e}"))?;
    assert_eq!(stopped.phase, TransportPhase::Stopped);
    assert_eq!(engine.takes().len(), 1);
    assert_eq!(engine.takes()[0].loop_pass, 2);
    assert!(matches!(
        engine.stop(),
        Err(PunchSpecError::InvalidTransition(_, _))
    ));
    Ok(())
}

#[test]
fn engine_rejects_locked_duplicate_and_missing_armed_tracks() -> Result<(), String> {
    let config = sample_session_config(false, 1)?;
    let mut locked = sample_track(1, true, InputMonitorMode::AutoTapeStyle);
    locked.locked = true;
    assert!(matches!(
        AutoPunchSessionEngine::new(config, vec![locked]),
        Err(PunchSpecError::TrackLockedOrFrozen(1))
    ));
    assert!(matches!(
        AutoPunchSessionEngine::new(config, vec![sample_track(2, false, InputMonitorMode::Off)]),
        Err(PunchSpecError::NoArmedTrack)
    ));
    assert!(matches!(
        AutoPunchSessionEngine::new(
            config,
            vec![
                sample_track(3, true, InputMonitorMode::AutoTapeStyle),
                sample_track(3, true, InputMonitorMode::AutoTapeStyle),
            ]
        ),
        Err(PunchSpecError::DuplicateTrackId(3))
    ));

    let mut engine = AutoPunchSessionEngine::new(
        config,
        vec![sample_track(4, true, InputMonitorMode::AutoTapeStyle)],
    )
    .map_err(|e| format!("{e}"))?;
    assert!(matches!(
        engine.rollback_last_pass(),
        Err(PunchSpecError::EmptyTakeHistory)
    ));
    assert!(matches!(
        engine.select_active_take(99, 1),
        Err(PunchSpecError::TrackNotFound(99))
    ));
    assert!(matches!(
        engine.select_active_take(4, 999),
        Err(PunchSpecError::TakeNotFound(4, 999))
    ));
    Ok(())
}
