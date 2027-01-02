use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn test_math_helpers_accuracy() {
    assert!(approx_eq(approx_exp(0.0), 1.0, 1e-12));
    assert!(approx_eq(approx_exp(1.0), core::f64::consts::E, 1e-9));
    assert!(approx_eq(
        approx_exp(-1.0),
        1.0 / core::f64::consts::E,
        1e-9
    ));
    assert!(approx_eq(approx_pow10(0.0), 1.0, 1e-12));
    assert!(approx_eq(approx_pow10(1.0), 10.0, 1e-8));
    assert!(approx_eq(approx_pow10(-1.0), 0.1, 1e-9));
    assert!(approx_eq(db_to_amp(0.0), 1.0, 1e-12));
    assert!(approx_eq(db_to_amp(6.0), 1.995_262_314_9, 1e-6));
    assert!(approx_eq(db_to_amp(-6.0), 0.501_187_233_6, 1e-6));
    assert!(approx_eq(
        approx_sqrt(2.0),
        core::f64::consts::SQRT_2,
        1e-12
    ));
    assert!(approx_eq(approx_sqrt(9.0), 3.0, 1e-12));
    assert_eq!(approx_sqrt(0.0), 0.0);
    assert_eq!(approx_sqrt(-4.0), 0.0);

    let (s, c) = approx_sin_cos(PI / 6.0);
    assert!(approx_eq(s, 0.5, 1e-10));
    assert!(approx_eq(c, approx_sqrt(3.0) * 0.5, 1e-10));
    assert!(approx_eq(approx_tan(PI / 4.0), 1.0, 1e-9));
}

#[test]
fn test_validation_and_chinese_errors() {
    let mut cfg = BaxandallConfig::default();
    cfg.sample_rate_hz = 4_000.0;
    let err = BaxandallToneStackDsp::new(cfg).err();
    assert_eq!(err, Some(BaxandallError::InvalidSampleRate));
    assert!(
        BaxandallError::InvalidSampleRate
            .as_str()
            .contains("采样率")
    );

    cfg = BaxandallConfig::default();
    cfg.left.low_freq_hz = 5_000.0;
    cfg.left.high_freq_hz = 3_000.0;
    assert_eq!(
        BaxandallToneStackDsp::new(cfg).err(),
        Some(BaxandallError::CornerOrderInvalid)
    );
    assert!(BaxandallError::CornerOrderInvalid.as_str().contains("低架"));

    cfg = BaxandallConfig::default();
    cfg.left.low_gain_db = 24.0;
    assert_eq!(
        BaxandallToneStackDsp::new(cfg).err(),
        Some(BaxandallError::InvalidGain)
    );

    cfg = BaxandallConfig::default();
    cfg.left.output_trim_db = -30.0;
    assert_eq!(
        BaxandallToneStackDsp::new(cfg).err(),
        Some(BaxandallError::InvalidTrim)
    );

    cfg = BaxandallConfig::default();
    cfg.smoothing_ms = 0.0;
    assert_eq!(
        BaxandallToneStackDsp::new(cfg).err(),
        Some(BaxandallError::InvalidSmoothing)
    );

    let dsp = BaxandallToneStackDsp::new(BaxandallConfig::default());
    assert!(dsp.is_ok());
    if let Ok(mut engine) = dsp {
        let mut left = [0.0_f32; 4];
        let mut right = [0.0_f32; 3];
        assert_eq!(
            engine.process_block_in_place(&mut left, &mut right),
            Err(BaxandallError::InvalidBlockLength)
        );
    }
}

#[test]
fn test_first_order_shelf_asymptotes_and_symmetry() {
    let fs = 48_000.0;
    let gain_db = 6.0;
    let expected_boost = db_to_amp(gain_db);
    let expected_cut = db_to_amp(-gain_db);

    let low_flat = compute_low_shelf_coeffs(fs, 120.0, 0.0, BaxandallSlopeMode::FirstOrderBroad);
    assert_eq!(low_flat, Ok(BiquadCoeffs::identity()));

    let low_boost =
        compute_low_shelf_coeffs(fs, 120.0, gain_db, BaxandallSlopeMode::FirstOrderBroad);
    let low_cut =
        compute_low_shelf_coeffs(fs, 120.0, -gain_db, BaxandallSlopeMode::FirstOrderBroad);
    if let (Ok(lb), Ok(lc)) = (low_boost, low_cut) {
        assert_eq!(lb.b2, 0.0);
        assert_eq!(lb.a2, 0.0);
        assert!(approx_eq(
            lb.magnitude_response_at(0.0, fs),
            expected_boost,
            1e-6
        ));
        assert!(approx_eq(lb.magnitude_response_at(fs * 0.5, fs), 1.0, 1e-6));
        assert!(approx_eq(
            lc.magnitude_response_at(0.0, fs),
            expected_cut,
            1e-6
        ));
        assert!(approx_eq(lc.magnitude_response_at(fs * 0.5, fs), 1.0, 1e-6));
        let mid_b = lb.magnitude_response_at(120.0, fs);
        let mid_c = lc.magnitude_response_at(120.0, fs);
        assert!(approx_eq(mid_b * mid_c, 1.0, 1e-6));
    } else {
        assert!(false);
    }

    let high_boost =
        compute_high_shelf_coeffs(fs, 4_500.0, gain_db, BaxandallSlopeMode::FirstOrderBroad);
    let high_cut =
        compute_high_shelf_coeffs(fs, 4_500.0, -gain_db, BaxandallSlopeMode::FirstOrderBroad);
    if let (Ok(hb), Ok(hc)) = (high_boost, high_cut) {
        assert!(approx_eq(hb.magnitude_response_at(0.0, fs), 1.0, 1e-6));
        assert!(approx_eq(
            hb.magnitude_response_at(fs * 0.5, fs),
            expected_boost,
            1e-6
        ));
        assert!(approx_eq(hc.magnitude_response_at(0.0, fs), 1.0, 1e-6));
        assert!(approx_eq(
            hc.magnitude_response_at(fs * 0.5, fs),
            expected_cut,
            1e-6
        ));
        let mid_b = hb.magnitude_response_at(4_500.0, fs);
        let mid_c = hc.magnitude_response_at(4_500.0, fs);
        assert!(approx_eq(mid_b * mid_c, 1.0, 1e-6));
    } else {
        assert!(false);
    }
}

#[test]
fn test_second_order_gentle_shelf_asymptotes() {
    let fs = 48_000.0;
    let gain_db = 9.0;
    let expected = db_to_amp(gain_db);
    let lb = compute_low_shelf_coeffs(fs, 150.0, gain_db, BaxandallSlopeMode::SecondOrderGentle);
    let hb = compute_high_shelf_coeffs(fs, 5_000.0, gain_db, BaxandallSlopeMode::SecondOrderGentle);
    if let (Ok(l), Ok(h)) = (lb, hb) {
        assert!(l.is_finite());
        assert!(h.is_finite());
        assert!(approx_eq(l.magnitude_response_at(0.0, fs), expected, 1e-5));
        assert!(approx_eq(l.magnitude_response_at(fs * 0.5, fs), 1.0, 1e-5));
        assert!(approx_eq(h.magnitude_response_at(0.0, fs), 1.0, 1e-5));
        assert!(approx_eq(
            h.magnitude_response_at(fs * 0.5, fs),
            expected,
            1e-5
        ));
    } else {
        assert!(false);
    }
}

#[test]
fn test_stereo_linked_and_dual_independent() {
    let cfg = BaxandallConfig::default();
    let engine_res = BaxandallToneStackDsp::new(cfg);
    assert!(engine_res.is_ok());
    if let Ok(mut engine) = engine_res {
        let boosted = ChannelParams {
            low_freq_hz: 100.0,
            high_freq_hz: 6_000.0,
            low_gain_db: 6.0,
            high_gain_db: 0.0,
            output_trim_db: 0.0,
            bypass: false,
        };
        assert!(engine.set_left_params(boosted).is_ok());
        engine.snap_parameters();
        let (l, r) = engine.process_frame(0.5, 0.5);
        assert!(approx_eq(l as f64, r as f64, 1e-6));

        engine.set_link_mode(StereoLinkMode::DualIndependent);
        let cut = ChannelParams {
            low_gain_db: -6.0,
            ..boosted
        };
        assert!(engine.set_right_params(cut).is_ok());
        engine.snap_parameters();
        engine.reset();
        let (l2, r2) = engine.process_frame(0.5, 0.5);
        assert!(l2 > r2);
    }
}

#[test]
fn test_corner_frequency_and_gain_smoothing() {
    let cfg = BaxandallConfig {
        smoothing_ms: 10.0,
        ..BaxandallConfig::default()
    };
    let engine_res = BaxandallToneStackDsp::new(cfg);
    assert!(engine_res.is_ok());
    if let Ok(mut engine) = engine_res {
        let target = ChannelParams {
            low_freq_hz: 320.0,
            high_freq_hz: 8_000.0,
            low_gain_db: 6.0,
            high_gain_db: -3.0,
            output_trim_db: 0.0,
            bypass: false,
        };
        assert!(engine.set_linked_params(target).is_ok());
        let _ = engine.process_frame(0.1, 0.1);
        let mid = engine.current_left_params();
        assert!(mid.low_freq_hz > 120.0 && mid.low_freq_hz < 320.0);
        assert!(mid.high_freq_hz > 4_500.0 && mid.high_freq_hz < 8_000.0);

        for _ in 0..8_000 {
            let _ = engine.process_frame(0.0, 0.0);
        }
        let settled = engine.current_left_params();
        assert!(approx_eq(settled.low_freq_hz, 320.0, 0.1));
        assert!(approx_eq(settled.high_freq_hz, 8_000.0, 0.5));
        assert!(approx_eq(settled.low_gain_db, 6.0, 1e-2));
        assert!(approx_eq(settled.high_gain_db, -3.0, 1e-2));
    }
}

#[test]
fn test_non_finite_and_denormal_protection() {
    let engine_res = BaxandallToneStackDsp::with_sample_rate(48_000.0);
    assert!(engine_res.is_ok());
    if let Ok(mut engine) = engine_res {
        let (l1, r1) = engine.process_frame(f32::NAN, f32::INFINITY);
        assert_eq!(l1, 0.0);
        assert_eq!(r1, 0.0);
        assert!(engine.telemetry().non_finite_flushes >= 2);

        let (l2, r2) = engine.process_frame(f32::NEG_INFINITY, 1e-30);
        assert_eq!(l2, 0.0);
        assert_eq!(r2, 0.0);

        let (l3, r3) = engine.process_frame(0.25, -0.25);
        assert!(l3.is_finite());
        assert!(r3.is_finite());
        assert!(approx_eq(l3 as f64, 0.25, 1e-5));
        assert!(approx_eq(r3 as f64, -0.25, 1e-5));
    }
}

#[test]
fn test_block_and_interleaved_processing_match_frame() {
    let mut cfg = BaxandallConfig::default();
    cfg.left.low_gain_db = 4.5;
    cfg.left.high_gain_db = -3.0;
    cfg.left.output_trim_db = 1.0;

    let r_a = BaxandallToneStackDsp::new(cfg);
    let r_b = BaxandallToneStackDsp::new(cfg);
    let r_c = BaxandallToneStackDsp::new(cfg);
    if let (Ok(mut a), Ok(mut b), Ok(mut c)) = (r_a, r_b, r_c) {
        let mut left_blk = [0.2_f32, -0.4, 0.1, 0.5];
        let mut right_blk = [-0.1_f32, 0.3, -0.2, 0.4];
        let mut interleaved = [0.2_f32, -0.1, -0.4, 0.3, 0.1, -0.2, 0.5, 0.4];

        let mut expected_l = [0.0_f32; 4];
        let mut expected_r = [0.0_f32; 4];
        for i in 0..4 {
            let (ol, or) = a.process_frame(left_blk[i], right_blk[i]);
            expected_l[i] = ol;
            expected_r[i] = or;
        }
        assert!(
            b.process_block_in_place(&mut left_blk, &mut right_blk)
                .is_ok()
        );
        c.process_interleaved_stereo(&mut interleaved);
        for i in 0..4 {
            assert_eq!(left_blk[i], expected_l[i]);
            assert_eq!(right_blk[i], expected_r[i]);
            assert_eq!(interleaved[i * 2], expected_l[i]);
            assert_eq!(interleaved[i * 2 + 1], expected_r[i]);
        }
    } else {
        assert!(false);
    }
}
