use super::*;

#[test]
fn neutral_curve_is_identity_and_monotonic() {
    let params = VelocityCurveParams::default_neutral();
    let lut = VelocityCurveLut::build(&params);
    assert!(lut.is_ok());
    if let Ok(table) = lut {
        assert_eq!(table.lookup(0), 0);
        for v in 1_u8..=127 {
            assert_eq!(table.lookup(v), v);
        }
        assert!(is_monotonic_non_decreasing(&table));
        assert_eq!(compute_dynamic_range(&table), 126);
    }
}

#[test]
fn compressor_attenuates_above_threshold_only() {
    let mut params = VelocityCurveParams::default_compressor();
    params.makeup_gain = 0.0;
    params.threshold = 80;
    params.ratio = 4.0;
    let below = map_velocity(&params, 60);
    assert!(below.is_ok());
    if let Ok(res) = below {
        assert_eq!(res.output_velocity, 60);
    }
    let above = map_velocity(&params, 120);
    assert!(above.is_ok());
    if let Ok(res) = above {
        assert_eq!(res.output_velocity, 90);
    }
}

#[test]
fn expander_pushes_quiet_notes_down_below_threshold() {
    let mut params = VelocityCurveParams::default_expander();
    params.tension = 0.0;
    params.threshold = 64;
    params.ratio = 2.0;
    let quiet = map_velocity(&params, 50);
    assert!(quiet.is_ok());
    if let Ok(res) = quiet {
        assert_eq!(res.output_velocity, 36);
    }
    let loud = map_velocity(&params, 100);
    assert!(loud.is_ok());
    if let Ok(res) = loud {
        assert_eq!(res.output_velocity, 100);
    }
}

#[test]
fn limiter_caps_output_at_threshold() {
    let params = VelocityCurveParams::default_limiter();
    let loud = map_velocity(&params, 127);
    assert!(loud.is_ok());
    if let Ok(res) = loud {
        assert_eq!(res.output_velocity, 100);
    }
}

#[test]
fn soft_knee_blends_smoothly_and_stays_monotonic() {
    let params = VelocityCurveParams::default_soft_knee();
    let lut = VelocityCurveLut::build(&params);
    assert!(lut.is_ok());
    if let Ok(table) = lut {
        assert!(is_monotonic_non_decreasing(&table));
        assert!(table.lookup(76) >= 76);
        assert!(table.lookup(127) <= 127);
    }
}

#[test]
fn gate_drops_or_clamps_below_threshold() {
    let mut params = VelocityCurveParams::default_gate();
    params.threshold = 30;
    params.clamp_policy = VelocityClampPolicy::DropBelowFloor;
    let dropped = map_velocity(&params, 20);
    assert!(dropped.is_ok());
    if let Ok(res) = dropped {
        assert!(res.dropped);
        assert_eq!(res.output_velocity, 0);
    }

    params.clamp_policy = VelocityClampPolicy::Clamp;
    params.min_out = 10;
    let clamped = map_velocity(&params, 20);
    assert!(clamped.is_ok());
    if let Ok(res) = clamped {
        assert!(!res.dropped);
        assert!(res.clamped_low);
        assert_eq!(res.output_velocity, 10);
    }
}

#[test]
fn clamp_bounds_and_bypass_behave_correctly() {
    let mut params = VelocityCurveParams::default_neutral();
    params.min_out = 25;
    params.max_out = 95;
    params.clamp_policy = VelocityClampPolicy::Clamp;

    let low = map_velocity(&params, 5);
    assert!(low.is_ok());
    if let Ok(res) = low {
        assert_eq!(res.output_velocity, 25);
        assert!(res.clamped_low);
    }

    let high = map_velocity(&params, 120);
    assert!(high.is_ok());
    if let Ok(res) = high {
        assert_eq!(res.output_velocity, 95);
        assert!(res.clamped_high);
    }

    params.bypass = true;
    let bypassed = map_velocity(&params, 120);
    assert!(bypassed.is_ok());
    if let Ok(res) = bypassed {
        assert_eq!(res.output_velocity, 120);
        assert!(!res.clamped_high);
    }
}

#[test]
fn deterministic_jitter_is_reproducible_and_bounded() {
    let mut seen_nonzero = false;
    for step in 0_u32..32 {
        let a = compute_deterministic_jitter(236, 42, step, 0, 8);
        let b = compute_deterministic_jitter(236, 42, step, 0, 8);
        assert_eq!(a, b);
        assert!(a >= -8 && a <= 8);
        if a != 0 {
            seen_nonzero = true;
        }
    }
    assert!(seen_nonzero);
    assert_eq!(compute_deterministic_jitter(236, 42, 0, 0, 0), 0);
}

#[test]
fn rounding_modes_distinguish_fractional_results() {
    let mut params = VelocityCurveParams::default_compressor();
    params.makeup_gain = 0.0;
    params.threshold = 80;
    params.ratio = 3.0;
    params.rounding = VelocityRoundingMode::Floor;
    let floor_res = map_velocity(&params, 82);
    params.rounding = VelocityRoundingMode::Ceil;
    let ceil_res = map_velocity(&params, 82);
    assert!(floor_res.is_ok());
    assert!(ceil_res.is_ok());
    if let (Ok(f_res), Ok(c_res)) = (floor_res, ceil_res) {
        assert_eq!(f_res.output_velocity, 80);
        assert_eq!(c_res.output_velocity, 81);
    }
}

#[test]
fn validation_rejects_bad_parameters_with_chinese_errors() {
    let mut p = VelocityCurveParams::default_neutral();
    p.threshold = 0;
    let err = p.validate();
    assert!(matches!(
        err,
        Err(VelocityCurveError::InvalidThreshold { threshold: 0 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("阈值无效"));
    }

    p = VelocityCurveParams::default_neutral();
    p.ratio = f64::NAN;
    let err = p.validate();
    assert!(matches!(
        err,
        Err(VelocityCurveError::NonFiniteParameter { field: "ratio" })
    ));

    p = VelocityCurveParams::default_neutral();
    p.min_out = 90;
    p.max_out = 40;
    let err = p.validate();
    assert!(matches!(
        err,
        Err(VelocityCurveError::InvalidVelocityRange { .. })
    ));

    p = VelocityCurveParams::default_neutral();
    p.jitter_amount = 80;
    let err = p.validate();
    assert!(matches!(
        err,
        Err(VelocityCurveError::InvalidJitterAmount { jitter_amount: 80 })
    ));
}

#[test]
fn preset_bank_supports_factory_register_and_remove() {
    let mut bank = VelocityCurvePresetBank::with_factory_presets();
    assert!(bank.len() >= 6);
    assert!(bank.get("drum_punch").is_ok());

    let added = bank.register("custom_soft", VelocityCurveParams::default_soft_knee());
    assert!(added.is_ok());
    assert!(matches!(
        bank.register("custom_soft", VelocityCurveParams::default_neutral()),
        Err(VelocityCurveError::PresetAlreadyExists { .. })
    ));
    assert!(matches!(
        bank.register("   ", VelocityCurveParams::default_neutral()),
        Err(VelocityCurveError::EmptyPresetName)
    ));
    assert!(bank.remove("custom_soft").is_ok());
    assert!(matches!(
        bank.get("custom_soft"),
        Err(VelocityCurveError::PresetNotFound { .. })
    ));
}

#[test]
fn batch_events_report_stats_and_changed_notes() {
    let mut params = VelocityCurveParams::default_compressor();
    params.threshold = 70;
    params.ratio = 2.0;
    params.makeup_gain = 0.0;
    params.jitter_amount = 3;
    params.seed = 99;

    let events = vec![
        VelocityNoteEvent {
            note_id: 1,
            note_number: 36,
            velocity: 60,
            step_index: 0,
            channel: 0,
        },
        VelocityNoteEvent {
            note_id: 2,
            note_number: 38,
            velocity: 110,
            step_index: 4,
            channel: 0,
        },
        VelocityNoteEvent {
            note_id: 3,
            note_number: 42,
            velocity: 0,
            step_index: 8,
            channel: 0,
        },
    ];

    let report_a = map_batch_events(&params, &events);
    let report_b = map_batch_events(&params, &events);
    assert!(report_a.is_ok());
    assert_eq!(report_a, report_b);
    if let Ok(report) = report_a {
        assert_eq!(report.stats.processed_count, 3);
        assert!(report.changed_notes.contains(&2));
        assert!(report.stats.mean_output > 0.0);
    }
}

#[test]
fn tension_endpoints_and_neutral_are_exact() {
    assert_eq!(apply_tension(0.0, 0.8), 0.0);
    assert_eq!(apply_tension(1.0, -0.8), 1.0);
    assert!((apply_tension(0.5, 0.0) - 0.5).abs() < 1e-12);
    assert!(apply_tension(0.5, 0.5) < 0.5);
    assert!(apply_tension(0.5, -0.5) > 0.5);
}
