use super::{
    BesselFilterConfig, BesselFilterError, BesselFilterMode, BesselFilterOrder,
    BesselGroupDelayFilter,
};

fn assert_approx_eq(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "预期 {expected:.9}，实际 {actual:.9}，误差 {:.9} 超出容差 {tol:.9}",
        (actual - expected).abs()
    );
}

#[test]
fn pole_tables_have_expected_stage_counts_and_stability() {
    let orders = [
        BesselFilterOrder::Order2,
        BesselFilterOrder::Order4,
        BesselFilterOrder::Order6,
        BesselFilterOrder::Order8,
    ];
    for order in orders {
        let unit_poles = order.unit_delay_pole_pairs();
        let norm_poles = order.normalized_pole_pairs();
        assert_eq!(unit_poles.len(), order.stage_count());
        assert_eq!(norm_poles.len(), order.stage_count());
        let scale = order.minus_3db_scale();
        for (unit, norm) in unit_poles.iter().zip(norm_poles.iter()) {
            assert!(unit.real < 0.0);
            assert!(unit.imag > 0.0);
            assert!(norm.real < 0.0);
            assert!(norm.imag > 0.0);
            assert_approx_eq(norm.real, unit.real / scale, 1.0e-12);
            assert_approx_eq(norm.imag, unit.imag / scale, 1.0e-12);
            assert!(norm.q_factor() > 0.5);
        }
    }
}

#[test]
fn validation_rejects_invalid_configs_with_chinese_errors() {
    let bad_sr = BesselFilterConfig::new(
        BesselFilterMode::LowPass,
        BesselFilterOrder::Order4,
        0.0,
        1000.0,
    );
    let err = BesselGroupDelayFilter::new(bad_sr).err();
    assert_eq!(err, Some(BesselFilterError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(format!("{e}").contains("采样率"));
    }

    let bad_fc = BesselFilterConfig::new(
        BesselFilterMode::HighPass,
        BesselFilterOrder::Order6,
        48_000.0,
        24_000.0,
    );
    let err = BesselGroupDelayFilter::new(bad_fc).err();
    assert_eq!(err, Some(BesselFilterError::InvalidCutoffFrequency));
    if let Some(e) = err {
        assert!(format!("{e}").contains("截止频率"));
    }

    let cfg = BesselFilterConfig::new(
        BesselFilterMode::LowPass,
        BesselFilterOrder::Order2,
        48_000.0,
        1000.0,
    );
    let mut filter = match BesselGroupDelayFilter::new(cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "初始化不应失败: {e}");
            return;
        }
    };
    let mut left = [0.0; 4];
    let mut right = [0.0; 3];
    let stereo_err = filter.process_block_stereo(&mut left, &mut right).err();
    assert_eq!(stereo_err, Some(BesselFilterError::StereoLengthMismatch));
    if let Some(e) = stereo_err {
        assert!(format!("{e}").contains("立体声"));
    }
}

#[test]
fn lowpass_and_highpass_hit_minus_3db_at_cutoff() {
    let orders = [
        BesselFilterOrder::Order2,
        BesselFilterOrder::Order4,
        BesselFilterOrder::Order6,
        BesselFilterOrder::Order8,
    ];
    let sr = 48_000.0;
    let fc = 2_000.0;

    for order in orders {
        let lp_cfg = BesselFilterConfig::new(BesselFilterMode::LowPass, order, sr, fc);
        let hp_cfg = BesselFilterConfig::new(BesselFilterMode::HighPass, order, sr, fc);
        let lp = match BesselGroupDelayFilter::new(lp_cfg) {
            Ok(f) => f,
            Err(e) => {
                assert!(false, "LP 初始化失败: {e}");
                return;
            }
        };
        let hp = match BesselGroupDelayFilter::new(hp_cfg) {
            Ok(f) => f,
            Err(e) => {
                assert!(false, "HP 初始化失败: {e}");
                return;
            }
        };

        assert_approx_eq(lp.magnitude_at(0.0), 1.0, 1.0e-12);
        assert_approx_eq(lp.magnitude_db_at(fc), -3.0103, 0.05);
        assert!(lp.magnitude_db_at(12_000.0) < -20.0);

        assert_approx_eq(hp.magnitude_at(0.0), 0.0, 1.0e-12);
        assert_approx_eq(hp.magnitude_db_at(fc), -3.0103, 0.05);
        assert_approx_eq(hp.magnitude_at(23_999.0), 1.0, 1.0e-3);
        assert!(hp.magnitude_db_at(200.0) < -20.0);
    }
}

#[test]
fn lowpass_group_delay_is_maximally_flat_in_passband() {
    let orders = [
        BesselFilterOrder::Order2,
        BesselFilterOrder::Order4,
        BesselFilterOrder::Order6,
        BesselFilterOrder::Order8,
    ];
    let sr = 48_000.0;
    let fc = 4_000.0;

    for order in orders {
        let cfg = BesselFilterConfig::new(BesselFilterMode::LowPass, order, sr, fc);
        let filter = match BesselGroupDelayFilter::new(cfg) {
            Ok(f) => f,
            Err(e) => {
                assert!(false, "初始化失败: {e}");
                return;
            }
        };
        let metrics = match filter.group_delay_flatness(50.0, 2_000.0, 64) {
            Ok(m) => m,
            Err(e) => {
                assert!(false, "群延迟检测失败: {e}");
                return;
            }
        };
        assert!(metrics.mean_samples > 0.0);
        assert!(metrics.min_samples > 0.0);
        assert!(metrics.spread_percent < 2.0);
        assert!(metrics.mean_ms > 0.0);
    }
}

#[test]
fn lowpass_step_response_exhibits_minimal_overshoot() {
    let orders = [
        (BesselFilterOrder::Order2, 1.0),
        (BesselFilterOrder::Order4, 1.5),
        (BesselFilterOrder::Order6, 1.5),
        (BesselFilterOrder::Order8, 1.5),
    ];
    for (order, max_overshoot_pct) in orders {
        let cfg = BesselFilterConfig::new(BesselFilterMode::LowPass, order, 48_000.0, 1_500.0);
        let filter = match BesselGroupDelayFilter::new(cfg) {
            Ok(f) => f,
            Err(e) => {
                assert!(false, "初始化失败: {e}");
                return;
            }
        };
        let step = match filter.measure_step_overshoot(512) {
            Ok(m) => m,
            Err(e) => {
                assert!(false, "阶跃测量失败: {e}");
                return;
            }
        };
        assert_approx_eq(step.steady_state, 1.0, 1.0e-3);
        assert!(step.overshoot_percent <= max_overshoot_pct);
        assert!(step.settle_samples < 256);
    }
}

#[test]
fn stereo_processing_matches_independent_mono_channels() {
    let cfg = BesselFilterConfig::new(
        BesselFilterMode::LowPass,
        BesselFilterOrder::Order6,
        48_000.0,
        3_000.0,
    );
    let mut stereo = match BesselGroupDelayFilter::new(cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "立体声初始化失败: {e}");
            return;
        }
    };
    let mut mono_l = match BesselGroupDelayFilter::new(cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "左声道初始化失败: {e}");
            return;
        }
    };
    let mut mono_r = match BesselGroupDelayFilter::new(cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "右声道初始化失败: {e}");
            return;
        }
    };

    let mut left = [1.0, 0.5, -0.25, 0.75, 0.0, -0.5, 0.2, 0.1];
    let mut right = [-0.5, 0.25, 0.8, -0.1, 0.3, 0.0, -0.4, 0.6];
    let mut ref_l = left;
    let mut ref_r = right;

    assert!(stereo.process_block_stereo(&mut left, &mut right).is_ok());
    mono_l.process_block_mono(&mut ref_l);
    mono_r.process_block_mono(&mut ref_r);

    for idx in 0..left.len() {
        assert_approx_eq(left[idx], ref_l[idx], 1.0e-15);
        assert_approx_eq(right[idx], ref_r[idx], 1.0e-15);
    }
}

#[test]
fn non_finite_and_denormal_inputs_are_sanitized() {
    let cfg = BesselFilterConfig::new(
        BesselFilterMode::LowPass,
        BesselFilterOrder::Order4,
        48_000.0,
        1_000.0,
    );
    let mut filter = match BesselGroupDelayFilter::new(cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let mut buf = [
        0.5,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1.0e-35,
        0.25,
    ];
    filter.process_block_mono(&mut buf);
    for sample in buf {
        assert!(sample.is_finite());
    }
    assert!(filter.non_finite_sanitized_count() >= 3);
    assert!(filter.denormal_flushed_count() >= 1);
}

#[test]
fn f32_stereo_block_and_cutoff_update_work() {
    let cfg = BesselFilterConfig::new(
        BesselFilterMode::HighPass,
        BesselFilterOrder::Order4,
        48_000.0,
        1_000.0,
    );
    let mut filter = match BesselGroupDelayFilter::new(cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let mut l32 = [0.0f32, 1.0, 0.5, -0.5, 0.25, -0.25];
    let mut r32 = [0.2f32, -0.4, 0.8, 0.0, -0.1, 0.3];
    assert!(filter.process_block_stereo_f32(&mut l32, &mut r32).is_ok());
    for v in l32.iter().chain(r32.iter()) {
        assert!(v.is_finite());
    }
    assert!(filter.set_cutoff_hz(2_500.0).is_ok());
    assert_approx_eq(filter.magnitude_db_at(2_500.0), -3.0103, 0.05);
}
