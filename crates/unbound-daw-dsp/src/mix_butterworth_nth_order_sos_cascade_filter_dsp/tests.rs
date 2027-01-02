use super::*;

fn assert_close(actual: f64, expected: f64, tol: f64) {
    assert!(
        abs_f64(actual - expected) <= tol,
        "actual={actual}, expected={expected}, tol={tol}"
    );
}

#[test]
fn math_primitives_high_precision() {
    assert_close(sqrt_f64(2.0), 1.414_213_562_373_095_1, 1.0e-14);
    assert_close(sqrt_f64(0.25), 0.5, 1.0e-14);
    assert_close(sin_f64(0.0), 0.0, 1.0e-14);
    assert_close(sin_f64(PI * 0.5), 1.0, 1.0e-14);
    assert_close(sin_f64(-PI / 6.0), -0.5, 1.0e-14);
    let (s, c) = sin_cos_f64(PI / 4.0);
    assert_close(s, 0.707_106_781_186_547_6, 1.0e-14);
    assert_close(c, 0.707_106_781_186_547_6, 1.0e-14);
    assert_close(tan_f64(PI / 4.0), 1.0, 1.0e-14);
    assert_close(ln_f64(core::f64::consts::E), 1.0, 1.0e-13);
    assert_close(ln_f64(2.0), LN_2, 1.0e-13);
    assert_close(log10_f64(1000.0), 3.0, 1.0e-12);
    assert_close(log10_f64(0.01), -2.0, 1.0e-12);
}

#[test]
fn config_validation_and_chinese_messages() {
    let bad_sr = ButterworthConfig::low_pass(4, 0.0, 1000.0);
    assert_eq!(
        ButterworthSosFilter::new(bad_sr),
        Err(ButterworthError::InvalidSampleRate)
    );
    assert!(
        ButterworthError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let bad_order = ButterworthConfig::low_pass(max_order() + 1, 48_000.0, 1000.0);
    assert_eq!(
        ButterworthSosFilter::new(bad_order),
        Err(ButterworthError::InvalidOrder)
    );
    assert!(ButterworthError::InvalidOrder.message_zh().contains("阶数"));

    let bad_cutoff = ButterworthConfig::high_pass(2, 48_000.0, 24_000.0);
    assert_eq!(
        ButterworthSosFilter::new(bad_cutoff),
        Err(ButterworthError::InvalidCutoffFrequency)
    );
    assert!(
        ButterworthError::InvalidCutoffFrequency
            .message_zh()
            .contains("截止频率")
    );

    let bad_bp_edges = ButterworthConfig::band_pass(4, 48_000.0, 4000.0, 1000.0);
    assert_eq!(
        ButterworthSosFilter::new(bad_bp_edges),
        Err(ButterworthError::InvalidBandEdges)
    );
    assert!(
        ButterworthError::InvalidBandEdges
            .message_zh()
            .contains("下截止频率")
    );

    let bad_bp_order =
        ButterworthConfig::band_pass(max_bandpass_order() + 1, 48_000.0, 200.0, 2000.0);
    assert_eq!(
        ButterworthSosFilter::new(bad_bp_order),
        Err(ButterworthError::InvalidOrder)
    );
}

#[test]
fn lowpass_minus_3db_cutoff_all_orders() {
    let sr = 48_000.0;
    let fc = 1_000.0;
    let orders = [1usize, 2, 3, 4, 5, 6, 8, 12, 16];
    let mut idx = 0usize;
    while idx < orders.len() {
        let order = orders[idx];
        let cfg = ButterworthConfig::low_pass(order, sr, fc);
        let filter = ButterworthSosFilter::new(cfg).ok();
        assert!(filter.is_some());
        if let Some(f) = filter {
            assert!(f.is_stable());
            assert_eq!(f.order(), order);
            assert_eq!(f.section_count(), order.div_ceil(2));
            assert_close(f.magnitude_db_at(0.0), 0.0, 1.0e-9);
            assert_close(f.magnitude_db_at(fc), -3.010_299_956_6, 1.0e-4);
            assert_close(f.slope_db_per_octave(), 6.0 * (order as f64), 1.0e-12);
            assert!(f.magnitude_db_at(sr * 0.5) < -100.0);
        }
        idx += 1;
    }
}

#[test]
fn highpass_minus_3db_cutoff_all_orders() {
    let sr = 48_000.0;
    let fc = 2_000.0;
    let orders = [1usize, 2, 3, 4, 5, 6, 8, 12, 16];
    let mut idx = 0usize;
    while idx < orders.len() {
        let order = orders[idx];
        let cfg = ButterworthConfig::high_pass(order, sr, fc);
        let filter = ButterworthSosFilter::new(cfg).ok();
        assert!(filter.is_some());
        if let Some(f) = filter {
            assert!(f.is_stable());
            assert_eq!(f.order(), order);
            assert_eq!(f.section_count(), order.div_ceil(2));
            assert_close(f.magnitude_db_at(sr * 0.5), 0.0, 1.0e-9);
            assert_close(f.magnitude_db_at(fc), -3.010_299_956_6, 1.0e-4);
            assert!(f.magnitude_db_at(0.0) < -100.0);
        }
        idx += 1;
    }
}

#[test]
fn lowpass_rolloff_slope_and_dc_unity() {
    let sr = 192_000.0;
    let fc = 1_000.0;
    let cfg = ButterworthConfig::low_pass(4, sr, fc);
    let filter = ButterworthSosFilter::new(cfg).ok();
    assert!(filter.is_some());
    if let Some(f) = filter {
        let db_4k = f.magnitude_db_at(4_000.0);
        let db_8k = f.magnitude_db_at(8_000.0);
        assert_close(db_4k - db_8k, 24.0, 0.25);
        assert_close(f.magnitude_response_at(10.0), 1.0, 1.0e-6);
    }
}

#[test]
fn bandpass_cascade_passband_and_stopbands() {
    let sr = 48_000.0;
    let cfg = ButterworthConfig::band_pass(4, sr, 400.0, 4_000.0);
    let filter = ButterworthSosFilter::new(cfg).ok();
    assert!(filter.is_some());
    if let Some(f) = filter {
        assert!(f.is_stable());
        assert_eq!(f.section_count(), 4);
        assert_close(f.magnitude_db_at(1_265.0), 0.0, 0.15);
        assert!(f.magnitude_db_at(50.0) < -60.0);
        assert!(f.magnitude_db_at(16_000.0) < -40.0);
    }
}

#[test]
fn extreme_cutoffs_remain_stable() {
    let sr = 48_000.0;
    let cutoffs = [20.0, 80.0, 1_000.0, 10_000.0, 19_000.0, 22_000.0];
    let mut c_idx = 0usize;
    while c_idx < cutoffs.len() {
        let fc = cutoffs[c_idx];
        let mut order = 1usize;
        while order <= max_order() {
            let lp = ButterworthSosFilter::new(ButterworthConfig::low_pass(order, sr, fc));
            let hp = ButterworthSosFilter::new(ButterworthConfig::high_pass(order, sr, fc));
            assert!(lp.is_ok());
            assert!(hp.is_ok());
            if let Ok(f) = lp {
                assert!(f.is_stable());
            }
            if let Ok(f) = hp {
                assert!(f.is_stable());
            }
            order += 1;
        }
        c_idx += 1;
    }
}

#[test]
fn time_domain_sine_matches_frequency_response() {
    let sr = 48_000.0;
    let fc = 1_000.0;
    let cfg = ButterworthConfig::low_pass(6, sr, fc);
    let mut filter = match ButterworthSosFilter::new(cfg) {
        Ok(f) => f,
        Err(e) => panic_free_fail(e),
    };
    let test_freq = 2_000.0;
    let expected_mag = filter.magnitude_response_at(test_freq);
    let mut peak = 0.0;
    let total_samples = 4_000usize;
    let mut n = 0usize;
    while n < total_samples {
        let x = sin_f64(TAU * test_freq * (n as f64) / sr);
        let y = filter.process_sample(x);
        if n >= 2_500 {
            let ay = abs_f64(y);
            if ay > peak {
                peak = ay;
            }
        }
        n += 1;
    }
    assert_close(peak, expected_mag, 2.0e-3);
}

#[test]
fn bypass_reset_and_non_finite_handling() {
    let cfg = ButterworthConfig::low_pass(4, 48_000.0, 1_000.0);
    let mut filter = match ButterworthSosFilter::new(cfg) {
        Ok(f) => f,
        Err(e) => panic_free_fail(e),
    };
    filter.set_bypassed(true);
    assert!(filter.is_bypassed());
    assert_close(filter.process_sample(0.75), 0.75, 1.0e-15);

    filter.set_bypassed(false);
    let _ = filter.process_sample(1.0);
    filter.reset();
    assert_close(filter.process_sample(0.0), 0.0, 1.0e-15);
    assert_close(filter.process_sample(f64::NAN), 0.0, 1.0e-15);
    assert_close(filter.process_sample(f64::INFINITY), 0.0, 1.0e-15);

    let input = [0.0, f64::NAN];
    let mut output = [0.0, 0.0];
    assert_eq!(
        filter.process_block(&input, &mut output),
        Err(ButterworthError::NonFiniteInput)
    );
    let mut short_out = [0.0];
    assert_eq!(
        filter.process_block(&input, &mut short_out),
        Err(ButterworthError::BufferLengthMismatch)
    );
}

#[test]
fn stereo_filter_symmetry_and_mode_labels() {
    assert_eq!(FilterMode::LowPass.label_zh(), "低通");
    assert_eq!(FilterMode::HighPass.label_zh(), "高通");
    assert_eq!(FilterMode::BandPass.label_zh(), "带通");
    assert_eq!(max_sections(), 8);

    let cfg = ButterworthConfig::high_pass(4, 48_000.0, 500.0);
    let mut stereo = match StereoButterworthSosFilter::new(cfg) {
        Ok(f) => f,
        Err(e) => panic_free_fail(e),
    };
    assert!(stereo.is_stable());
    let mut left = [1.0, 0.0, -0.5, 0.25, 0.0, 0.0, 0.0, 0.0];
    let mut right = left;
    let res = stereo.process_block(&mut left, &mut right);
    assert!(res.is_ok());
    let mut idx = 0usize;
    while idx < left.len() {
        assert_close(left[idx], right[idx], 1.0e-15);
        idx += 1;
    }

    let mut short_r = [0.0; 2];
    assert_eq!(
        stereo.process_block(&mut left, &mut short_r),
        Err(ButterworthError::BufferLengthMismatch)
    );
}

fn panic_free_fail(err: ButterworthError) -> ! {
    let msg = err.message_zh();
    assert!(msg.is_empty(), "{msg}");
    loop {}
}
