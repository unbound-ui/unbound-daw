use super::*;

fn default_processor() -> Result<BbdAnalogDelayCompander, BbdDelayError> {
    BbdAnalogDelayCompander::new(BbdDelayConfig::default())
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn config_validation_rejects_invalid_values_with_chinese_errors() {
    let cases: [BbdDelayConfig; 12] = [
        BbdDelayConfig {
            sample_rate_hz: 1_000.0,
            ..BbdDelayConfig::default()
        },
        BbdDelayConfig {
            delay_time_ms: 0.1,
            ..BbdDelayConfig::default()
        },
        BbdDelayConfig {
            smoothing_time_ms: 900.0,
            ..BbdDelayConfig::default()
        },
        BbdDelayConfig {
            feedback: 1.5,
            ..BbdDelayConfig::default()
        },
        BbdDelayConfig {
            dry_wet_mix: -0.1,
            ..BbdDelayConfig::default()
        },
        BbdDelayConfig {
            lfo_rate_hz: 25.0,
            ..BbdDelayConfig::default()
        },
        BbdDelayConfig {
            lfo_depth_ms: 40.0,
            ..BbdDelayConfig::default()
        },
        BbdDelayConfig {
            compander_attack_ms: 0.01,
            ..BbdDelayConfig::default()
        },
        BbdDelayConfig {
            compander_release_ms: 2.0,
            ..BbdDelayConfig::default()
        },
        BbdDelayConfig {
            compander_noise_floor: 0.5,
            ..BbdDelayConfig::default()
        },
        BbdDelayConfig {
            anti_alias_scale: 0.99,
            ..BbdDelayConfig::default()
        },
        BbdDelayConfig {
            clock_bleed_level: 0.2,
            ..BbdDelayConfig::default()
        },
    ];

    for cfg in cases {
        let res = BbdAnalogDelayCompander::new(cfg);
        assert!(res.is_err());
        if let Err(err) = res {
            let msg = err.message_zh();
            assert!(!msg.is_empty());
            assert!(contains_cjk(msg));
            assert!(format!("{err}") == msg);
        }
    }

    assert_eq!(
        BbdStageCount::from_usize(256),
        Err(BbdDelayError::InvalidStageCount)
    );
    assert_eq!(BbdStageCount::from_usize(512), Ok(BbdStageCount::Stages512));
    assert_eq!(
        BbdStageCount::from_usize(1024),
        Ok(BbdStageCount::Stages1024)
    );
    assert_eq!(
        BbdStageCount::from_usize(2048),
        Ok(BbdStageCount::Stages2048)
    );
    assert_eq!(
        BbdStageCount::from_usize(4096),
        Ok(BbdStageCount::Stages4096)
    );
}

#[test]
fn delay_line_produces_echo_at_expected_time() -> Result<(), BbdDelayError> {
    let cfg = BbdDelayConfig {
        sample_rate_hz: 48_000.0,
        stage_count: BbdStageCount::Stages1024,
        delay_time_ms: 20.0,
        smoothing_time_ms: 0.5,
        feedback: 0.0,
        dry_wet_mix: 1.0,
        lfo_rate_hz: 0.0,
        lfo_depth_ms: 0.0,
        compander_enabled: false,
        clock_bleed_level: 0.0,
        ..BbdDelayConfig::default()
    };
    let mut proc_unit = BbdAnalogDelayCompander::new(cfg)?;
    let total = 2_400usize;
    let mut peak_idx = 0usize;
    let mut peak_val = 0.0f32;
    for i in 0..total {
        let inp = if i == 0 { 0.9 } else { 0.0 };
        let out = proc_unit.process_sample(inp).abs();
        if i > 200 && out > peak_val {
            peak_val = out;
            peak_idx = i;
        }
    }
    assert!(peak_val > 0.05);
    assert!(peak_idx >= 700 && peak_idx <= 1_400);
    Ok(())
}

#[test]
fn adaptive_cutoff_tracks_delay_time_and_stages() -> Result<(), BbdDelayError> {
    let short_cfg = BbdDelayConfig {
        stage_count: BbdStageCount::Stages1024,
        delay_time_ms: 50.0,
        smoothing_time_ms: 0.5,
        lfo_rate_hz: 0.0,
        lfo_depth_ms: 0.0,
        ..BbdDelayConfig::default()
    };
    let long_cfg = BbdDelayConfig {
        stage_count: BbdStageCount::Stages1024,
        delay_time_ms: 500.0,
        smoothing_time_ms: 0.5,
        lfo_rate_hz: 0.0,
        lfo_depth_ms: 0.0,
        ..BbdDelayConfig::default()
    };
    let mut short_unit = BbdAnalogDelayCompander::new(short_cfg)?;
    let mut long_unit = BbdAnalogDelayCompander::new(long_cfg)?;
    let _ = short_unit.process_sample(0.2);
    let _ = long_unit.process_sample(0.2);

    assert!(short_unit.telemetry().clock_rate_hz > long_unit.telemetry().clock_rate_hz);
    assert!(short_unit.telemetry().filter_cutoff_hz > long_unit.telemetry().filter_cutoff_hz);

    let hi_stage_cfg = BbdDelayConfig {
        stage_count: BbdStageCount::Stages4096,
        delay_time_ms: 200.0,
        ..BbdDelayConfig::default()
    };
    let lo_stage_cfg = BbdDelayConfig {
        stage_count: BbdStageCount::Stages512,
        delay_time_ms: 200.0,
        ..BbdDelayConfig::default()
    };
    let mut hi_unit = BbdAnalogDelayCompander::new(hi_stage_cfg)?;
    let mut lo_unit = BbdAnalogDelayCompander::new(lo_stage_cfg)?;
    let _ = hi_unit.process_sample(0.1);
    let _ = lo_unit.process_sample(0.1);
    assert!(hi_unit.telemetry().clock_rate_hz > lo_unit.telemetry().clock_rate_hz);
    Ok(())
}

#[test]
fn compander_suppresses_clock_bleed_in_silence() -> Result<(), BbdDelayError> {
    let base = BbdDelayConfig {
        sample_rate_hz: 48_000.0,
        delay_time_ms: 40.0,
        feedback: 0.0,
        dry_wet_mix: 1.0,
        lfo_rate_hz: 0.0,
        lfo_depth_ms: 0.0,
        compander_noise_floor: 0.015,
        clock_bleed_level: 0.008,
        ..BbdDelayConfig::default()
    };
    let mut with_comp = BbdAnalogDelayCompander::new(BbdDelayConfig {
        compander_enabled: true,
        ..base
    })?;
    let mut without_comp = BbdAnalogDelayCompander::new(BbdDelayConfig {
        compander_enabled: false,
        ..base
    })?;
    let mut rms_with = 0.0f32;
    let mut rms_without = 0.0f32;
    for i in 0..4_000usize {
        let a = with_comp.process_sample(0.0);
        let b = without_comp.process_sample(0.0);
        if i >= 2_000 {
            rms_with += a * a;
            rms_without += b * b;
        }
    }
    assert!(rms_without > 1.0e-5);
    assert!(rms_with < rms_without * 0.25);
    Ok(())
}

#[test]
fn high_feedback_stays_bounded_without_runaway() -> Result<(), BbdDelayError> {
    let cfg = BbdDelayConfig {
        sample_rate_hz: 48_000.0,
        stage_count: BbdStageCount::Stages512,
        delay_time_ms: 15.0,
        feedback: 1.15,
        dry_wet_mix: 1.0,
        saturation_drive: 4.0,
        compander_enabled: true,
        ..BbdDelayConfig::default()
    };
    let mut unit = BbdAnalogDelayCompander::new(cfg)?;
    let mut max_abs = 0.0f32;
    for i in 0..12_000usize {
        let x = if i < 64 { 0.85 } else { 0.0 };
        let y = unit.process_sample(x);
        assert!(y.is_finite());
        let ay = y.abs();
        if ay > max_abs {
            max_abs = ay;
        }
    }
    assert!(max_abs <= 4.0);
    assert!(unit.telemetry().feedback_peak.is_finite());
    Ok(())
}

#[test]
fn lfo_modulates_active_delay_time() -> Result<(), BbdDelayError> {
    let cfg = BbdDelayConfig {
        delay_time_ms: 120.0,
        smoothing_time_ms: 0.5,
        lfo_rate_hz: 4.0,
        lfo_depth_ms: 8.0,
        ..BbdDelayConfig::default()
    };
    let mut unit = BbdAnalogDelayCompander::new(cfg)?;
    let mut min_d = f32::MAX;
    let mut max_d = f32::MIN;
    for _ in 0..12_000usize {
        let _ = unit.process_sample(0.0);
        let d = unit.telemetry().active_delay_ms;
        if d < min_d {
            min_d = d;
        }
        if d > max_d {
            max_d = d;
        }
    }
    assert!(max_d - min_d > 10.0);
    Ok(())
}

#[test]
fn sanitizes_nan_inf_and_denormals_cleanly() -> Result<(), BbdDelayError> {
    let mut unit = default_processor()?;
    let bad_inputs = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-38,
        -1.0e-38,
        0.5,
        -0.5,
        f32::NAN,
    ];
    for x in bad_inputs {
        let y = unit.process_sample(x);
        assert!(y.is_finite());
    }
    for _ in 0..512 {
        let y = unit.process_sample(0.0);
        assert!(y.is_finite());
    }
    Ok(())
}

#[test]
fn reset_clears_internal_state() -> Result<(), BbdDelayError> {
    let mut unit = BbdAnalogDelayCompander::new(BbdDelayConfig {
        delay_time_ms: 20.0,
        smoothing_time_ms: 0.5,
        feedback: 0.7,
        dry_wet_mix: 1.0,
        clock_bleed_level: 0.0,
        ..BbdDelayConfig::default()
    })?;
    for i in 0..1_200usize {
        let x = if i % 50 < 25 { 0.6 } else { -0.6 };
        let _ = unit.process_sample(x);
    }
    unit.reset();
    let out = unit.process_sample(0.0);
    assert!(out.abs() < 1.0e-6);
    assert!(unit.telemetry().feedback_peak < 1.0e-6);
    Ok(())
}

#[test]
fn block_and_in_place_processing_match_sample_processing() -> Result<(), BbdDelayError> {
    let cfg = BbdDelayConfig {
        delay_time_ms: 35.0,
        feedback: 0.4,
        dry_wet_mix: 0.6,
        ..BbdDelayConfig::default()
    };
    let mut unit_a = BbdAnalogDelayCompander::new(cfg)?;
    let mut unit_b = BbdAnalogDelayCompander::new(cfg)?;
    let mut unit_c = BbdAnalogDelayCompander::new(cfg)?;

    let mut input = [0.0f32; 256];
    for (i, slot) in input.iter_mut().enumerate() {
        *slot = ((i as f32) * 0.07).sin() * 0.5;
    }

    let mut out_a = [0.0f32; 256];
    for (i, slot) in out_a.iter_mut().enumerate() {
        *slot = unit_a.process_sample(input[i]);
    }

    let mut out_b = [0.0f32; 256];
    unit_b.process_block(&input, &mut out_b)?;

    let mut out_c = input;
    unit_c.process_in_place(&mut out_c);

    for i in 0..256 {
        assert!((out_a[i] - out_b[i]).abs() < 1.0e-7);
        assert!((out_a[i] - out_c[i]).abs() < 1.0e-7);
    }

    let mut short = [0.0f32; 8];
    let err = unit_b.process_block(&input, &mut short);
    assert_eq!(err, Err(BbdDelayError::BufferLengthMismatch));
    Ok(())
}

#[test]
fn runtime_setters_validate_and_update_config() -> Result<(), BbdDelayError> {
    let mut unit = default_processor()?;
    unit.set_delay_time_ms(450.0)?;
    unit.set_feedback(0.65)?;
    unit.set_dry_wet_mix(0.75)?;
    unit.set_stage_count(BbdStageCount::Stages2048);
    unit.set_compander_enabled(false);
    assert_eq!(unit.config().delay_time_ms, 450.0);
    assert_eq!(unit.config().feedback, 0.65);
    assert_eq!(unit.config().dry_wet_mix, 0.75);
    assert_eq!(unit.config().stage_count, BbdStageCount::Stages2048);
    assert!(!unit.config().compander_enabled);
    assert_eq!(
        unit.set_delay_time_ms(9_000.0),
        Err(BbdDelayError::InvalidDelayTime)
    );
    assert_eq!(unit.set_feedback(2.0), Err(BbdDelayError::InvalidFeedback));
    assert_eq!(unit.set_dry_wet_mix(1.5), Err(BbdDelayError::InvalidMix));
    Ok(())
}

#[test]
fn fast_math_helpers_are_accurate() {
    assert!((fast_sqrt(0.0) - 0.0).abs() < 1.0e-6);
    assert!((fast_sqrt(4.0) - 2.0).abs() < 1.0e-5);
    assert!((fast_sqrt(9.0) - 3.0).abs() < 1.0e-5);
    assert!((fast_sqrt(0.25) - 0.5).abs() < 1.0e-5);
    assert!((fast_tanh(0.0)).abs() < 1.0e-6);
    assert!((fast_tanh(10.0) - 1.0).abs() < 1.0e-5);
    assert!((fast_tanh(-10.0) + 1.0).abs() < 1.0e-5);
    assert!((fast_sin_tau(0.0)).abs() < 1.0e-5);
    assert!((fast_sin_tau(0.25) - 1.0).abs() < 1.0e-5);
    assert!((fast_sin_tau(0.75) + 1.0).abs() < 1.0e-5);
}
