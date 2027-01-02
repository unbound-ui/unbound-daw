use super::{
    EqError, FrequencyResponsePoint, ProcessingTopology, SpectralTiltBaxandallConfig,
    SpectralTiltBaxandallEq, TiltSlopeOrder,
};

fn build_eq(config: SpectralTiltBaxandallConfig) -> SpectralTiltBaxandallEq {
    match SpectralTiltBaxandallEq::new(config) {
        Ok(eq) => eq,
        Err(err) => {
            assert!(false, "初始化均衡器失败：{}", err.message_zh());
            loop {}
        }
    }
}

fn measure_steady_state_gain_db(
    eq: &mut SpectralTiltBaxandallEq,
    freq_hz: f64,
    sample_rate_hz: f64,
) -> f64 {
    eq.reset();
    let omega = core::f64::consts::TAU * freq_hz / sample_rate_hz;
    let warmup = 4096_usize;
    let measure = 4096_usize;
    let mut i = 0_usize;
    while i < warmup {
        let x = (omega * (i as f64)).sin();
        let _ = eq.process_sample_f64(x);
        i += 1;
    }
    let mut sum_in_sq = 0.0_f64;
    let mut sum_out_sq = 0.0_f64;
    let mut j = 0_usize;
    while j < measure {
        let phase = omega * ((warmup + j) as f64);
        let x = phase.sin();
        let y = eq.process_sample_f64(x);
        sum_in_sq += x * x;
        sum_out_sq += y * y;
        j += 1;
    }
    let rms_ratio = (sum_out_sq / sum_in_sq).sqrt();
    20.0 * rms_ratio.log10()
}

#[test]
fn test_flat_default_is_bit_accurate_unity() {
    let mut eq = build_eq(SpectralTiltBaxandallConfig::default());
    let freqs = [30.0, 100.0, 1_000.0, 8_000.0, 18_000.0];
    for f in freqs {
        let pt = eq.evaluate_response(f);
        assert!(pt.magnitude_db.abs() < 1.0e-12);
        assert!(pt.phase_radians.abs() < 1.0e-12);
    }
    let mut idx = 0_usize;
    while idx < 64 {
        let x = ((idx as f64) * 0.13).sin();
        let y = eq.process_sample_f64(x);
        assert!((y - x).abs() < 1.0e-12);
        idx += 1;
    }
}

#[test]
fn test_first_order_spectral_tilt_pivots_at_zero_db_and_tilts_complementarily() {
    let mut cfg = SpectralTiltBaxandallConfig::default();
    cfg.tilt_order = TiltSlopeOrder::FirstOrder;
    cfg.tilt_db_per_oct = 3.0;
    cfg.pivot_freq_hz = 1_000.0;
    cfg.nyquist_prewarp_compensation = false;
    let mut eq = build_eq(cfg);

    let pivot = eq.evaluate_response(1_000.0);
    let low = eq.evaluate_response(100.0);
    let high = eq.evaluate_response(10_000.0);

    assert!(pivot.magnitude_db.abs() < 1.0e-6);
    assert!(low.magnitude_db < -3.0);
    assert!(high.magnitude_db > 3.0);
    assert!((low.magnitude_db + high.magnitude_db).abs() < 0.25);

    let measured_pivot = measure_steady_state_gain_db(&mut eq, 1_000.0, cfg.sample_rate_hz);
    assert!(measured_pivot.abs() < 0.05);

    let measured_high = measure_steady_state_gain_db(&mut eq, 8_000.0, cfg.sample_rate_hz);
    let predicted_high = eq.evaluate_response(8_000.0).magnitude_db;
    assert!((measured_high - predicted_high).abs() < 0.05);
}

#[test]
fn test_second_order_spectral_tilt_has_steeper_slope_and_exact_pivot() {
    let mut cfg = SpectralTiltBaxandallConfig::default();
    cfg.tilt_order = TiltSlopeOrder::SecondOrder;
    cfg.tilt_db_per_oct = -4.0;
    cfg.pivot_freq_hz = 1_200.0;
    cfg.nyquist_prewarp_compensation = false;
    let mut eq = build_eq(cfg);

    let pivot = eq.evaluate_response(1_200.0);
    let low = eq.evaluate_response(150.0);
    let high = eq.evaluate_response(9_600.0);

    assert!(pivot.magnitude_db.abs() < 1.0e-6);
    assert!(low.magnitude_db > 2.0);
    assert!(high.magnitude_db < -2.0);

    let measured_low = measure_steady_state_gain_db(&mut eq, 150.0, cfg.sample_rate_hz);
    let predicted_low = eq.evaluate_response(150.0).magnitude_db;
    assert!((measured_low - predicted_low).abs() < 0.06);
}

#[test]
fn test_baxandall_low_and_high_shelves_wide_q_and_midpoint_gain() {
    let mut cfg = SpectralTiltBaxandallConfig::default();
    cfg.low_shelf_freq_hz = 120.0;
    cfg.low_shelf_gain_db = 6.0;
    cfg.low_shelf_q = 0.5;
    cfg.high_shelf_freq_hz = 8_000.0;
    cfg.high_shelf_gain_db = -6.0;
    cfg.high_shelf_q = 0.5;
    cfg.nyquist_prewarp_compensation = false;
    let mut eq = build_eq(cfg);

    let dc_near = eq.evaluate_response(10.0);
    let low_mid = eq.evaluate_response(120.0);
    let mid_band = eq.evaluate_response(1_000.0);
    let high_mid = eq.evaluate_response(8_000.0);
    let high_top = eq.evaluate_response(23_500.0);

    assert!((dc_near.magnitude_db - 6.0).abs() < 0.25);
    assert!((low_mid.magnitude_db - 3.0).abs() < 0.25);
    assert!(mid_band.magnitude_db.abs() < 0.4);
    assert!((high_mid.magnitude_db - (-3.0)).abs() < 0.25);
    assert!((high_top.magnitude_db - (-6.0)).abs() < 0.25);

    let measured_low_mid = measure_steady_state_gain_db(&mut eq, 120.0, cfg.sample_rate_hz);
    assert!((measured_low_mid - low_mid.magnitude_db).abs() < 0.06);
}

#[test]
fn test_nyquist_prewarp_compensation_reduces_high_shelf_cramping() {
    let mut cfg_uncomp = SpectralTiltBaxandallConfig::default();
    cfg_uncomp.sample_rate_hz = 44_100.0;
    cfg_uncomp.high_shelf_freq_hz = 12_000.0;
    cfg_uncomp.high_shelf_gain_db = 9.0;
    cfg_uncomp.high_shelf_q = 0.5;
    cfg_uncomp.nyquist_prewarp_compensation = false;
    let eq_uncomp = build_eq(cfg_uncomp);

    let mut cfg_comp = cfg_uncomp;
    cfg_comp.nyquist_prewarp_compensation = true;
    let eq_comp = build_eq(cfg_comp);

    let nyq_freq = 22_050.0;
    let uncomp_nyq = eq_uncomp.evaluate_response(nyq_freq).magnitude_db;
    let comp_nyq = eq_comp.evaluate_response(nyq_freq).magnitude_db;

    assert!((uncomp_nyq - 9.0).abs() < 1.0e-4);
    assert!(comp_nyq < uncomp_nyq - 0.5);
    assert!(comp_nyq > 4.5);

    let dc_comp = eq_comp.evaluate_response(20.0).magnitude_db;
    assert!(dc_comp.abs() < 0.05);
}

#[test]
fn test_per_sample_parameter_smoothing_prevents_step_zipper() {
    let mut cfg = SpectralTiltBaxandallConfig::default();
    cfg.smoothing_time_ms = 20.0;
    let mut eq = build_eq(cfg);

    let _ = eq.process_sample_f64(0.5);
    assert!(!eq.diagnostics().is_smoothing_active);

    let update_res = eq.set_output_trim_db(12.0);
    assert!(update_res.is_ok());
    assert!(eq.diagnostics().is_smoothing_active);

    let first_after_change = eq.process_sample_f64(0.5);
    assert!(first_after_change > 0.5 && first_after_change < 0.55);

    let mut prev = first_after_change;
    let mut i = 0_usize;
    while i < 6_000 {
        let cur = eq.process_sample_f64(0.5);
        assert!(cur >= prev - 1.0e-9);
        assert!((cur - prev).abs() < 0.02);
        prev = cur;
        i += 1;
    }

    let expected_final = 0.5 * 10.0_f64.powf(12.0 / 20.0);
    assert!((prev - expected_final).abs() < 0.02);
}

#[test]
fn test_denormal_and_non_finite_safety_protection() {
    let mut cfg = SpectralTiltBaxandallConfig::default();
    cfg.tilt_db_per_oct = 2.5;
    cfg.low_shelf_gain_db = 4.0;
    cfg.high_shelf_gain_db = -3.0;
    let mut eq = build_eq(cfg);

    let y_nan = eq.process_sample_f64(f64::NAN);
    let y_inf = eq.process_sample_f64(f64::INFINITY);
    let y_ninf = eq.process_sample_f64(f64::NEG_INFINITY);
    assert!(y_nan == 0.0);
    assert!(y_inf == 0.0);
    assert!(y_ninf == 0.0);

    let y_subnormal = eq.process_sample_f64(1.0e-310);
    assert!(y_subnormal == 0.0);

    let diag = eq.diagnostics();
    assert_eq!(diag.non_finite_input_count, 3);
    assert!(diag.denormal_flush_count >= 1);
    assert_eq!(diag.summary_zh(), "已拦截非有限输入样本并安全归零");

    let normal_out = eq.process_sample_f64(0.25);
    assert!(normal_out.is_finite());
}

#[test]
fn test_stereo_interleaved_and_topology_consistency() {
    let mut cfg_a = SpectralTiltBaxandallConfig::default();
    cfg_a.tilt_db_per_oct = 2.0;
    cfg_a.low_shelf_gain_db = 3.0;
    cfg_a.high_shelf_gain_db = 2.5;
    cfg_a.topology = ProcessingTopology::TiltThenBaxandall;

    let mut cfg_b = cfg_a;
    cfg_b.topology = ProcessingTopology::BaxandallThenTilt;

    let mut eq_a = build_eq(cfg_a);
    let mut eq_b = build_eq(cfg_b);

    let mut left_a = [0.25_f32, -0.5, 0.75, -0.1, 0.0, 0.4, -0.3, 0.2];
    let mut right_a = [0.25_f32, -0.5, 0.75, -0.1, 0.0, 0.4, -0.3, 0.2];
    assert!(eq_a.process_stereo_block(&mut left_a, &mut right_a).is_ok());
    let mut i = 0_usize;
    while i < left_a.len() {
        assert!((left_a[i] - right_a[i]).abs() < 1.0e-6);
        i += 1;
    }

    let mut interleaved = [
        0.25_f32, 0.25, -0.5, -0.5, 0.75, 0.75, -0.1, -0.1, 0.0, 0.0, 0.4, 0.4, -0.3, -0.3, 0.2,
        0.2,
    ];
    assert!(eq_b.process_interleaved_stereo(&mut interleaved).is_ok());
    let mut j = 0_usize;
    while j < left_a.len() {
        assert!((interleaved[2 * j] - left_a[j]).abs() < 1.0e-5);
        assert!((interleaved[2 * j + 1] - right_a[j]).abs() < 1.0e-5);
        j += 1;
    }
}

#[test]
fn test_validation_and_chinese_error_messages() {
    let mut bad_sr = SpectralTiltBaxandallConfig::default();
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(
        SpectralTiltBaxandallEq::new(bad_sr).err(),
        Some(EqError::InvalidSampleRate)
    );

    let mut bad_tilt = SpectralTiltBaxandallConfig::default();
    bad_tilt.tilt_db_per_oct = 12.0;
    assert_eq!(
        SpectralTiltBaxandallEq::new(bad_tilt).err(),
        Some(EqError::InvalidTiltSlope)
    );

    let mut bad_q = SpectralTiltBaxandallConfig::default();
    bad_q.low_shelf_q = 2.0;
    assert_eq!(
        SpectralTiltBaxandallEq::new(bad_q).err(),
        Some(EqError::InvalidShelfQ)
    );

    let mut eq = build_eq(SpectralTiltBaxandallConfig::default());
    let mut l = [0.0_f32; 4];
    let mut r = [0.0_f32; 3];
    assert_eq!(
        eq.process_stereo_block(&mut l, &mut r),
        Err(EqError::ChannelLengthMismatch)
    );

    let mut odd = [0.0_f32; 5];
    assert_eq!(
        eq.process_interleaved_stereo(&mut odd),
        Err(EqError::OddInterleavedBufferLength)
    );

    let msg = EqError::InvalidPivotFrequency.message_zh();
    assert!(msg.contains("中心枢轴频率"));

    let freqs = [50.0, 500.0, 5_000.0];
    let mut curve = [FrequencyResponsePoint {
        freq_hz: 0.0,
        magnitude_linear: 0.0,
        magnitude_db: 0.0,
        phase_radians: 0.0,
    }; 3];
    let written = eq.evaluate_response_curve(&freqs, &mut curve);
    assert_eq!(written, 3);
    assert!((curve[1].freq_hz - 500.0).abs() < 1.0e-9);
}
