use super::*;

fn build_demo_lane() -> SeqResult<StepModulationGateLane> {
    let mut lane = StepModulationGateLane::new("filter-gate-lane", 8)?;
    lane.set_bipolar_pattern(&[-1.0, -0.5, 0.0, 0.5, 1.0, 0.25, -0.25, 0.75])?;
    lane.set_gate_pattern(&[0.5, 0.75, 1.0, 0.6, 0.8, 0.4, 0.9, 0.7])?;
    lane.set_bpm(120.0)?;
    lane.set_sample_rate_hz(48_000.0)?;
    lane.set_slew_times_ms(0.0, 0.0)?;
    Ok(lane)
}

#[test]
fn test_step_count_bounds_and_errors_are_chinese() {
    let empty_id = StepModulationGateLane::new("   ", 8);
    assert!(matches!(empty_id, Err(StepGateSequencerError::EmptyLaneId)));
    if let Err(err) = empty_id {
        assert!(err.to_string().contains("轨道标识"));
    }

    let zero_steps = StepModulationGateLane::new("lane-zero", 0);
    assert!(matches!(
        zero_steps,
        Err(StepGateSequencerError::InvalidStepCount { count: 0 })
    ));

    let too_many = StepModulationGateLane::new("lane-many", 65);
    assert!(matches!(
        too_many,
        Err(StepGateSequencerError::InvalidStepCount { count: 65 })
    ));

    let one_step = StepModulationGateLane::new("lane-one", 1);
    assert!(one_step.is_ok());

    let max_steps = StepModulationGateLane::new("lane-max", 64);
    assert!(max_steps.is_ok());
}

#[test]
fn test_bipolar_and_unipolar_polarity_roundtrip() {
    for &sample in &[-1.0_f64, -0.75, -0.25, 0.0, 0.3, 0.8, 1.0] {
        let uni = SignalPolarity::UnipolarPositive.from_bipolar(sample);
        assert!((0.0..=1.0).contains(&uni));
        let back = SignalPolarity::UnipolarPositive.to_bipolar(uni);
        assert!((back - sample).abs() < 1e-10);

        let inv = SignalPolarity::UnipolarInverted.from_bipolar(sample);
        assert!((0.0..=1.0).contains(&inv));
        let inv_back = SignalPolarity::UnipolarInverted.to_bipolar(inv);
        assert!((inv_back - sample).abs() < 1e-10);
    }
    assert_eq!(SignalPolarity::Bipolar.label_zh(), "双极性");
    assert_eq!(SignalPolarity::UnipolarPositive.label_zh(), "正向单极性");
    assert_eq!(SignalPolarity::UnipolarInverted.label_zh(), "反向单极性");
}

#[test]
fn test_ramp_curves_endpoints_and_monotonicity() {
    let curves = [
        RampCurveKind::Linear,
        RampCurveKind::SmoothStep,
        RampCurveKind::Exponential,
        RampCurveKind::Logarithmic,
        RampCurveKind::Cosine,
        RampCurveKind::CubicHermite,
    ];
    for curve in curves {
        assert!((curve.shape(0.0, 2.0) - 0.0).abs() < 1e-12);
        assert!((curve.shape(1.0, 2.0) - 1.0).abs() < 1e-12);
        let mut prev = -0.1;
        for i in 0..=16 {
            let t = i as f64 / 16.0;
            let val = curve.shape(t, 2.0);
            assert!(val >= prev - 1e-12);
            prev = val;
        }
    }
    assert_eq!(RampCurveKind::Hold.shape(0.0, 1.0), 0.0);
    assert_eq!(RampCurveKind::Hold.shape(0.99, 1.0), 0.0);
    assert_eq!(RampCurveKind::Hold.shape(1.0, 1.0), 1.0);
}

#[test]
fn test_gate_modes_and_smooth_envelope() -> SeqResult<()> {
    let mut hard = StepCell::with_bipolar(0.8, 0.5)?;
    hard.gate_mode = GateMode::HardCut;
    assert_eq!(hard.evaluate_gate(0.2), 1.0);
    assert_eq!(hard.evaluate_gate(0.6), 0.0);

    let mut inv = hard.clone();
    inv.gate_mode = GateMode::InvertedCut;
    assert_eq!(inv.evaluate_gate(0.2), 0.0);
    assert_eq!(inv.evaluate_gate(0.6), 1.0);

    let mut hold = hard.clone();
    hold.gate_mode = GateMode::HoldToNext;
    assert_eq!(hold.evaluate_gate(0.95), 1.0);

    let mut smooth = StepCell::with_bipolar(1.0, 0.8)?;
    smooth.gate_mode = GateMode::SmoothEnvelope;
    smooth.gate_attack_ratio = 0.2;
    smooth.gate_release_ratio = 0.2;
    let attack_mid = smooth.evaluate_gate(0.08);
    let sustain = smooth.evaluate_gate(0.4);
    let release_mid = smooth.evaluate_gate(0.72);
    let closed = smooth.evaluate_gate(0.85);
    assert!(attack_mid > 0.0 && attack_mid < 1.0);
    assert!((sustain - 1.0).abs() < 1e-12);
    assert!(release_mid > 0.0 && release_mid < 1.0);
    assert_eq!(closed, 0.0);

    smooth.tie_to_next = true;
    assert_eq!(smooth.evaluate_gate(0.95), 1.0);
    smooth.tie_to_next = false;
    smooth.muted = true;
    assert_eq!(smooth.evaluate_gate(0.4), 0.0);
    Ok(())
}

#[test]
fn test_clock_sync_and_free_rate_switch_preserve_phase() -> SeqResult<()> {
    let mut lane = build_demo_lane()?;
    lane.set_time_signature(TimeSignature::new(4, 4)?)?;
    lane.sync_to_host_beat(1.125)?;
    let before_step = lane.current_step();
    let before_phase = lane.local_phase();

    let ratio =
        lane.switch_clock_mode_preserve_phase(ClockSyncMode::FreeRateHz { rate_hz: 4.0 })?;
    assert!(ratio > 0.0 && ratio.is_finite());
    assert_eq!(lane.current_step(), before_step);
    assert!((lane.local_phase() - before_phase).abs() < 1e-12);
    assert!(!lane.clock_mode().is_synced());

    let back_ratio = lane.switch_clock_mode_preserve_phase(ClockSyncMode::HostBeatSync {
        subdivision: BeatSubdivision::Eighth,
        multiplier: 2.0,
    })?;
    assert!(back_ratio > 0.0 && back_ratio.is_finite());
    assert!(lane.clock_mode().is_synced());
    assert_eq!(lane.current_step(), before_step);
    assert!((lane.local_phase() - before_phase).abs() < 1e-12);

    let bad_rate =
        lane.switch_clock_mode_preserve_phase(ClockSyncMode::FreeRateHz { rate_hz: 0.0 });
    assert!(matches!(
        bad_rate,
        Err(StepGateSequencerError::ValueOutOfRange { .. })
    ));
    Ok(())
}

#[test]
fn test_host_beat_sync_and_subdivision_math() -> SeqResult<()> {
    let hz_16th = BeatSubdivision::Sixteenth.hz_at_bpm(120.0, 4.0)?;
    assert!((hz_16th - 8.0).abs() < 1e-9);

    let hz_quarter = BeatSubdivision::Quarter.hz_at_bpm(120.0, 4.0)?;
    assert!((hz_quarter - 2.0).abs() < 1e-9);

    let hz_triplet = BeatSubdivision::EighthTriplet.hz_at_bpm(120.0, 4.0)?;
    assert!((hz_triplet - 6.0).abs() < 1e-9);

    let mut lane = build_demo_lane()?;
    lane.set_reset_policy(PhaseResetPolicy::OnBarBoundary)?;
    lane.sync_to_host_beat(0.5)?;
    assert_eq!(lane.current_step(), 2);
    lane.sync_to_host_beat(4.2)?;
    assert_eq!(lane.current_step(), 0);
    Ok(())
}

#[test]
fn test_swing_mapper_roundtrip_and_factors() -> SeqResult<()> {
    let swing = SwingMapper::new(0.5)?;
    for i in 0..=20 {
        let p = (i as f64 / 20.0).min(0.999);
        let swung = swing.pair_phase_to_swung(p);
        let back = swing.swung_to_pair_phase(swung);
        assert!((back - p).abs() < 1e-9);
    }
    let sum_factor = swing.odd_step_duration_factor() + swing.even_step_duration_factor();
    assert!((sum_factor - 2.0).abs() < 1e-12);
    assert!(swing.odd_step_duration_factor() > swing.even_step_duration_factor());

    let bad = SwingMapper::new(0.95);
    assert!(matches!(
        bad,
        Err(StepGateSequencerError::ValueOutOfRange { .. })
    ));
    Ok(())
}

#[test]
fn test_slew_limiter_convergence_and_max_delta() -> SeqResult<()> {
    let mut slew = SlewLimiter::new(10.0, 20.0)?;
    slew.reset(0.0)?;
    for _ in 0..50 {
        let _ = slew.process(1.0, 0.002)?;
    }
    assert!(slew.current() > 0.99);

    let prev = slew.current();
    let stepped = slew.process(0.0, 0.002)?;
    assert!(stepped < prev && stepped > 0.5);

    let mut cap_slew = SlewLimiter::new(0.0, 0.0)?;
    cap_slew.reset(0.0)?;
    assert!((cap_slew.process_max_delta(1.0, 0.25)? - 0.25).abs() < 1e-12);
    assert!((cap_slew.process_max_delta(1.0, 0.25)? - 0.50).abs() < 1e-12);
    assert!((cap_slew.process_max_delta(0.6, 0.25)? - 0.60).abs() < 1e-12);
    Ok(())
}

#[test]
fn test_playback_directions_and_skip_protection() -> SeqResult<()> {
    let mut lane = StepModulationGateLane::new("dir-lane", 4)?;
    lane.set_direction(PlayDirection::PingPong);
    let mut seq = vec![lane.current_step()];
    for _ in 0..8 {
        let sample = lane.advance_seconds(0.125)?;
        seq.push(sample.step_index);
    }
    assert_eq!(seq, vec![0, 1, 2, 3, 2, 1, 0, 1, 2]);

    lane.set_direction(PlayDirection::Reverse);
    lane.reset_phase(true)?;
    assert_eq!(lane.current_step(), 3);
    let next = lane.advance_seconds(0.125)?;
    assert_eq!(next.step_index, 2);

    for i in 0..4 {
        lane.step_mut(i)?.skipped = true;
    }
    let err = lane.advance_seconds(0.125);
    assert!(matches!(err, Err(StepGateSequencerError::AllStepsSkipped)));
    Ok(())
}

#[test]
fn test_random_no_repeat_is_deterministic_with_seed() -> SeqResult<()> {
    let mut a = StepModulationGateLane::new("rnd-a", 6)?;
    let mut b = StepModulationGateLane::new("rnd-b", 6)?;
    a.set_direction(PlayDirection::RandomNoRepeat);
    b.set_direction(PlayDirection::RandomNoRepeat);
    a.set_seed(42);
    b.set_seed(42);
    let mut prev = a.current_step();
    for _ in 0..24 {
        let sa = a.advance_seconds(0.125)?;
        let sb = b.advance_seconds(0.125)?;
        assert_eq!(sa.step_index, sb.step_index);
        assert_ne!(sa.step_index, prev);
        prev = sa.step_index;
    }
    Ok(())
}

#[test]
fn test_phase_reset_policies_and_every_n_cycles() -> SeqResult<()> {
    let mut lane = StepModulationGateLane::new("reset-lane", 4)?;
    let invalid = lane.set_reset_policy(PhaseResetPolicy::EveryNCycles { cycles: 0 });
    assert!(matches!(
        invalid,
        Err(StepGateSequencerError::InvalidResetCycle { cycles: 0 })
    ));

    lane.set_reset_policy(PhaseResetPolicy::EveryNCycles { cycles: 1 })?;
    let mut saw_reset = false;
    for _ in 0..4 {
        let sample = lane.advance_seconds(0.125)?;
        if sample.reset_occurred {
            saw_reset = true;
        }
    }
    assert!(saw_reset);

    lane.set_reset_policy(PhaseResetPolicy::OnMidiNoteTrigger)?;
    let _ = lane.advance_seconds(0.25)?;
    assert_ne!(lane.current_step(), 0);
    lane.notify_midi_trigger()?;
    assert_eq!(lane.current_step(), 0);
    Ok(())
}

#[test]
fn test_target_mapping_combine_modes_and_clamp() -> SeqResult<()> {
    let mut lane = build_demo_lane()?;
    let mut cutoff = TargetParameterSpec::new(
        "filter.cutoff",
        "滤波器截止频率",
        "Hz",
        20.0,
        20_000.0,
        1_000.0,
    )?;
    cutoff.clamp_mode = OverflowClampMode::HardClamp;
    cutoff.combine_mode = CombineMode::AdditiveSum;
    cutoff.set_base_value(10_000.0)?;
    lane.register_target(cutoff)?;

    let mut route_a = TargetMappingRoute::new("filter.cutoff", 0.6)?;
    route_a.priority = 10;
    let mut route_b = TargetMappingRoute::new("filter.cutoff", 0.6)?;
    route_b.priority = 50;
    lane.add_route(route_a)?;
    lane.add_route(route_b)?;

    let sample = StepGateSample {
        step_index: 4,
        next_step_index: 5,
        local_phase: 0.25,
        swung_phase: 0.25,
        raw_bipolar: 1.0,
        ramped_bipolar: 1.0,
        gate_level: 1.0,
        smoothed_bipolar: 1.0,
        cycle_count: 0,
        triggered: true,
        reset_occurred: false,
    };

    let mapped = lane.evaluate_targets(&sample);
    assert_eq!(mapped.len(), 1);
    assert!(mapped[0].clamped);
    assert_eq!(mapped[0].physical_value, 20_000.0);

    let audit = lane.audit_routing(&sample);
    assert_eq!(audit.total_targets, 1);
    assert_eq!(audit.enabled_routes, 2);
    assert!(audit.saturated_targets.contains("filter.cutoff"));
    assert!(audit.conflict_targets.contains("filter.cutoff"));
    assert!(audit.summary_zh().contains("已注册目标 1 个"));
    Ok(())
}

#[test]
fn test_overflow_soft_saturate_and_foldback() {
    let (soft_hi, clamped_hi) = OverflowClampMode::SoftSaturate.apply(5.0, 0.0, 1.0);
    assert!(clamped_hi);
    assert!(soft_hi > 0.9 && soft_hi <= 1.0);

    let (folded, clamped_fold) = OverflowClampMode::Foldback.apply(1.25, 0.0, 1.0);
    assert!(clamped_fold);
    assert!((folded - 0.75).abs() < 1e-12);
}

#[test]
fn test_snapshot_hash_verification_and_diagnostics() -> SeqResult<()> {
    let mut lane = build_demo_lane()?;
    let snap = lane.capture_snapshot();
    lane.verify_snapshot(&snap)?;
    assert_eq!(snap.hash_hex().len(), 16);

    lane.step_mut(0)?.value = 0.42;
    let err = lane.verify_snapshot(&snap);
    assert!(matches!(
        err,
        Err(StepGateSequencerError::InvalidSnapshotHash { .. })
    ));

    let report = lane.diagnostics_report();
    assert_eq!(report.step_count, 8);
    assert_eq!(report.active_steps, 8);
    assert!(report.summary_zh().contains("filter-gate-lane"));
    Ok(())
}

#[test]
fn test_multi_lane_rack_and_block_render() -> SeqResult<()> {
    let mut rack = MultiLaneRack::new();
    let lane_a = build_demo_lane()?;
    let mut lane_b = StepModulationGateLane::new("pan-gate-lane", 16)?;
    lane_b.set_direction(PlayDirection::Forward);
    rack.insert(lane_a)?;
    rack.insert(lane_b)?;
    assert_eq!(rack.len(), 2);

    let out = rack.advance_all_seconds(0.05)?;
    assert_eq!(out.len(), 2);
    assert!(out.contains_key("filter-gate-lane"));
    assert!(out.contains_key("pan-gate-lane"));

    rack.sync_all_to_host_beat(2.0)?;
    rack.notify_all_transport_start()?;
    let summaries = rack.summaries_zh();
    assert_eq!(summaries.len(), 2);

    let mut render_lane = build_demo_lane()?;
    let frames = render_lane.render_block(512, 128)?;
    assert_eq!(frames.len(), 4);
    Ok(())
}

#[test]
fn test_step_rotation_resize_and_duplicate_target_guard() -> SeqResult<()> {
    let mut lane = StepModulationGateLane::new("edit-lane", 4)?;
    lane.set_bipolar_pattern(&[-1.0, 0.0, 0.5, 1.0])?;
    lane.rotate_steps(1);
    assert_eq!(lane.step(0)?.value, 1.0);
    assert_eq!(lane.step(1)?.value, -1.0);

    lane.resize_steps(16)?;
    assert_eq!(lane.step_count(), 16);
    lane.resize_steps(2)?;
    assert_eq!(lane.step_count(), 2);

    let spec = TargetParameterSpec::new("amp.gain", "音量增益", "dB", -60.0, 6.0, 0.0)?;
    lane.register_target(spec.clone())?;
    let dup = lane.register_target(spec);
    assert!(matches!(
        dup,
        Err(StepGateSequencerError::DuplicateTargetId { .. })
    ));

    let removed_routes = lane.clear_routes("amp.gain")?;
    assert_eq!(removed_routes, 0);
    let _ = lane.remove_target("amp.gain")?;
    assert!(matches!(
        lane.target_spec("amp.gain"),
        Err(StepGateSequencerError::TargetNotFound { .. })
    ));
    Ok(())
}

#[test]
fn test_non_finite_and_invalid_range_rejected() {
    let nan_cell = StepCell::with_bipolar(f64::NAN, 0.5);
    assert!(matches!(
        nan_cell,
        Err(StepGateSequencerError::NonFiniteValue { .. })
    ));

    let inf_spec = TargetParameterSpec::new("x", "测试", "", 0.0, f64::INFINITY, 0.5);
    assert!(matches!(
        inf_spec,
        Err(StepGateSequencerError::NonFiniteValue { .. })
    ));

    let bad_range = TargetParameterSpec::new("x", "测试", "", 10.0, 10.0, 10.0);
    assert!(matches!(
        bad_range,
        Err(StepGateSequencerError::InvalidRange { .. })
    ));
}
