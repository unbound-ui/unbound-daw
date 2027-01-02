use super::{
    AsymmetricPreset, DcBlocker, DiodeBranch, DiodeClipper, DiodeClipperConfig, DiodeClipperError,
    DiodeMaterial, StereoDiodeClipper, exp_f64,
};

fn sin_f64(x: f64) -> f64 {
    let mut reduced = x % core::f64::consts::TAU;
    if reduced > core::f64::consts::PI {
        reduced -= core::f64::consts::TAU;
    } else if reduced < -core::f64::consts::PI {
        reduced += core::f64::consts::TAU;
    }
    let x2 = reduced * reduced;
    let mut term = reduced;
    let mut sum = reduced;
    let mut n = 1usize;
    while n <= 12 {
        let denom = ((2 * n) * (2 * n + 1)) as f64;
        term = -term * x2 / denom;
        sum += term;
        n += 1;
    }
    sum
}

#[test]
fn exp_f64_matches_reference_identities() {
    assert!((exp_f64(0.0) - 1.0).abs() < 1.0e-15);
    assert!((exp_f64(1.0) - core::f64::consts::E).abs() < 1.0e-14);
    assert!((exp_f64(-1.0) - (1.0 / core::f64::consts::E)).abs() < 1.0e-14);
    let lhs = exp_f64(2.5) * exp_f64(-1.25);
    let rhs = exp_f64(1.25);
    assert!((lhs - rhs).abs() < 1.0e-13);
    assert_eq!(exp_f64(f64::NAN), 0.0);
    assert_eq!(exp_f64(f64::INFINITY), 0.0);
    assert_eq!(exp_f64(-800.0), 0.0);
}

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_messages() {
    let cases: [(&str, DiodeClipperConfig, DiodeClipperError); 12] = [
        (
            "sr",
            DiodeClipperConfig {
                sample_rate_hz: 0.0,
                ..DiodeClipperConfig::default()
            },
            DiodeClipperError::InvalidSampleRate,
        ),
        (
            "res",
            DiodeClipperConfig {
                series_resistance_ohm: -10.0,
                ..DiodeClipperConfig::default()
            },
            DiodeClipperError::InvalidResistance,
        ),
        (
            "cap",
            DiodeClipperConfig {
                shunt_capacitance_f: f64::NAN,
                ..DiodeClipperConfig::default()
            },
            DiodeClipperError::InvalidCapacitance,
        ),
        (
            "vt",
            DiodeClipperConfig {
                thermal_voltage_v: 0.0,
                ..DiodeClipperConfig::default()
            },
            DiodeClipperError::InvalidThermalVoltage,
        ),
        (
            "is",
            DiodeClipperConfig {
                positive_branch: DiodeBranch {
                    material: DiodeMaterial::Custom {
                        saturation_current_a: 0.0,
                        ideality_factor: 1.5,
                    },
                    series_count: 1,
                },
                ..DiodeClipperConfig::default()
            },
            DiodeClipperError::InvalidSaturationCurrent,
        ),
        (
            "eta",
            DiodeClipperConfig {
                negative_branch: DiodeBranch {
                    material: DiodeMaterial::Custom {
                        saturation_current_a: 1.0e-9,
                        ideality_factor: 0.1,
                    },
                    series_count: 1,
                },
                ..DiodeClipperConfig::default()
            },
            DiodeClipperError::InvalidIdealityFactor,
        ),
        (
            "count",
            DiodeClipperConfig {
                positive_branch: DiodeBranch {
                    material: DiodeMaterial::Silicon,
                    series_count: 0,
                },
                ..DiodeClipperConfig::default()
            },
            DiodeClipperError::InvalidSeriesCount,
        ),
        (
            "tol",
            DiodeClipperConfig {
                tolerance_a: 0.0,
                ..DiodeClipperConfig::default()
            },
            DiodeClipperError::InvalidTolerance,
        ),
        (
            "max_iter",
            DiodeClipperConfig {
                max_iterations: 0,
                ..DiodeClipperConfig::default()
            },
            DiodeClipperError::InvalidMaxIterations,
        ),
        (
            "gain",
            DiodeClipperConfig {
                input_gain: -1.0,
                ..DiodeClipperConfig::default()
            },
            DiodeClipperError::InvalidGain,
        ),
        (
            "mix",
            DiodeClipperConfig {
                wet_mix: 1.5,
                ..DiodeClipperConfig::default()
            },
            DiodeClipperError::InvalidMix,
        ),
        (
            "dc",
            DiodeClipperConfig {
                dc_blocker_cutoff_hz: 20_000.0,
                ..DiodeClipperConfig::default()
            },
            DiodeClipperError::InvalidDcBlockerCutoff,
        ),
    ];

    for (_, cfg, expected) in cases {
        let res = DiodeClipper::new(cfg);
        assert_eq!(res.err(), Some(expected));
        assert!(!expected.message().is_empty());
        assert!(!expected.message().is_ascii());
    }
}

#[test]
fn symmetric_silicon_clips_evenly_and_converges_tightly() {
    let Ok(mut cfg) = DiodeClipperConfig::with_preset(48_000.0, AsymmetricPreset::SymmetricSilicon)
    else {
        assert!(false);
        return;
    };
    cfg.input_gain = 10.0;
    cfg.dc_blocker_enabled = false;

    let Ok(mut clipper) = DiodeClipper::new(cfg) else {
        assert!(false);
        return;
    };

    let mut max_pos = 0.0_f64;
    let mut min_neg = 0.0_f64;
    let freq = 200.0;
    for i in 0..480 {
        let phase = core::f64::consts::TAU * freq * (i as f64) / 48_000.0;
        let out = clipper.process_sample(sin_f64(phase));
        if out > max_pos {
            max_pos = out;
        }
        if out < min_neg {
            min_neg = out;
        }
    }

    assert!(max_pos > 0.45 && max_pos < 0.85);
    assert!((max_pos + min_neg).abs() < 0.01);
    let stats = clipper.stats();
    assert_eq!(stats.total_samples, 480);
    assert_eq!(stats.non_converged_count, 0);
    assert!(stats.average_iterations() < 12.0);
}

#[test]
fn asymmetric_silicon_two_to_one_clips_higher_on_positive_half() {
    let Ok(mut cfg) =
        DiodeClipperConfig::with_preset(48_000.0, AsymmetricPreset::AsymmetricSiliconTwoToOne)
    else {
        assert!(false);
        return;
    };
    cfg.input_gain = 12.0;
    cfg.dc_blocker_enabled = false;

    let Ok(mut clipper) = DiodeClipper::new(cfg) else {
        assert!(false);
        return;
    };

    let mut max_pos = 0.0_f64;
    let mut min_neg = 0.0_f64;
    for i in 0..480 {
        let phase = core::f64::consts::TAU * 200.0 * (i as f64) / 48_000.0;
        let out = clipper.process_sample(sin_f64(phase));
        if out > max_pos {
            max_pos = out;
        }
        if out < min_neg {
            min_neg = out;
        }
    }

    assert!(max_pos > (-min_neg) * 1.6);
    assert!(max_pos > 1.0 && max_pos < 1.6);
    assert!((-min_neg) > 0.5 && (-min_neg) < 0.85);
    assert_eq!(clipper.stats().non_converged_count, 0);
}

#[test]
fn led_silicon_and_silicon_germanium_exhibit_distinct_thresholds() {
    let Ok(mut led_si_cfg) =
        DiodeClipperConfig::with_preset(48_000.0, AsymmetricPreset::LedSilicon)
    else {
        assert!(false);
        return;
    };
    led_si_cfg.input_gain = 15.0;
    led_si_cfg.dc_blocker_enabled = false;

    let Ok(mut si_ge_cfg) =
        DiodeClipperConfig::with_preset(48_000.0, AsymmetricPreset::SiliconGermanium)
    else {
        assert!(false);
        return;
    };
    si_ge_cfg.input_gain = 15.0;
    si_ge_cfg.dc_blocker_enabled = false;

    let Ok(mut led_si) = DiodeClipper::new(led_si_cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut si_ge) = DiodeClipper::new(si_ge_cfg) else {
        assert!(false);
        return;
    };

    let mut led_pos = 0.0_f64;
    let mut si_pos = 0.0_f64;
    let mut ge_neg = 0.0_f64;

    for i in 0..480 {
        let phase = core::f64::consts::TAU * 200.0 * (i as f64) / 48_000.0;
        let x = sin_f64(phase);
        let y_led_si = led_si.process_sample(x);
        let y_si_ge = si_ge.process_sample(x);
        if y_led_si > led_pos {
            led_pos = y_led_si;
        }
        if y_si_ge > si_pos {
            si_pos = y_si_ge;
        }
        if y_si_ge < ge_neg {
            ge_neg = y_si_ge;
        }
    }

    assert!(led_pos > 1.5);
    assert!(led_pos > si_pos * 2.0);
    assert!(si_pos > (-ge_neg) * 1.5);
    assert!((-ge_neg) < 0.45);
    assert_eq!(led_si.stats().non_converged_count, 0);
    assert_eq!(si_ge.stats().non_converged_count, 0);
}

#[test]
fn dc_blocker_suppresses_asymmetric_dc_offset() {
    let Ok(mut raw_cfg) = DiodeClipperConfig::with_preset(48_000.0, AsymmetricPreset::LedGermanium)
    else {
        assert!(false);
        return;
    };
    raw_cfg.input_gain = 10.0;
    raw_cfg.dc_blocker_enabled = false;

    let mut blocked_cfg = raw_cfg;
    blocked_cfg.dc_blocker_enabled = true;
    blocked_cfg.dc_blocker_cutoff_hz = 20.0;

    let Ok(mut raw_clipper) = DiodeClipper::new(raw_cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut blocked_clipper) = DiodeClipper::new(blocked_cfg) else {
        assert!(false);
        return;
    };

    let mut raw_sum = 0.0_f64;
    let mut blocked_sum = 0.0_f64;
    let total = 4800usize;
    let measure_start = 3840usize;
    let measure_count = (total - measure_start) as f64;

    for i in 0..total {
        let phase = core::f64::consts::TAU * 250.0 * (i as f64) / 48_000.0;
        let x = sin_f64(phase);
        let y_raw = raw_clipper.process_sample(x);
        let y_blk = blocked_clipper.process_sample(x);
        if i >= measure_start {
            raw_sum += y_raw;
            blocked_sum += y_blk;
        }
    }

    let raw_dc = (raw_sum / measure_count).abs();
    let blocked_dc = (blocked_sum / measure_count).abs();
    assert!(raw_dc > 0.25);
    assert!(blocked_dc < 0.03);
    assert!(blocked_dc < raw_dc * 0.15);
}

#[test]
fn non_finite_inputs_are_sanitized_without_state_poisoning() {
    let Ok(mut clipper) = DiodeClipper::new(DiodeClipperConfig::default()) else {
        assert!(false);
        return;
    };

    let bad_inputs = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.5, -0.5];
    for x in bad_inputs {
        let y = clipper.process_sample(x);
        assert!(y.is_finite());
    }

    assert_eq!(clipper.stats().non_finite_input_count, 3);
    let follow_up = clipper.process_sample(0.25);
    assert!(follow_up.is_finite());
}

#[test]
fn max_iteration_guard_protects_under_extreme_budget_and_drive() {
    let mut cfg = DiodeClipperConfig::default();
    cfg.input_gain = 200.0;
    cfg.max_iterations = 1;
    cfg.tolerance_a = 1.0e-12;

    let Ok(mut clipper) = DiodeClipper::new(cfg) else {
        assert!(false);
        return;
    };

    let out = clipper.process_sample(1.0);
    assert!(out.is_finite());
    assert!(clipper.stats().max_iterations_used <= 1);
    assert_eq!(clipper.stats().non_converged_count, 1);
}

#[test]
fn diode_current_is_strictly_monotonic_and_positive_conductance() {
    let Ok(clipper) = DiodeClipper::new(DiodeClipperConfig::default()) else {
        assert!(false);
        return;
    };

    let mut prev_i = f64::NEG_INFINITY;
    let mut idx = -40i32;
    while idx <= 40 {
        let v = (idx as f64) * 0.1;
        let (i_d, g_d) = clipper.diode_current_and_conductance(v);
        assert!(i_d.is_finite());
        assert!(g_d.is_finite() && g_d > 0.0);
        assert!(i_d > prev_i);
        prev_i = i_d;
        idx += 1;
    }
}

#[test]
fn reset_and_stereo_block_processing_are_deterministic() {
    let cfg = DiodeClipperConfig::default();
    let Ok(mut stereo) = StereoDiodeClipper::new(cfg) else {
        assert!(false);
        return;
    };

    let mut left_a = [0.2, 0.6, -0.4, -0.9, 0.1, 0.0];
    let mut right_a = left_a;
    stereo.process_stereo_blocks(&mut left_a, &mut right_a);
    assert_eq!(left_a, right_a);

    stereo.reset();
    let mut left_b = [0.2, 0.6, -0.4, -0.9, 0.1, 0.0];
    let mut right_b = left_b;
    stereo.process_stereo_blocks(&mut left_b, &mut right_b);
    assert_eq!(left_a, left_b);

    let Ok(mut mono) = DiodeClipper::new(cfg) else {
        assert!(false);
        return;
    };
    let mut f32_buf = [0.2_f32, f32::NAN, -0.5_f32, 0.8_f32];
    mono.process_f32_block(&mut f32_buf);
    for sample in f32_buf {
        assert!(sample.is_finite());
    }
}

#[test]
fn dc_blocker_attenuates_constant_signal_to_near_zero() {
    let Ok(mut blocker) = DcBlocker::new(48_000.0, 20.0) else {
        assert!(false);
        return;
    };
    assert!(blocker.pole() > 0.99 && blocker.pole() < 1.0);
    let mut last = 0.0_f64;
    for _ in 0..4000 {
        last = blocker.process_sample(1.0);
    }
    assert!(last.abs() < 1.0e-3);
}
