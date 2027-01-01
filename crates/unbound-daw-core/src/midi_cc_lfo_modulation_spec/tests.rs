use super::*;

#[test]
fn ppq_matches_timebase_single_source_of_truth() {
    assert_eq!(ppq_ticks_per_quarter(), 960);
    assert_eq!(SyncDivision::Quarter.ticks(), 960);
    assert_eq!(SyncDivision::Eighth.ticks(), 480);
    assert_eq!(SyncDivision::Sixteenth.ticks(), 240);
    assert_eq!(SyncDivision::QuarterTriplet.ticks(), 640);
    assert_eq!(SyncDivision::EighthTriplet.ticks(), 320);
    assert_eq!(SyncDivision::Whole.ticks(), 3_840);
}

#[test]
fn sync_division_cycle_hz_at_120_bpm() -> Result<(), MidiCcLfoError> {
    let q_hz = SyncDivision::Quarter.cycle_hz(120.0)?;
    assert!((q_hz - 2.0).abs() < 1e-12);
    let bar_hz = SyncDivision::Whole.cycle_hz(120.0)?;
    assert!((bar_hz - 0.5).abs() < 1e-12);
    let e_hz = SyncDivision::Eighth.cycle_hz(120.0)?;
    assert!((e_hz - 4.0).abs() < 1e-12);
    assert_eq!(SyncDivision::Quarter.label_zh(), "四分音符");
    Ok(())
}

#[test]
fn waveform_shapes_cover_key_points() -> Result<(), MidiCcLfoError> {
    assert!((evaluate_waveform(LfoWaveform::Sine, 0.0, 0.0, 0.0)? - 0.0).abs() < 1e-12);
    assert!((evaluate_waveform(LfoWaveform::Sine, 0.25, 0.0, 0.0)? - 1.0).abs() < 1e-12);
    assert!((evaluate_waveform(LfoWaveform::Sine, 0.75, 0.0, 0.0)? + 1.0).abs() < 1e-12);

    assert!((evaluate_waveform(LfoWaveform::Triangle, 0.25, 0.0, 0.0)? - 1.0).abs() < 1e-12);
    assert!((evaluate_waveform(LfoWaveform::Triangle, 0.75, 0.0, 0.0)? + 1.0).abs() < 1e-12);

    assert!((evaluate_waveform(LfoWaveform::SawUp, 0.0, 0.0, 0.0)? + 1.0).abs() < 1e-12);
    assert!((evaluate_waveform(LfoWaveform::SawUp, 0.5, 0.0, 0.0)? - 0.0).abs() < 1e-12);

    assert!((evaluate_waveform(LfoWaveform::SawDown, 0.0, 0.0, 0.0)? - 1.0).abs() < 1e-12);
    assert!((evaluate_waveform(LfoWaveform::Square, 0.2, 0.0, 0.0)? - 1.0).abs() < 1e-12);
    assert!((evaluate_waveform(LfoWaveform::Square, 0.8, 0.0, 0.0)? + 1.0).abs() < 1e-12);

    assert!(
        (evaluate_waveform(LfoWaveform::Pulse { duty: 0.25 }, 0.2, 0.0, 0.0)? - 1.0).abs() < 1e-12
    );
    assert!(
        (evaluate_waveform(LfoWaveform::Pulse { duty: 0.25 }, 0.3, 0.0, 0.0)? + 1.0).abs() < 1e-12
    );

    assert!((evaluate_waveform(LfoWaveform::SampleAndHold, 0.4, -0.6, 0.8)? + 0.6).abs() < 1e-12);
    let smooth_mid = evaluate_waveform(LfoWaveform::SmoothRandom, 0.5, -1.0, 1.0)?;
    assert!(smooth_mid.abs() < 1e-12);

    assert!(
        (evaluate_waveform(LfoWaveform::Stepped { steps: 3 }, 0.0, 0.0, 0.0)? + 1.0).abs() < 1e-12
    );
    assert!(
        (evaluate_waveform(LfoWaveform::Stepped { steps: 3 }, 0.5, 0.0, 0.0)? - 0.0).abs() < 1e-12
    );
    assert!(
        (evaluate_waveform(LfoWaveform::Stepped { steps: 3 }, 0.99, 0.0, 0.0)? - 1.0).abs() < 1e-12
    );
    Ok(())
}

#[test]
fn swing_phase_warps_midpoint_deterministically() -> Result<(), MidiCcLfoError> {
    let straight = apply_swing_phase(0.5, 0.5)?;
    assert!((straight - 0.5).abs() < 1e-12);
    let swung = apply_swing_phase(0.66, 0.66)?;
    assert!((swung - 0.5).abs() < 1e-12);
    let err = apply_swing_phase(0.5, 0.9);
    assert!(matches!(err, Err(MidiCcLfoError::InvalidSwingRatio { .. })));
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_messages() {
    let mut cfg = LfoModulationConfig::default_filter_sweep();
    cfg.target.channel = 16;
    let err = MidiCcLfoModulator::new(cfg);
    assert!(matches!(
        err,
        Err(MidiCcLfoError::InvalidChannel { channel: 16 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("通道"));
    }

    let mut cfg2 = LfoModulationConfig::default_filter_sweep();
    cfg2.min_limit = 0.8;
    cfg2.max_limit = 0.2;
    let err2 = MidiCcLfoModulator::new(cfg2);
    assert!(matches!(
        err2,
        Err(MidiCcLfoError::InvalidLimitBounds { .. })
    ));
    if let Err(e) = err2 {
        assert!(e.to_string().contains("限幅区间"));
    }

    let mut cfg3 = LfoModulationConfig::default_filter_sweep();
    cfg3.rate = LfoRateMode::FreeHz(f64::NAN);
    let err3 = MidiCcLfoModulator::new(cfg3);
    assert!(matches!(
        err3,
        Err(MidiCcLfoError::NonFiniteParameter { .. })
    ));
    if let Err(e) = err3 {
        assert!(e.to_string().contains("有限数值"));
    }

    let mut cfg4 = LfoModulationConfig::default_filter_sweep();
    cfg4.waveform = LfoWaveform::Stepped { steps: 1 };
    let err4 = MidiCcLfoModulator::new(cfg4);
    assert!(matches!(
        err4,
        Err(MidiCcLfoError::InvalidSteppedLevels { steps: 1 })
    ));
    if let Err(e) = err4 {
        assert!(e.to_string().contains("阶梯波形"));
    }
}

#[test]
fn deterministic_random_sequence_is_repeatable() {
    let a = deterministic_unit_bipolar(12345, 7);
    let b = deterministic_unit_bipolar(12345, 7);
    let c = deterministic_unit_bipolar(12345, 8);
    assert_eq!(a.to_bits(), b.to_bits());
    assert_ne!(a.to_bits(), c.to_bits());
    assert!((-1.0..=1.0).contains(&a));
}

#[test]
fn polarity_depth_offset_and_cc_quantization_clamp_cleanly() {
    let uni_zero = map_polarity_depth_offset(-1.0, LfoPolarity::Unipolar, 1.0, 0.0);
    assert!((uni_zero - 0.0).abs() < 1e-12);
    let uni_full = map_polarity_depth_offset(1.0, LfoPolarity::Unipolar, 1.0, 0.0);
    assert!((uni_full - 1.0).abs() < 1e-12);
    let bi_mid = map_polarity_depth_offset(0.0, LfoPolarity::Bipolar, 1.0, 0.0);
    assert!((bi_mid - 0.5).abs() < 1e-12);
    assert_eq!(quantize_to_cc(0.0, 10, 110), 10);
    assert_eq!(quantize_to_cc(1.0, 10, 110), 110);
    assert_eq!(quantize_to_cc(2.0, 0, 127), 127);
    assert_eq!(quantize_to_cc(-1.0, 0, 127), 0);
}

#[test]
fn modulator_slew_rate_limits_step_jumps() -> Result<(), MidiCcLfoError> {
    let mut cfg = LfoModulationConfig::default_filter_sweep();
    cfg.waveform = LfoWaveform::Square;
    cfg.rate = LfoRateMode::FreeHz(2.0);
    cfg.smoother = SmootherKind::SlewRate {
        max_delta_per_sec: 10.0,
    };
    let mut m = MidiCcLfoModulator::new(cfg)?;
    let (first, _) = m.step_frame(120.0, 1_000.0 + 7_000.0)?;
    let mut prev = first.smoothed_sample;
    let max_step = 10.0 / 8_000.0;
    for _ in 0..4_000 {
        let (snap, _) = m.step_frame(120.0, 8_000.0)?;
        assert!((snap.smoothed_sample - prev).abs() <= max_step + 1e-12);
        assert!((0.0..=1.0).contains(&snap.clamped_sample));
        prev = snap.smoothed_sample;
    }
    Ok(())
}

#[test]
fn render_block_is_deterministic_and_respects_deadband() -> Result<(), MidiCcLfoError> {
    let mut cfg = LfoModulationConfig::default_filter_sweep();
    cfg.waveform = LfoWaveform::SmoothRandom;
    cfg.target.deadband_cc = 2;
    cfg.smoother = SmootherKind::OnePole {
        attack_ms: 5.0,
        release_ms: 5.0,
    };

    let mut m1 = MidiCcLfoModulator::new(cfg)?;
    let mut m2 = MidiCcLfoModulator::new(cfg)?;
    let ev1 = m1.render_block(2_048, 128.0, 48_000.0)?;
    let ev2 = m2.render_block(2_048, 128.0, 48_000.0)?;
    assert_eq!(ev1, ev2);
    assert!(!ev1.is_empty());

    for pair in ev1.windows(2) {
        assert!(pair[0].value.abs_diff(pair[1].value) > 2);
        assert!(pair[0].frame_offset < pair[1].frame_offset);
    }

    let bad = m1.render_block(0, 128.0, 48_000.0);
    assert!(matches!(
        bad,
        Err(MidiCcLfoError::InvalidBlockFrames { frames: 0 })
    ));
    Ok(())
}

#[test]
fn song_position_sync_and_retrigger_behavior() -> Result<(), MidiCcLfoError> {
    let mut cfg = LfoModulationConfig::default_filter_sweep();
    cfg.rate = LfoRateMode::TempoSync(SyncDivision::Quarter);
    cfg.reset_mode = LfoPhaseResetMode::RetriggerOnNote;
    let mut m = MidiCcLfoModulator::new(cfg)?;
    m.sync_to_tick(960 + 240)?;
    assert!((m.phase() - 0.25).abs() < 1e-12);
    m.retrigger();
    assert!((m.phase() - 0.0).abs() < 1e-12);
    m.reset();
    assert_eq!(m.total_frames(), 0);
    Ok(())
}
