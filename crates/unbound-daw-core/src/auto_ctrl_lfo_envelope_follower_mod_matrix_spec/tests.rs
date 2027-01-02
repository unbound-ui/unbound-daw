use super::*;

fn sample_lfo_source(id: u64, track: u64, waveform: LfoWaveform) -> ModSourceSpec {
    ModSourceSpec {
        source_id: ModSourceId(id),
        label: format!("低频振荡器-{id}"),
        owner_track_id: TrackId(track),
        owner_track_role: TrackRole::InstrumentTrack,
        enabled: true,
        output_gain: 1.0,
        dc_offset: 0.0,
        kind: ModSourceKind::Lfo(LfoSourceSpec {
            waveform,
            sync_mode: LfoSyncMode::FreeHz,
            trigger_mode: LfoTriggerMode::FreeRunning,
            rate_hz: 2.0,
            ..LfoSourceSpec::default()
        }),
    }
}

fn sample_env_source(id: u64, track: u64, role: TrackRole) -> ModSourceSpec {
    ModSourceSpec {
        source_id: ModSourceId(id),
        label: format!("包络跟随器-{id}"),
        owner_track_id: TrackId(track),
        owner_track_role: role,
        enabled: true,
        output_gain: 1.0,
        dc_offset: 0.0,
        kind: ModSourceKind::EnvelopeFollower(EnvelopeFollowerSpec {
            source_track_id: TrackId(track),
            topology: DetectorTopology::Rms,
            channel_mode: DetectorChannelMode::StereoMax,
            attack_ms: 1.0,
            hold_ms: 2.0,
            release_ms: 40.0,
            threshold_db: -40.0,
            range_db: 40.0,
            sensitivity: 1.0,
            hysteresis_db: 1.0,
            ..EnvelopeFollowerSpec::default()
        }),
    }
}

fn sample_target(id: u64, track: u64, role: TrackRole) -> ModTargetSpec {
    ModTargetSpec {
        target_id: ModTargetId(id),
        track_id: TrackId(track),
        track_role: role,
        slot_id: PluginSlotId(1),
        param_id: ParamId(id * 10),
        label: format!("目标参数-{id}"),
        unit: DomainUnit::Normalized,
        safety_tier: TargetSafetyTier::SafeContinuous,
        base_value: 0.5,
        min_value: 0.0,
        max_value: 1.0,
        safe_min_value: 0.05,
        safe_max_value: 0.95,
        max_abs_delta_per_block: 1.0,
        max_cumulative_depth: None,
        automation_locked: false,
        allow_cross_track: true,
    }
}

fn sample_route(id: u64, source: u64, target: u64, depth: f64) -> ModRouteSpec {
    ModRouteSpec {
        route_id: ModRouteId(id),
        source_id: ModSourceId(source),
        target_id: ModTargetId(target),
        depth,
        via_scale: 1.0,
        offset: 0.0,
        curve: ModCurveKind::Linear,
        curve_amount: 0.5,
        combine_mode: ModCombineMode::Additive,
        slew_ms: 0.0,
        deadzone: 0.0,
        priority: 0,
        enabled: true,
        muted: false,
        solo: false,
        requires_delay_tap: false,
        status: RouteStatus::Active,
    }
}

#[test]
fn lfo_waveforms_and_polarity_are_bounded() {
    let waves = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::SawUp,
        LfoWaveform::SawDown,
        LfoWaveform::Square,
        LfoWaveform::SampleAndHold,
        LfoWaveform::SmoothRandom,
    ];
    for wave in waves {
        let spec = LfoSourceSpec {
            waveform: wave,
            rate_hz: 1.5,
            polarity: ModPolarity::Bipolar,
            ..LfoSourceSpec::default()
        };
        for step in 0..32u64 {
            let v = spec.evaluate_at_sample(step * 1000, 48_000, 120.0, true);
            assert!(v.is_ok());
            if let Ok(val) = v {
                assert!((-1.0..=1.0).contains(&val));
            }
        }
        let uni = LfoSourceSpec {
            polarity: ModPolarity::Unipolar,
            ..spec
        };
        let v = uni.evaluate_at_sample(12_000, 48_000, 120.0, true);
        assert!(v.is_ok());
        if let Ok(val) = v {
            assert!((0.0..=1.0).contains(&val));
        }
    }
}

#[test]
fn lfo_custom_table_and_validation_errors() {
    let mut spec = LfoSourceSpec {
        waveform: LfoWaveform::CustomTable,
        custom_table: Vec::new(),
        ..LfoSourceSpec::default()
    };
    assert_eq!(spec.validate(), Err(ModMatrixError::EmptyCustomTable));
    spec.custom_table = vec![-1.0, 0.0, 1.0, 0.0];
    assert!(spec.validate().is_ok());
    let mid = spec.evaluate_at_sample(6_000, 48_000, 120.0, true);
    assert!(mid.is_ok());
    if let Ok(val) = mid {
        assert!((-1.0..=1.0).contains(&val));
    }
    spec.rate_hz = 0.0;
    assert!(spec.validate().is_err());
    spec.rate_hz = 1.0;
    spec.duty_cycle = 0.999;
    assert!(spec.validate().is_err());
}

#[test]
fn lfo_tempo_sync_and_one_shot_behavior() {
    let spec = LfoSourceSpec {
        sync_mode: LfoSyncMode::TempoBeat,
        tempo_division_num: 1,
        tempo_division_den: 4,
        trigger_mode: LfoTriggerMode::TransportReset,
        ..LfoSourceSpec::default()
    };
    let rate = spec.effective_rate_hz(120.0);
    assert!(rate.is_ok());
    if let Ok(r) = rate {
        assert!((r - 2.0).abs() < 1.0e-9);
    }
    let stopped = spec.evaluate_at_sample(12_000, 48_000, 120.0, false);
    assert!(stopped.is_ok());
    if let Ok(v) = stopped {
        assert_eq!(v, 0.0);
    }
    let one_shot = LfoSourceSpec {
        waveform: LfoWaveform::SawUp,
        trigger_mode: LfoTriggerMode::OneShot,
        rate_hz: 2.0,
        polarity: ModPolarity::Unipolar,
        ..LfoSourceSpec::default()
    };
    let end = one_shot.evaluate_at_sample(200_000, 48_000, 120.0, true);
    assert!(end.is_ok());
    if let Ok(v) = end {
        assert!(v > 0.99);
    }
}

#[test]
fn envelope_follower_tracks_energy_and_hold() {
    let spec = EnvelopeFollowerSpec {
        topology: DetectorTopology::Peak,
        channel_mode: DetectorChannelMode::StereoMax,
        attack_ms: 0.5,
        hold_ms: 10.0,
        release_ms: 50.0,
        threshold_db: -48.0,
        range_db: 48.0,
        sensitivity: 1.0,
        hysteresis_db: 1.0,
        ..EnvelopeFollowerSpec::default()
    };
    let mut state = EnvelopeFollowerState::default();
    let loud = vec![0.8; 512];
    let silent = vec![0.0; 128];
    let rise = spec.process_block(&mut state, &loud, &loud, 48_000);
    assert!(rise.is_ok());
    let peak_val = rise.unwrap_or(0.0);
    assert!(peak_val > 0.8);
    let during_hold = spec.process_block(&mut state, &silent, &silent, 48_000);
    assert!(during_hold.is_ok());
    assert!((during_hold.unwrap_or(0.0) - peak_val).abs() < 0.05);
    let mismatch = spec.process_block(&mut state, &silent, &loud, 48_000);
    assert!(matches!(
        mismatch,
        Err(ModMatrixError::EnvelopeInputLengthMismatch { .. })
    ));
}

#[test]
fn envelope_follower_channel_modes_and_invert() {
    let mut spec = EnvelopeFollowerSpec {
        channel_mode: DetectorChannelMode::SideOnly,
        ..EnvelopeFollowerSpec::default()
    };
    assert_eq!(spec.detector_level(0.5, 0.5), 0.0);
    assert!(spec.detector_level(0.5, -0.5) > 0.6);
    spec.channel_mode = DetectorChannelMode::LeftOnly;
    assert_eq!(spec.detector_level(0.3, 0.9), 0.3);
    spec.channel_mode = DetectorChannelMode::RightOnly;
    assert_eq!(spec.detector_level(0.3, 0.9), 0.9);
    spec.invert_output = true;
    let mut state = EnvelopeFollowerState::default();
    let out = spec.process_sample(&mut state, 0.0, 0.0, 48_000);
    assert!(out.is_ok());
    assert!((out.unwrap_or(0.0) - 1.0).abs() < 1.0e-9);
}

#[test]
fn curve_shaping_and_deadzone_behave_predictably() {
    assert_eq!(apply_mod_curve(0.1, ModCurveKind::Linear, 0.5, 0.2), 0.0);
    assert_eq!(apply_mod_curve(-0.1, ModCurveKind::Linear, 0.5, 0.2), 0.0);
    assert!(apply_mod_curve(0.6, ModCurveKind::Exponential, 1.0, 0.0) < 0.6);
    assert!(apply_mod_curve(0.6, ModCurveKind::Logarithmic, 1.0, 0.0) > 0.6);
    let step = apply_mod_curve(0.51, ModCurveKind::StepQuantized, 1.0, 0.0);
    assert!((step - 0.5).abs() < 1.0e-9);
    let sig = apply_mod_curve(0.8, ModCurveKind::Sigmoid, 0.8, 0.0);
    assert!(sig > 0.8);
    let slew = apply_slew_limit(0.0, 1.0, 20.0, 256, 48_000);
    assert!(slew > 0.0 && slew < 1.0);
}

#[test]
fn depth_constraint_reject_and_hard_clamp_modes() {
    let mut matrix = ModMatrixSpec::default_matrix();
    assert!(
        matrix
            .register_source(sample_lfo_source(1, 1, LfoWaveform::Sine))
            .is_ok()
    );
    assert!(
        matrix
            .register_source(sample_lfo_source(2, 2, LfoWaveform::Triangle))
            .is_ok()
    );
    assert!(
        matrix
            .register_target(sample_target(10, 3, TrackRole::BusTrack))
            .is_ok()
    );
    assert!(matrix.add_route(sample_route(100, 1, 10, 0.9)).is_ok());
    let reject = matrix.add_route(sample_route(101, 2, 10, 0.9));
    assert!(matches!(
        reject,
        Err(ModMatrixError::DepthConstraintViolated {
            kind: DepthViolationKind::TargetSumExceedsLimit,
            ..
        })
    ));

    let clamp_policy = DepthConstraintPolicy {
        clamp_mode: DepthClampMode::HardClamp,
        max_single_route_depth: 1.0,
        max_per_target_abs_depth_sum: 1.2,
        ..DepthConstraintPolicy::default()
    };
    let clamped_matrix = ModMatrixSpec::new(clamp_policy, 48_000, 256, 120.0);
    assert!(clamped_matrix.is_ok());
    if let Ok(mut m) = clamped_matrix {
        assert!(
            m.register_source(sample_lfo_source(1, 1, LfoWaveform::Sine))
                .is_ok()
        );
        assert!(
            m.register_source(sample_lfo_source(2, 2, LfoWaveform::Triangle))
                .is_ok()
        );
        assert!(
            m.register_target(sample_target(10, 3, TrackRole::BusTrack))
                .is_ok()
        );
        assert!(m.add_route(sample_route(100, 1, 10, 0.8)).is_ok());
        let st = m.add_route(sample_route(101, 2, 10, 0.9));
        assert_eq!(st, Ok(RouteStatus::ClampedByPolicy));
        let eff = m.preview_effective_depths(ModTargetId(10));
        let sum: f64 = eff.values().map(|v| v.abs()).sum();
        assert!((sum - 1.2).abs() < 1.0e-6);
    }
}

#[test]
fn proportional_scale_normalizes_all_active_routes() {
    let policy = DepthConstraintPolicy {
        clamp_mode: DepthClampMode::ProportionalScale,
        max_single_route_depth: 1.0,
        max_per_target_abs_depth_sum: 1.0,
        ..DepthConstraintPolicy::default()
    };
    let res = ModMatrixSpec::new(policy, 48_000, 256, 120.0);
    assert!(res.is_ok());
    if let Ok(mut m) = res {
        assert!(
            m.register_source(sample_lfo_source(1, 1, LfoWaveform::Sine))
                .is_ok()
        );
        assert!(
            m.register_source(sample_lfo_source(2, 2, LfoWaveform::SawUp))
                .is_ok()
        );
        assert!(
            m.register_target(sample_target(10, 3, TrackRole::AudioTrack))
                .is_ok()
        );
        assert!(m.add_route(sample_route(1, 1, 10, 0.8)).is_ok());
        assert!(m.add_route(sample_route(2, 2, 10, 0.8)).is_ok());
        let eff = m.preview_effective_depths(ModTargetId(10));
        let sum: f64 = eff.values().map(|v| v.abs()).sum();
        assert!((sum - 1.0).abs() < 1.0e-6);
        for val in eff.values() {
            assert!((val - 0.5).abs() < 1.0e-6);
        }
    }
}

#[test]
fn cross_track_feedback_cycle_and_delay_tap_rules() {
    let mut m = ModMatrixSpec::default_matrix();
    assert!(
        m.register_source(sample_env_source(1, 1, TrackRole::AudioTrack))
            .is_ok()
    );
    assert!(
        m.register_source(sample_env_source(2, 2, TrackRole::AudioTrack))
            .is_ok()
    );
    assert!(
        m.register_target(sample_target(10, 1, TrackRole::AudioTrack))
            .is_ok()
    );
    assert!(
        m.register_target(sample_target(20, 2, TrackRole::AudioTrack))
            .is_ok()
    );

    let self_fb = m.add_route(sample_route(100, 1, 10, 0.5));
    assert!(matches!(
        self_fb,
        Err(ModMatrixError::SelfFeedbackForbidden { .. })
    ));

    assert!(m.add_route(sample_route(101, 1, 20, 0.5)).is_ok());
    let cycle = m.add_route(sample_route(102, 2, 10, 0.5));
    assert!(matches!(
        cycle,
        Err(ModMatrixError::CrossTrackCycleDetected { .. })
    ));

    let mut delayed = sample_route(103, 2, 10, 0.5);
    delayed.requires_delay_tap = true;
    assert!(m.add_route(delayed).is_ok());
    let topo = m.validate_topology();
    assert!(topo.is_ok());
    if let Ok(report) = topo {
        assert_eq!(report.delayed_cycle_edge_count, 1);
        assert_eq!(report.track_count, 2);
    }
}

#[test]
fn master_feedback_and_safety_tiers_are_enforced() {
    let mut m = ModMatrixSpec::default_matrix();
    assert!(
        m.register_source(sample_env_source(1, 1, TrackRole::AudioTrack))
            .is_ok()
    );
    assert!(
        m.register_source(sample_lfo_source(2, 1, LfoWaveform::Sine))
            .is_ok()
    );
    assert!(
        m.register_target(sample_target(10, 99, TrackRole::MasterTrack))
            .is_ok()
    );
    let master_err = m.add_route(sample_route(1, 1, 10, 0.5));
    assert!(matches!(
        master_err,
        Err(ModMatrixError::MasterFeedbackFromSubmixForbidden { .. })
    ));

    let mut locked = sample_target(11, 2, TrackRole::AudioTrack);
    locked.automation_locked = true;
    assert!(m.register_target(locked).is_ok());
    assert!(matches!(
        m.add_route(sample_route(2, 2, 11, 0.3)),
        Err(ModMatrixError::TargetAutomationLocked(11))
    ));

    let mut gain_tgt = sample_target(12, 3, TrackRole::AudioTrack);
    gain_tgt.safety_tier = TargetSafetyTier::GainSensitive;
    assert!(m.register_target(gain_tgt).is_ok());
    assert!(matches!(
        m.add_route(sample_route(3, 2, 12, 0.3)),
        Err(ModMatrixError::DepthConstraintViolated {
            kind: DepthViolationKind::SlewTooFastForGainTarget,
            ..
        })
    ));

    let mut pitch_tgt = sample_target(13, 4, TrackRole::InstrumentTrack);
    pitch_tgt.unit = DomainUnit::Semitones;
    pitch_tgt.safety_tier = TargetSafetyTier::PitchSensitive;
    pitch_tgt.min_value = -48.0;
    pitch_tgt.max_value = 48.0;
    pitch_tgt.safe_min_value = -36.0;
    pitch_tgt.safe_max_value = 36.0;
    pitch_tgt.base_value = 0.0;
    assert!(m.register_target(pitch_tgt).is_ok());
    assert!(matches!(
        m.add_route(sample_route(4, 2, 13, 0.5)),
        Err(ModMatrixError::DepthConstraintViolated {
            kind: DepthViolationKind::PitchRangeExceedsLimit,
            ..
        })
    ));
}

#[test]
fn frame_evaluation_handles_solo_mute_and_safe_clamp() {
    let mut m = ModMatrixSpec::default_matrix();
    assert!(
        m.register_source(sample_lfo_source(1, 1, LfoWaveform::Square))
            .is_ok()
    );
    assert!(
        m.register_source(sample_env_source(2, 2, TrackRole::AudioTrack))
            .is_ok()
    );
    let mut tgt = sample_target(10, 3, TrackRole::BusTrack);
    tgt.max_abs_delta_per_block = 0.25;
    assert!(m.register_target(tgt).is_ok());

    let r1 = sample_route(1, 1, 10, 0.8);
    let mut r2 = sample_route(2, 2, 10, 0.6);
    r2.solo = true;
    assert!(m.add_route(r1).is_ok());
    assert!(m.add_route(r2).is_ok());

    let mut input = ModEvalFrameInput::empty(0, true);
    input
        .env_audio_blocks
        .insert(ModSourceId(2), (vec![0.9; 256], vec![0.9; 256]));
    let report = m.evaluate_frame(&input);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.active_route_count, 1);
        let res = rep.target_results.get(&ModTargetId(10));
        assert!(res.is_some());
        if let Some(tr) = res {
            assert_eq!(tr.contributing_routes, vec![ModRouteId(2)]);
            assert!(tr.clamped_by_block_delta);
            assert!((tr.final_value - 0.75).abs() < 1.0e-9);
        }
    }
}

#[test]
fn snapshot_restore_diff_and_chinese_errors() {
    let mut m = ModMatrixSpec::default_matrix();
    assert!(
        m.register_source(sample_lfo_source(1, 1, LfoWaveform::Sine))
            .is_ok()
    );
    assert!(
        m.register_target(sample_target(10, 2, TrackRole::AudioTrack))
            .is_ok()
    );
    assert!(m.add_route(sample_route(100, 1, 10, 0.4)).is_ok());
    let snap1 = m.take_snapshot();

    assert!(m.update_route_depth(ModRouteId(100), 0.75).is_ok());
    let snap2 = m.take_snapshot();
    let diff = diff_snapshots(&snap1, &snap2);
    assert!(diff.modified_routes.contains(&ModRouteId(100)));
    assert!(diff.added_routes.is_empty());

    assert!(m.restore_snapshot(&snap1).is_ok());
    let eff = m.preview_effective_depths(ModTargetId(10));
    assert_eq!(eff.get(&ModRouteId(100)).copied(), Some(0.4));
    assert!(m.audit_log().len() >= 5);

    let err = ModMatrixError::TargetNotFound(77).to_string();
    assert!(err.contains("未找到调制目标"));
    assert!(err.contains("77"));

    let stats = m.stats();
    assert_eq!(stats.lfo_source_count, 1);
    assert_eq!(stats.env_follower_source_count, 0);
    assert_eq!(stats.cross_track_route_count, 1);
}

#[test]
fn remove_referenced_source_or_target_is_blocked() {
    let mut m = ModMatrixSpec::default_matrix();
    assert!(
        m.register_source(sample_lfo_source(1, 1, LfoWaveform::Sine))
            .is_ok()
    );
    assert!(
        m.register_target(sample_target(10, 2, TrackRole::AudioTrack))
            .is_ok()
    );
    assert!(m.add_route(sample_route(1, 1, 10, 0.5)).is_ok());

    assert!(matches!(
        m.remove_source(ModSourceId(1)),
        Err(ModMatrixError::SourceStillReferenced {
            source_id: 1,
            route_count: 1
        })
    ));
    assert!(matches!(
        m.remove_target(ModTargetId(10)),
        Err(ModMatrixError::TargetStillReferenced {
            target_id: 10,
            route_count: 1
        })
    ));
    assert!(m.remove_route(ModRouteId(1)).is_ok());
    assert!(m.remove_source(ModSourceId(1)).is_ok());
    assert!(m.remove_target(ModTargetId(10)).is_ok());
}

#[test]
fn db_and_linear_conversion_helpers_handle_edges() {
    let lin = ModMatrixSpec::convert_db_to_linear(0.0);
    assert!(lin.is_ok());
    if let Ok(v) = lin {
        assert!((v - 1.0).abs() < 1.0e-9);
    }
    let db = ModMatrixSpec::convert_linear_to_db(0.0);
    assert!(db.is_ok());
    if let Ok(v) = db {
        assert!(v <= -200.0);
    }
    assert!(matches!(
        ModMatrixSpec::convert_db_to_linear(f64::NAN),
        Err(ModMatrixError::NonFiniteValue(_))
    ));
}
