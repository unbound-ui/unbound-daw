use super::*;
use core::f64::consts::PI;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn measure_steady_sine_gain_db(proc: &mut TiltBaxandallProcessor, freq_hz: f64) -> f64 {
    let sr = proc.config().sample_rate;
    let settle_samples = (sr * 0.15) as usize;
    let measure_samples = (sr * 0.1) as usize;
    let total = settle_samples + measure_samples;
    let mut sum_sq_in = 0.0;
    let mut sum_sq_out = 0.0;
    for i in 0..total {
        let phase = 2.0 * PI * freq_hz * (i as f64) / sr;
        let x = 0.25 * phase.sin();
        let y = proc.process_sample_mono(x);
        if i >= settle_samples {
            sum_sq_in += x * x;
            sum_sq_out += y * y;
        }
    }
    let rms_in = (sum_sq_in / (measure_samples as f64)).sqrt();
    let rms_out = (sum_sq_out / (measure_samples as f64)).sqrt();
    20.0 * (rms_out / rms_in).log10()
}

#[test]
fn pure_core_math_matches_std_reference() {
    for &x in &[0.001_f64, 0.25, 0.5, 1.0, 2.0, 7.5, 100.0] {
        assert!(approx_eq(sqrt_f64(x), x.sqrt(), 1.0e-11));
        assert!(approx_eq(ln_f64(x), x.ln(), 1.0e-10));
        assert!(approx_eq(log10_f64(x), x.log10(), 1.0e-10));
    }
    for &db in &[-24.0_f64, -12.0, -6.0, 0.0, 3.0, 6.0, 12.0, 18.0] {
        let lin = db_to_lin(db);
        assert!(approx_eq(lin, 10.0_f64.powf(db / 20.0), 1.0e-10));
        assert!(approx_eq(lin_to_db(lin), db, 1.0e-9));
    }
    for step in -20..=20 {
        let angle = (step as f64) * 0.37;
        let (s, c) = sin_cos_f64(angle);
        assert!(approx_eq(s, angle.sin(), 1.0e-8));
        assert!(approx_eq(c, angle.cos(), 1.0e-8));
    }
    for &x in &[-10.0_f64, -1.0, -0.3, 0.0, 0.5, 1.0, 5.0] {
        assert!(approx_eq(atan_f64(x), x.atan(), 1.0e-9));
    }
}

#[test]
fn config_validation_reports_chinese_errors() {
    let base = TiltBaxandallConfig::default();

    let mut cfg = base;
    cfg.sample_rate = 1_000.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(TiltBaxandallError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    let mut cfg = base;
    cfg.pivot_hz = 30_000.0;
    assert_eq!(
        cfg.validate().err(),
        Some(TiltBaxandallError::InvalidPivotFrequency)
    );

    let mut cfg = base;
    cfg.tilt_db = 24.0;
    assert_eq!(
        cfg.validate().err(),
        Some(TiltBaxandallError::InvalidTiltDb)
    );

    let mut cfg = base;
    cfg.low_shelf_db = -25.0;
    assert_eq!(
        cfg.validate().err(),
        Some(TiltBaxandallError::InvalidShelfGainDb)
    );

    let mut cfg = base;
    cfg.high_shelf_db = f64::NAN;
    assert_eq!(
        cfg.validate().err(),
        Some(TiltBaxandallError::InvalidShelfGainDb)
    );

    let mut cfg = base;
    cfg.shelf_spread_octaves = 5.0;
    assert_eq!(
        cfg.validate().err(),
        Some(TiltBaxandallError::InvalidShelfSpread)
    );

    let mut cfg = base;
    cfg.shelf_slope = 0.01;
    assert_eq!(
        cfg.validate().err(),
        Some(TiltBaxandallError::InvalidShelfSlope)
    );

    let mut cfg = base;
    cfg.low_cut_hz = -1.0;
    assert_eq!(
        cfg.validate().err(),
        Some(TiltBaxandallError::InvalidLowCutHz)
    );

    let mut cfg = base;
    cfg.high_cut_hz = 25_000.0;
    assert_eq!(
        cfg.validate().err(),
        Some(TiltBaxandallError::InvalidHighCutHz)
    );

    let mut cfg = base;
    cfg.output_trim_db = 30.0;
    assert_eq!(
        cfg.validate().err(),
        Some(TiltBaxandallError::InvalidOutputTrimDb)
    );

    let mut cfg = base;
    cfg.smoothing_ms = 999.0;
    assert_eq!(
        cfg.validate().err(),
        Some(TiltBaxandallError::InvalidSmoothingMs)
    );

    assert_eq!(
        TiltBaxandallProcessor::with_channels(base, 0).err(),
        Some(TiltBaxandallError::InvalidChannelCount)
    );
    assert_eq!(
        TiltBaxandallProcessor::with_channels(base, 9).err(),
        Some(TiltBaxandallError::InvalidChannelCount)
    );
}

#[test]
fn tilt_eq_anchors_pivot_at_zero_db() {
    for &pivot in &[250.0_f64, 1_000.0, 4_000.0] {
        for &tilt in &[-12.0_f64, -6.0, 6.0, 12.0] {
            let cfg = TiltBaxandallConfig {
                sample_rate: 48_000.0,
                mode: EqMode::TiltOnly,
                pivot_hz: pivot,
                tilt_db: tilt,
                smoothing_ms: 0.0,
                ..TiltBaxandallConfig::default()
            };
            let proc_res = TiltBaxandallProcessor::new(cfg);
            assert!(proc_res.is_ok());
            if let Ok(proc) = proc_res {
                let pivot_err = proc.pivot_symmetry_error_db();
                assert!(
                    pivot_err < 0.05,
                    "pivot_err={} for pivot={} tilt={}",
                    pivot_err,
                    pivot,
                    tilt
                );
                let low_db = proc.combined_magnitude_db(30.0);
                let high_db = proc.combined_magnitude_db(16_000.0);
                if tilt > 0.0 {
                    assert!(high_db > 0.0 && low_db < 0.0);
                    assert!(approx_eq(high_db, tilt * 0.5, 0.35));
                    assert!(approx_eq(low_db, -tilt * 0.5, 0.35));
                } else {
                    assert!(high_db < 0.0 && low_db > 0.0);
                    assert!(approx_eq(high_db, tilt * 0.5, 0.35));
                    assert!(approx_eq(low_db, -tilt * 0.5, 0.35));
                }
            }
        }
    }
}

#[test]
fn baxandall_symmetric_shelf_frequencies_are_geometrically_centered() {
    let cfg = TiltBaxandallConfig {
        sample_rate: 96_000.0,
        mode: EqMode::BaxandallShelf,
        pivot_hz: 1_000.0,
        shelf_spread_octaves: 1.5,
        low_shelf_db: -4.0,
        high_shelf_db: 4.0,
        smoothing_ms: 0.0,
        ..TiltBaxandallConfig::default()
    };
    let (low_hz, high_hz) = cfg.symmetric_shelf_frequencies();
    let geom_mean = (low_hz * high_hz).sqrt();
    assert!(approx_eq(geom_mean, cfg.pivot_hz, 1.0e-6));

    let proc_res = TiltBaxandallProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(proc) = proc_res {
        assert!(proc.pivot_symmetry_error_db() < 0.05);
        assert!(approx_eq(proc.combined_magnitude_db(20.0), -4.0, 0.25));
        assert!(approx_eq(proc.combined_magnitude_db(30_000.0), 4.0, 0.25));
    }
}

#[test]
fn steady_state_sine_matches_analytical_response() {
    let cfg = TiltBaxandallConfig {
        sample_rate: 48_000.0,
        mode: EqMode::HybridTiltBaxandall,
        pivot_hz: 1_000.0,
        tilt_db: 6.0,
        low_shelf_db: -2.0,
        high_shelf_db: 3.0,
        shelf_spread_octaves: 1.0,
        shelf_slope: 0.65,
        output_trim_db: -1.5,
        smoothing_ms: 0.0,
        ..TiltBaxandallConfig::default()
    };
    let proc_res = TiltBaxandallProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        assert_eq!(proc.latency_samples(), 0);
        for &freq in &[80.0_f64, 250.0, 1_000.0, 4_000.0, 10_000.0] {
            let expected = proc.combined_magnitude_db(freq);
            proc.reset();
            let measured = measure_steady_sine_gain_db(&mut proc, freq);
            assert!(
                approx_eq(measured, expected, 0.15),
                "freq={} expected={} measured={}",
                freq,
                expected,
                measured
            );
        }
    }
}

#[test]
fn flat_auto_bypass_and_manual_bypass_are_transparent() {
    let cfg = TiltBaxandallConfig::default();
    let proc_res = TiltBaxandallProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        assert!(proc.is_flat());
        assert!(!proc.is_active());
        let samples = [0.0_f64, 0.25, -0.5, 0.75, -0.125];
        let mut out = [0.0_f64; 5];
        assert!(proc.process_block_mono(&samples, &mut out).is_ok());
        assert_eq!(samples, out);
    }

    let bypassed = TiltBaxandallConfig {
        tilt_db: 9.0,
        bypass: true,
        ..TiltBaxandallConfig::default()
    };
    let proc_res = TiltBaxandallProcessor::new(bypassed);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        assert!(!proc.is_active());
        assert_eq!(proc.combined_magnitude_db(100.0), 0.0);
        assert_eq!(proc.process_sample_mono(0.42), 0.42);
    }
}

#[test]
fn low_cut_and_high_cut_attenuate_extremes() {
    let cfg = TiltBaxandallConfig {
        sample_rate: 48_000.0,
        mode: EqMode::TiltOnly,
        low_cut_hz: 120.0,
        high_cut_hz: 8_000.0,
        smoothing_ms: 0.0,
        ..TiltBaxandallConfig::default()
    };
    let proc_res = TiltBaxandallProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(proc) = proc_res {
        assert!(approx_eq(proc.combined_magnitude_db(120.0), -3.0, 0.25));
        assert!(approx_eq(proc.combined_magnitude_db(8_000.0), -3.0, 0.25));
        assert!(proc.combined_magnitude_db(30.0) < -20.0);
        assert!(proc.combined_magnitude_db(18_000.0) < -15.0);
        assert!(approx_eq(proc.combined_magnitude_db(1_000.0), 0.0, 0.1));
    }
}

#[test]
fn smoothing_converges_without_non_finite_values() {
    let initial = TiltBaxandallConfig {
        sample_rate: 48_000.0,
        mode: EqMode::TiltOnly,
        tilt_db: 0.0,
        smoothing_ms: 5.0,
        auto_bypass_flat: false,
        ..TiltBaxandallConfig::default()
    };
    let proc_res = TiltBaxandallProcessor::new(initial);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let target = TiltBaxandallConfig {
            tilt_db: 8.0,
            ..initial
        };
        assert!(proc.set_config(target).is_ok());
        for i in 0..4_000 {
            let x = 0.2 * ((i as f64) * 0.13).sin();
            let y = proc.process_sample_mono(x);
            assert!(y.is_finite());
        }
        let meters = proc.meter_snapshot();
        assert!(approx_eq(meters.smoothed_tilt_db, 8.0, 0.05));
        assert!(meters.active);
        assert!(meters.input_peak_db > -20.0);
        assert!(meters.output_peak_db > -20.0);
    }
}

#[test]
fn mid_side_wrapper_isolates_mid_and_side_processing() {
    let mid_cfg = TiltBaxandallConfig {
        sample_rate: 48_000.0,
        mode: EqMode::TiltOnly,
        output_trim_db: 6.0,
        smoothing_ms: 0.0,
        ..TiltBaxandallConfig::default()
    };
    let side_cfg = TiltBaxandallConfig {
        sample_rate: 48_000.0,
        mode: EqMode::TiltOnly,
        output_trim_db: -6.0,
        smoothing_ms: 0.0,
        ..TiltBaxandallConfig::default()
    };
    let ms_res = TiltBaxandallMidSide::new(mid_cfg, side_cfg);
    assert!(ms_res.is_ok());
    if let Ok(mut ms) = ms_res {
        let (l_mid, r_mid) = ms.process_sample(0.25, 0.25);
        assert!(approx_eq(l_mid, r_mid, 1.0e-9));
        assert!(approx_eq(l_mid, 0.25 * db_to_lin(6.0), 1.0e-4));

        let (l_side, r_side) = ms.process_sample(0.25, -0.25);
        assert!(approx_eq(l_side, -r_side, 1.0e-9));
        assert!(approx_eq(l_side, 0.25 * db_to_lin(-6.0), 1.0e-4));

        ms.reset();
        let left_in = [0.2_f64, 0.2, 0.2];
        let right_in = [0.2_f64, 0.2, 0.2];
        let mut left_out = [0.0_f64; 3];
        let mut right_out = [0.0_f64; 3];
        assert!(
            ms.process_block(&left_in, &right_in, &mut left_out, &mut right_out)
                .is_ok()
        );
        assert!(approx_eq(left_out[0], right_out[0], 1.0e-9));
    }
}

#[test]
fn stereo_f32_and_error_guards_work() {
    let cfg = TiltBaxandallConfig {
        mode: EqMode::TiltOnly,
        tilt_db: 4.0,
        smoothing_ms: 0.0,
        ..TiltBaxandallConfig::default()
    };
    let proc_res = TiltBaxandallProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let mut buf = [0.1_f32, -0.2, 0.3, -0.1];
        assert!(proc.process_in_place_f32(&mut buf, 0).is_ok());
        for &s in &buf {
            assert!(s.is_finite());
        }
        assert_eq!(
            proc.process_in_place_f32(&mut buf, 2).err(),
            Some(TiltBaxandallError::InvalidChannelIndex)
        );
        let in_buf = [0.1_f64, 0.2];
        let mut out_short = [0.0_f64; 1];
        assert_eq!(
            proc.process_block_mono(&in_buf, &mut out_short).err(),
            Some(TiltBaxandallError::BufferLengthMismatch)
        );
        let nan_buf = [0.1_f64, f64::NAN];
        let mut out_ok = [0.0_f64; 2];
        assert_eq!(
            proc.process_block_mono(&nan_buf, &mut out_ok).err(),
            Some(TiltBaxandallError::NonFiniteInput)
        );
    }
}
