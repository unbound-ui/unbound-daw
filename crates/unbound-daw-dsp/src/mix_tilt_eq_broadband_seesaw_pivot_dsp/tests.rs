use super::*;

#[test]
fn default_config_is_identity() {
    let cfg = TiltEqConfig::default();
    let coeffs = match design_tilt_eq_coeffs(48_000.0, &cfg) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(coeffs, BiquadCoeffs::identity());
    let mut proc = match TiltEqProcessor::new(48_000.0, cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let (l, r) = proc.process_frame(0.75, -0.5);
    assert!((l - 0.75).abs() < 1.0e-12);
    assert!((r + 0.5).abs() < 1.0e-12);
}

#[test]
fn pivot_crossing_is_strictly_zero_db_for_both_orders() {
    let sample_rate = 48_000.0;
    let pivots = [200.0, 630.0, 1000.0, 2500.0, 4000.0];
    let tilts = [-6.0, -3.5, 0.0, 2.5, 6.0];
    let orders = [TiltOrder::FirstOrder, TiltOrder::SecondOrder];

    for order in orders {
        for pivot_hz in pivots {
            for tilt_db in tilts {
                let cfg = TiltEqConfig {
                    pivot_hz,
                    tilt_db,
                    low_trim_db: 0.0,
                    high_trim_db: 0.0,
                    order,
                    smoothing_ms: 0.0,
                };
                let coeffs = match design_tilt_eq_coeffs(sample_rate, &cfg) {
                    Ok(c) => c,
                    Err(e) => {
                        assert!(false, "{e}");
                        return;
                    }
                };
                let pivot_db = coeffs.magnitude_db_at_hz(pivot_hz, sample_rate);
                assert!(pivot_db.abs() < 1.0e-4, "支点偏差过大: {pivot_db}");
            }
        }
    }
}

#[test]
fn positive_tilt_boosts_highs_and_cuts_lows_symmetrically() {
    let sample_rate = 48_000.0;
    for order in [TiltOrder::FirstOrder, TiltOrder::SecondOrder] {
        let cfg = TiltEqConfig {
            pivot_hz: 1000.0,
            tilt_db: 6.0,
            low_trim_db: 0.0,
            high_trim_db: 0.0,
            order,
            smoothing_ms: 0.0,
        };
        let coeffs = match design_tilt_eq_coeffs(sample_rate, &cfg) {
            Ok(c) => c,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        let dc_db = coeffs.magnitude_db_at_hz(0.0, sample_rate);
        let nyq_db = coeffs.magnitude_db_at_hz(sample_rate * 0.5, sample_rate);
        assert!((dc_db + 6.0).abs() < 1.0e-3, "DC 增益异常: {dc_db}");
        assert!((nyq_db - 6.0).abs() < 1.0e-3, "奈奎斯特增益异常: {nyq_db}");
    }
}

#[test]
fn second_order_is_steeper_than_first_order_around_pivot() {
    let sample_rate = 48_000.0;
    let c1 = match design_tilt_eq_coeffs(
        sample_rate,
        &TiltEqConfig {
            pivot_hz: 1000.0,
            tilt_db: 6.0,
            order: TiltOrder::FirstOrder,
            ..TiltEqConfig::default()
        },
    ) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let c2 = match design_tilt_eq_coeffs(
        sample_rate,
        &TiltEqConfig {
            pivot_hz: 1000.0,
            tilt_db: 6.0,
            order: TiltOrder::SecondOrder,
            ..TiltEqConfig::default()
        },
    ) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let g1_hi = c1.magnitude_db_at_hz(2000.0, sample_rate);
    let g2_hi = c2.magnitude_db_at_hz(2000.0, sample_rate);
    let g1_lo = c1.magnitude_db_at_hz(500.0, sample_rate);
    let g2_lo = c2.magnitude_db_at_hz(500.0, sample_rate);
    assert!(g2_hi > g1_hi);
    assert!(g2_lo < g1_lo);
}

#[test]
fn independent_low_high_trim_adjusts_endpoints_and_pivot() {
    let sample_rate = 48_000.0;
    let cfg = TiltEqConfig {
        pivot_hz: 1000.0,
        tilt_db: 3.0,
        low_trim_db: 2.0,
        high_trim_db: -1.0,
        order: TiltOrder::SecondOrder,
        smoothing_ms: 0.0,
    };
    let coeffs = match design_tilt_eq_coeffs(sample_rate, &cfg) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let dc_db = coeffs.magnitude_db_at_hz(0.0, sample_rate);
    let pivot_db = coeffs.magnitude_db_at_hz(1000.0, sample_rate);
    let nyq_db = coeffs.magnitude_db_at_hz(sample_rate * 0.5, sample_rate);
    assert!((dc_db + 1.0).abs() < 1.0e-3);
    assert!((pivot_db - 0.5).abs() < 1.0e-3);
    assert!((nyq_db - 2.0).abs() < 1.0e-3);
}

#[test]
fn validation_rejects_out_of_range_and_non_finite_params() {
    let mut cfg = TiltEqConfig::default();
    assert_eq!(
        TiltEqProcessor::new(4000.0, cfg).err(),
        Some(TiltEqError::InvalidSampleRate)
    );
    assert_eq!(
        TiltEqProcessor::new(f64::NAN, cfg).err(),
        Some(TiltEqError::InvalidSampleRate)
    );

    cfg.pivot_hz = 199.0;
    assert_eq!(
        design_tilt_eq_coeffs(48_000.0, &cfg).err(),
        Some(TiltEqError::InvalidPivotHz)
    );
    cfg.pivot_hz = 4001.0;
    assert_eq!(
        design_tilt_eq_coeffs(48_000.0, &cfg).err(),
        Some(TiltEqError::InvalidPivotHz)
    );
    cfg.pivot_hz = 1000.0;

    cfg.tilt_db = 6.1;
    assert_eq!(
        design_tilt_eq_coeffs(48_000.0, &cfg).err(),
        Some(TiltEqError::InvalidTiltDb)
    );
    cfg.tilt_db = -6.1;
    assert_eq!(
        design_tilt_eq_coeffs(48_000.0, &cfg).err(),
        Some(TiltEqError::InvalidTiltDb)
    );
    cfg.tilt_db = 0.0;

    cfg.low_trim_db = f64::INFINITY;
    assert_eq!(
        design_tilt_eq_coeffs(48_000.0, &cfg).err(),
        Some(TiltEqError::InvalidLowTrimDb)
    );
    cfg.low_trim_db = 0.0;

    cfg.high_trim_db = -7.0;
    assert_eq!(
        design_tilt_eq_coeffs(48_000.0, &cfg).err(),
        Some(TiltEqError::InvalidHighTrimDb)
    );
    cfg.high_trim_db = 0.0;

    cfg.smoothing_ms = -1.0;
    assert_eq!(
        design_tilt_eq_coeffs(48_000.0, &cfg).err(),
        Some(TiltEqError::InvalidSmoothingMs)
    );
}

#[test]
fn smoothing_converges_monotonically_to_target() {
    let mut proc = match TiltEqProcessor::new(
        48_000.0,
        TiltEqConfig {
            pivot_hz: 1000.0,
            tilt_db: 0.0,
            low_trim_db: 0.0,
            high_trim_db: 0.0,
            order: TiltOrder::SecondOrder,
            smoothing_ms: 5.0,
        },
    ) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(proc.set_tilt_db(4.0).is_ok());
    let mut prev = 0.0;
    for _ in 0..2400 {
        let _ = proc.process_frame(0.0, 0.0);
        let cur = proc.telemetry().current_tilt_db;
        assert!(cur >= prev - 1.0e-12);
        prev = cur;
    }
    assert!((prev - 4.0).abs() < 0.05);
}

#[test]
fn non_finite_inputs_and_denormals_are_sanitized() {
    let mut proc = match TiltEqProcessor::new(
        48_000.0,
        TiltEqConfig {
            pivot_hz: 1000.0,
            tilt_db: 3.0,
            low_trim_db: 0.0,
            high_trim_db: 0.0,
            order: TiltOrder::SecondOrder,
            smoothing_ms: 0.0,
        },
    ) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let (l1, r1) = proc.process_frame(f64::NAN, f64::INFINITY);
    assert_eq!(l1, 0.0);
    assert_eq!(r1, 0.0);
    let (l2, r2) = proc.process_frame(1.0e-30, -1.0e-30);
    assert_eq!(l2, 0.0);
    assert_eq!(r2, 0.0);
    let t = proc.telemetry();
    assert_eq!(t.sanitized_input_samples, 2);
    assert!(t.flushed_denormals >= 2);
}

#[test]
fn stereo_block_length_mismatch_and_f32_processing() {
    let mut proc = match TiltEqProcessor::new(48_000.0, TiltEqConfig::default()) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut l_bad = [0.0_f64; 4];
    let mut r_bad = [0.0_f64; 3];
    assert_eq!(
        proc.process_stereo_block(&mut l_bad, &mut r_bad).err(),
        Some(TiltEqError::ChannelLengthMismatch)
    );
    let mut lf = [0.25_f32, -0.25, 0.5, -0.5];
    let mut rf = [0.1_f32, -0.1, 0.2, -0.2];
    assert!(proc.process_stereo_block_f32(&mut lf, &mut rf).is_ok());
    assert!((lf[0] - 0.25).abs() < 1.0e-6);
    assert!((rf[3] + 0.2).abs() < 1.0e-6);
}
