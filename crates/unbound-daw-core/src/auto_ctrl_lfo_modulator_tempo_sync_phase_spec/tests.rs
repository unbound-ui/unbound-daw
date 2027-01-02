use super::*;

fn base_config() -> LfoModulatorConfig {
    LfoModulatorConfig {
        parameter_id: "filter.cutoff".to_string(),
        waveform: LfoWaveform::Sine,
        sync_division: LfoSyncDivision::Quarter,
        free_rate_hz: 2.0,
        tempo_sync: true,
        polarity: LfoPolarity::Bipolar,
        phase_reset_mode: LfoPhaseResetMode::TransportStart,
        initial_phase: 0.0,
        depth: 0.5,
        bias: 0.0,
        duty_cycle: 0.5,
        invert: false,
        smoothing_ratio: 0.0,
        seed: 42,
        target_range: LfoParameterRange {
            min: 20.0,
            max: 20000.0,
        },
        base_normalized: 0.5,
    }
}

fn base_input(beat_position: f64) -> LfoEvaluationInput {
    LfoEvaluationInput {
        bpm: 120.0,
        beat_position,
        sample_time_sec: beat_position * 0.5,
        beats_per_bar: 4,
        trigger: None,
    }
}

#[test]
fn division_code_roundtrip() {
    let all = [
        LfoSyncDivision::Whole,
        LfoSyncDivision::Half,
        LfoSyncDivision::Quarter,
        LfoSyncDivision::Eighth,
        LfoSyncDivision::Sixteenth,
        LfoSyncDivision::TripletQuarter,
        LfoSyncDivision::TripletEighth,
        LfoSyncDivision::DottedQuarter,
        LfoSyncDivision::DottedEighth,
    ];
    for div in all {
        let parsed = LfoSyncDivision::from_code(div.code());
        assert_eq!(parsed, Ok(div));
        assert!(div.beats() > 0.0);
    }
    assert!(LfoSyncDivision::from_code("1/32").is_err());
}

#[test]
fn wrap_unit_phase_handles_negatives_and_overflow() {
    assert!((wrap_unit_phase(0.0) - 0.0).abs() < 1e-12);
    assert!((wrap_unit_phase(1.25) - 0.25).abs() < 1e-12);
    assert!((wrap_unit_phase(-0.25) - 0.75).abs() < 1e-12);
    assert!((wrap_unit_phase(f64::NAN) - 0.0).abs() < 1e-12);
}

#[test]
fn waveforms_stay_within_unit_bipolar_bounds() {
    let forms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::SawUp,
        LfoWaveform::SawDown,
        LfoWaveform::Square,
        LfoWaveform::SampleAndHold,
    ];
    for form in forms {
        for step in 0..32 {
            let phase = (step as f64) / 32.0;
            let value = evaluate_waveform(form, phase, 0.35, 99, step);
            assert!(value >= -1.0 && value <= 1.0);
        }
    }
    let sh_a = sample_and_hold_value(12345, 7);
    let sh_b = sample_and_hold_value(12345, 7);
    assert_eq!(sh_a, sh_b);
}

#[test]
fn polarity_and_bias_clamp_rules() {
    assert!((apply_polarity(1.0, LfoPolarity::UnipolarPositive, false) - 1.0).abs() < 1e-12);
    assert!((apply_polarity(-1.0, LfoPolarity::UnipolarPositive, false) - 0.0).abs() < 1e-12);
    assert!((apply_polarity(1.0, LfoPolarity::UnipolarNegative, false) - 0.0).abs() < 1e-12);
    assert!((apply_polarity(-1.0, LfoPolarity::UnipolarNegative, false) - (-1.0)).abs() < 1e-12);
    assert!((apply_polarity(1.0, LfoPolarity::Bipolar, true) - (-1.0)).abs() < 1e-12);

    let (val_hi, clamped_hi) = apply_bias_and_clamp(0.8, 0.5, LfoPolarity::Bipolar);
    assert!((val_hi - 1.0).abs() < 1e-12);
    assert!(clamped_hi);

    let (val_lo, clamped_lo) = apply_bias_and_clamp(0.2, -0.5, LfoPolarity::UnipolarPositive);
    assert!((val_lo - 0.0).abs() < 1e-12);
    assert!(clamped_lo);
}

#[test]
fn phase_reset_modes_behave_deterministically() {
    let mut cfg = base_config();
    cfg.phase_reset_mode = LfoPhaseResetMode::BarBoundary;
    cfg.initial_phase = 0.25;
    let Ok(mut state) = LfoModulatorState::new(cfg) else {
        assert!(false);
        return;
    };

    let mut input = base_input(4.0);
    input.trigger = Some(LfoResetTrigger::BarCrossed { bar_index: 1 });
    let Ok(out1) = evaluate_lfo_step(&mut state, &input) else {
        assert!(false);
        return;
    };
    assert!(out1.phase_was_reset);
    assert!((out1.wrapped_phase - 0.25).abs() < 1e-12);
    assert_eq!(state.reset_count, 1);

    input.beat_position = 4.5;
    let Ok(out2) = evaluate_lfo_step(&mut state, &input) else {
        assert!(false);
        return;
    };
    assert!(!out2.phase_was_reset);
    assert_eq!(state.reset_count, 1);
}

#[test]
fn depth_clamp_prevents_out_of_range_target() {
    let mut cfg = base_config();
    cfg.waveform = LfoWaveform::Square;
    cfg.depth = 1.0;
    cfg.bias = 0.8;
    cfg.base_normalized = 0.9;
    let Ok(mut state) = LfoModulatorState::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(out) = evaluate_lfo_step(&mut state, &base_input(0.1)) else {
        assert!(false);
        return;
    };
    assert!(out.output_was_clamped);
    assert!(out.normalized_output >= 0.0 && out.normalized_output <= 1.0);
    assert!(out.target_value >= 20.0 && out.target_value <= 20000.0);
}

#[test]
fn invalid_configs_return_chinese_errors() {
    let mut cfg = base_config();
    cfg.parameter_id = "   ".to_string();
    let err = cfg.validate().err();
    assert!(matches!(err, Some(LfoSpecError::InvalidParameterId)));
    if let Some(e) = err {
        assert!(e.to_string().contains("参数标识符"));
    }

    let mut cfg_depth = base_config();
    cfg_depth.depth = 1.5;
    let err_depth = cfg_depth.validate().err();
    assert!(matches!(err_depth, Some(LfoSpecError::InvalidDepth { .. })));

    let mut cfg_range = base_config();
    cfg_range.target_range = LfoParameterRange {
        min: 100.0,
        max: 50.0,
    };
    assert!(matches!(
        cfg_range.validate(),
        Err(LfoSpecError::InvalidTargetRange { .. })
    ));

    let mut cfg_seed = base_config();
    cfg_seed.waveform = LfoWaveform::SampleAndHold;
    cfg_seed.seed = 0;
    assert!(matches!(
        cfg_seed.validate(),
        Err(LfoSpecError::InvalidSeed)
    ));
}

#[test]
fn modulator_bank_manages_capacity_and_evaluates() {
    let mut bank = LfoModulatorBank::new(2);
    assert!(bank.is_empty());

    let cfg1 = base_config();
    let mut cfg2 = base_config();
    cfg2.parameter_id = "amp.gain".to_string();
    cfg2.polarity = LfoPolarity::UnipolarPositive;

    assert!(bank.register(cfg1.clone()).is_ok());
    assert!(matches!(
        bank.register(cfg1),
        Err(LfoSpecError::DuplicateParameterId { .. })
    ));
    assert!(bank.register(cfg2).is_ok());

    let mut cfg3 = base_config();
    cfg3.parameter_id = "pan.position".to_string();
    assert!(matches!(
        bank.register(cfg3),
        Err(LfoSpecError::CapacityExceeded { max_entries: 2 })
    ));

    assert_eq!(bank.len(), 2);
    let ids = bank.active_parameter_ids();
    assert!(ids.contains("filter.cutoff"));
    assert!(ids.contains("amp.gain"));

    let Ok(outputs) = bank.evaluate_all(&base_input(0.25)) else {
        assert!(false);
        return;
    };
    assert_eq!(outputs.len(), 2);
    bank.reset_all();
    assert!(bank.remove("amp.gain").is_ok());
    assert!(matches!(
        bank.remove("amp.gain"),
        Err(LfoSpecError::ParameterNotFound { .. })
    ));
}

#[test]
fn plan_sync_reset_points_generates_expected_beats() {
    let Ok(points) = plan_sync_reset_points(120.0, 4, LfoSyncDivision::Half, 0.0, 4.0) else {
        assert!(false);
        return;
    };
    assert_eq!(points, vec![0.0, 2.0, 4.0]);
    assert!(plan_sync_reset_points(0.0, 4, LfoSyncDivision::Quarter, 0.0, 4.0).is_err());
    assert!(plan_sync_reset_points(120.0, 4, LfoSyncDivision::Quarter, 5.0, 4.0).is_err());
}

#[test]
fn free_run_uses_sample_time_hz() {
    let mut cfg = base_config();
    cfg.tempo_sync = false;
    cfg.free_rate_hz = 4.0;
    cfg.phase_reset_mode = LfoPhaseResetMode::FreeRun;
    let Ok(mut state) = LfoModulatorState::new(cfg) else {
        assert!(false);
        return;
    };
    let mut input = base_input(1.0);
    input.sample_time_sec = 0.0625;
    input.trigger = Some(LfoResetTrigger::TransportStart);
    let Ok(out) = evaluate_lfo_step(&mut state, &input) else {
        assert!(false);
        return;
    };
    assert!(!out.phase_was_reset);
    assert!((out.wrapped_phase - 0.25).abs() < 1e-12);
}
