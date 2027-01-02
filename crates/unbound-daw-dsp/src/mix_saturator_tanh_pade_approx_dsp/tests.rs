use super::*;

#[test]
fn pade_orders_are_odd_and_bounded() {
    let orders = [PadeOrder::Pade32, PadeOrder::Pade54, PadeOrder::Pade76];
    let inputs = [0.0_f64, 0.1, 0.5, 1.0, 2.0, 3.0, 4.5, 10.0, 100.0];
    for order in orders {
        assert_eq!(TanhPadeSaturator::eval_tanh_f64(0.0, order), 0.0);
        for &x in &inputs {
            let pos = TanhPadeSaturator::eval_tanh_f64(x, order);
            let neg = TanhPadeSaturator::eval_tanh_f64(-x, order);
            assert!((pos + neg).abs() < 1.0e-12);
            assert!(pos >= 0.0 && pos <= 1.0);
        }
        assert_eq!(TanhPadeSaturator::eval_tanh_f64(f64::INFINITY, order), 1.0);
        assert_eq!(
            TanhPadeSaturator::eval_tanh_f64(f64::NEG_INFINITY, order),
            -1.0
        );
    }
}

#[test]
fn pade_orders_are_monotonic() {
    let orders = [PadeOrder::Pade32, PadeOrder::Pade54, PadeOrder::Pade76];
    for order in orders {
        let mut prev = -1.0_f64;
        for i in -600..=600 {
            let x = f64::from(i) * 0.01;
            let y = TanhPadeSaturator::eval_tanh_f64(x, order);
            assert!(y >= prev - 1.0e-12);
            prev = y;
        }
    }
}

#[test]
fn pade_accuracy_improves_with_order() {
    let refs: [(f64, f64); 5] = [
        (0.5, 0.462_117_157_260_009_74),
        (1.0, 0.761_594_155_955_764_9),
        (2.0, 0.964_027_580_075_816_9),
        (3.0, 0.995_054_753_686_730_5),
        (4.0, 0.999_329_299_739_067),
    ];
    for &(x, expected) in &refs {
        let e32 = (TanhPadeSaturator::eval_tanh_f64(x, PadeOrder::Pade32) - expected).abs();
        let e54 = (TanhPadeSaturator::eval_tanh_f64(x, PadeOrder::Pade54) - expected).abs();
        let e76 = (TanhPadeSaturator::eval_tanh_f64(x, PadeOrder::Pade76) - expected).abs();
        assert!(e76 < 1.0e-3);
        assert!(e54 <= e32 + 1.0e-5);
        assert!(e76 <= e54 + 1.0e-5);
    }
}

#[test]
fn validation_rejects_invalid_configs_with_chinese_messages() {
    let cases = [
        SaturatorConfig {
            sample_rate_hz: 0.0,
            ..SaturatorConfig::default()
        },
        SaturatorConfig {
            drive: 0.01,
            ..SaturatorConfig::default()
        },
        SaturatorConfig {
            bias: 2.0,
            ..SaturatorConfig::default()
        },
        SaturatorConfig {
            mix: 1.2,
            ..SaturatorConfig::default()
        },
        SaturatorConfig {
            output_gain: -0.1,
            ..SaturatorConfig::default()
        },
        SaturatorConfig {
            compensation_amount: f32::NAN,
            ..SaturatorConfig::default()
        },
        SaturatorConfig {
            smoothing_ms: 999.0,
            ..SaturatorConfig::default()
        },
        SaturatorConfig {
            dc_block_hz: 200.0,
            ..SaturatorConfig::default()
        },
    ];
    for cfg in cases {
        let err = match TanhPadeSaturator::new(cfg) {
            Ok(_) => {
                assert!(false);
                return;
            }
            Err(e) => e,
        };
        let text = alloc_free_contains_cjk(err);
        assert!(text);
    }
}

fn alloc_free_contains_cjk(err: SaturatorError) -> bool {
    struct CjkProbe {
        found: bool,
    }
    impl fmt::Write for CjkProbe {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            for ch in s.chars() {
                if ('\u{4e00}'..='\u{9fff}').contains(&ch) {
                    self.found = true;
                }
            }
            Ok(())
        }
    }
    let mut probe = CjkProbe { found: false };
    let _ = fmt::Write::write_fmt(&mut probe, format_args!("{err}"));
    probe.found
}

#[test]
fn compensation_modes_behave_as_expected() {
    let base = SaturatorConfig {
        drive: 4.0,
        bias: 0.0,
        smoothing_ms: 0.0,
        dc_block_enabled: false,
        compensation_amount: 1.0,
        ..SaturatorConfig::default()
    };

    let none_gain = match TanhPadeSaturator::compute_compensation_for_config(&SaturatorConfig {
        compensation_mode: CompensationMode::None,
        ..base
    }) {
        Ok(g) => g,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((none_gain - 1.0).abs() < 1.0e-6);

    let small_gain = match TanhPadeSaturator::compute_compensation_for_config(&SaturatorConfig {
        compensation_mode: CompensationMode::SmallSignal,
        ..base
    }) {
        Ok(g) => g,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((small_gain - 0.25).abs() < 1.0e-5);

    let norm_gain = match TanhPadeSaturator::compute_compensation_for_config(&SaturatorConfig {
        compensation_mode: CompensationMode::NormalizedPeak,
        ..base
    }) {
        Ok(g) => g,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(norm_gain > 0.99 && norm_gain < 1.05);

    let hybrid_gain = match TanhPadeSaturator::compute_compensation_for_config(&SaturatorConfig {
        compensation_mode: CompensationMode::HybridRms,
        ..base
    }) {
        Ok(g) => g,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(hybrid_gain > small_gain && hybrid_gain < norm_gain);
}

#[test]
fn dry_mix_and_small_signal_unity_gain() {
    let dry_cfg = SaturatorConfig {
        mix: 0.0,
        smoothing_ms: 0.0,
        dc_block_enabled: false,
        ..SaturatorConfig::default()
    };
    let mut dry_sat = match TanhPadeSaturator::new(dry_cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let out = dry_sat.process_sample_mono(0.42);
    assert!((out - 0.42).abs() < 1.0e-6);

    let unity_cfg = SaturatorConfig {
        drive: 6.0,
        bias: 0.0,
        mix: 1.0,
        compensation_mode: CompensationMode::SmallSignal,
        smoothing_ms: 0.0,
        dc_block_enabled: false,
        order: PadeOrder::Pade76,
        ..SaturatorConfig::default()
    };
    let mut unity_sat = match TanhPadeSaturator::new(unity_cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let tiny = 0.001_f32;
    let shaped = unity_sat.process_sample_mono(tiny);
    assert!((shaped - tiny).abs() < 1.0e-5);
}

#[test]
fn stereo_processing_and_non_finite_guard() {
    let cfg = SaturatorConfig {
        drive: 3.0,
        bias: 0.25,
        smoothing_ms: 0.0,
        dc_block_enabled: true,
        ..SaturatorConfig::default()
    };
    let mut sat = match TanhPadeSaturator::new(cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let left_in = [0.0, 0.5, -0.5, f32::NAN, f32::INFINITY, 0.1];
    let right_in = [0.0, -0.5, 0.5, 0.2, -0.2, f32::NEG_INFINITY];
    let mut left_out = [0.0_f32; 6];
    let mut right_out = [0.0_f32; 6];
    assert_eq!(
        sat.process_block_stereo(&left_in, &right_in, &mut left_out, &mut right_out),
        Ok(())
    );
    for i in 0..6 {
        assert!(left_out[i].is_finite());
        assert!(right_out[i].is_finite());
    }
    assert_eq!(sat.telemetry().processed_samples, 12);

    let mut short = [0.0_f32; 3];
    assert_eq!(
        sat.process_block_mono(&left_in, &mut short),
        Err(SaturatorError::ChannelMismatch)
    );
    assert_eq!(
        sat.process_in_place_stereo(&mut left_out, &mut short),
        Err(SaturatorError::StereoLengthMismatch)
    );
}

#[test]
fn asymmetric_bias_dc_offset_is_suppressed() {
    let cfg = SaturatorConfig {
        drive: 2.5,
        bias: 0.6,
        smoothing_ms: 0.0,
        dc_block_enabled: true,
        dc_block_hz: 20.0,
        ..SaturatorConfig::default()
    };
    let mut sat = match TanhPadeSaturator::new(cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for _ in 0..1024 {
        let out = sat.process_sample_mono(0.0);
        assert!(out.abs() < 1.0e-6);
    }
    sat.reset();
    assert_eq!(sat.telemetry().processed_samples, 0);
}

#[test]
fn pure_core_math_helpers_are_accurate() {
    assert!((sqrt_f64(9.0) - 3.0).abs() < 1.0e-12);
    assert!((sqrt_f64(2.0) - core::f64::consts::SQRT_2).abs() < 1.0e-12);
    assert_eq!(sqrt_f64(-1.0), 0.0);
    assert!((exp_neg_f64(0.0) - 1.0).abs() < 1.0e-12);
    assert!((exp_neg_f64(1.0) - (1.0 / core::f64::consts::E)).abs() < 1.0e-10);
    assert!(exp_neg_f64(100.0) == 0.0);
}
