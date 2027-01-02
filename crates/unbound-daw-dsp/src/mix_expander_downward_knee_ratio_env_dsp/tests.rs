use super::*;

fn assert_close(actual: f64, expected: f64, tol: f64) {
    let diff = abs_f64(actual - expected);
    assert!(
        diff <= tol,
        "数值偏差超出容差: actual={actual}, expected={expected}, diff={diff}, tol={tol}"
    );
}

#[test]
fn test_math_primitives_accuracy() {
    assert_close(linear_to_db(1.0), 0.0, 1.0e-9);
    assert_close(linear_to_db(0.5), -6.020_599_913, 1.0e-6);
    assert_close(linear_to_db(0.1), -20.0, 1.0e-7);
    assert_close(db_to_linear(0.0), 1.0, 1.0e-9);
    assert_close(db_to_linear(-20.0), 0.1, 1.0e-9);
    assert_close(db_to_linear(6.020_599_913), 2.0, 1.0e-6);
    assert_close(linear_to_db(db_to_linear(-37.5)), -37.5, 1.0e-7);
    assert_close(sqrt_approx(0.25), 0.5, 1.0e-12);
    assert_close(sqrt_approx(2.0), core::f64::consts::SQRT_2, 1.0e-12);
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let mut cfg = match ExpanderConfig::default_for_rate(48_000.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "默认配置不应失败: {}", e.message());
            return;
        }
    };
    assert_eq!(cfg.validate(), Ok(()));

    cfg.sample_rate_hz = 0.0;
    assert_eq!(cfg.validate(), Err(ExpanderError::InvalidSampleRate));
    assert!(
        ExpanderError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    cfg.sample_rate_hz = 48_000.0;
    cfg.threshold_db = 3.0;
    assert_eq!(cfg.validate(), Err(ExpanderError::InvalidThresholdDb));
    assert!(ExpanderError::InvalidThresholdDb.message().contains("阈值"));

    cfg.threshold_db = -30.0;
    cfg.ratio = 0.5;
    assert_eq!(cfg.validate(), Err(ExpanderError::InvalidRatio));
    assert!(ExpanderError::InvalidRatio.message().contains("扩展比"));

    cfg.ratio = 3.0;
    cfg.knee_width_db = -1.0;
    assert_eq!(cfg.validate(), Err(ExpanderError::InvalidKneeWidthDb));
    assert!(
        ExpanderError::InvalidKneeWidthDb
            .message()
            .contains("软拐点")
    );

    cfg.knee_width_db = 6.0;
    cfg.range_db = 120.0;
    assert_eq!(cfg.validate(), Err(ExpanderError::InvalidRangeDb));
    assert!(ExpanderError::InvalidRangeDb.message().contains("衰减范围"));

    cfg.range_db = 30.0;
    cfg.attack_ms = 0.0;
    assert_eq!(cfg.validate(), Err(ExpanderError::InvalidAttackMs));
    assert!(
        ExpanderError::InvalidAttackMs
            .message()
            .contains("启动时间")
    );

    cfg.attack_ms = 5.0;
    cfg.release_ms = 9000.0;
    assert_eq!(cfg.validate(), Err(ExpanderError::InvalidReleaseMs));
    assert!(
        ExpanderError::InvalidReleaseMs
            .message()
            .contains("释放时间")
    );

    cfg.release_ms = 120.0;
    cfg.hold_ms = -2.0;
    assert_eq!(cfg.validate(), Err(ExpanderError::InvalidHoldMs));
    assert!(ExpanderError::InvalidHoldMs.message().contains("保持时间"));

    cfg.hold_ms = 5.0;
    cfg.makeup_db = 30.0;
    assert_eq!(cfg.validate(), Err(ExpanderError::InvalidMakeupDb));
    assert!(
        ExpanderError::InvalidMakeupDb
            .message()
            .contains("补偿增益")
    );
}

#[test]
fn test_hard_knee_transfer_and_range_clamp() {
    let thresh = -30.0;
    let ratio = 3.0;
    let range = 24.0;
    assert_close(
        compute_gain_change_db(-20.0, thresh, ratio, 0.0, range),
        0.0,
        1.0e-12,
    );
    assert_close(
        compute_gain_change_db(-30.0, thresh, ratio, 0.0, range),
        0.0,
        1.0e-12,
    );
    assert_close(
        compute_gain_change_db(-36.0, thresh, ratio, 0.0, range),
        -12.0,
        1.0e-12,
    );
    assert_close(
        compute_output_db(-36.0, thresh, ratio, 0.0, range),
        -48.0,
        1.0e-12,
    );
    assert_close(
        compute_gain_change_db(-60.0, thresh, ratio, 0.0, range),
        -24.0,
        1.0e-12,
    );
    assert_close(slope_at_db(-25.0, thresh, ratio, 0.0), 1.0, 1.0e-12);
    assert_close(slope_at_db(-35.0, thresh, ratio, 0.0), 3.0, 1.0e-12);
}

#[test]
fn test_soft_knee_c1_continuity_and_monotonicity() {
    let thresh = -36.0;
    let ratio = 4.0;
    let knee = 12.0;
    let range = 48.0;

    let upper_edge = thresh + 0.5 * knee;
    let lower_edge = thresh - 0.5 * knee;
    assert_close(
        compute_gain_change_db(upper_edge, thresh, ratio, knee, range),
        0.0,
        1.0e-12,
    );
    assert_close(slope_at_db(upper_edge, thresh, ratio, knee), 1.0, 1.0e-12);

    let lower_expected = (ratio - 1.0) * (lower_edge - thresh);
    assert_close(
        compute_gain_change_db(lower_edge, thresh, ratio, knee, range),
        lower_expected,
        1.0e-12,
    );
    assert_close(slope_at_db(lower_edge, thresh, ratio, knee), ratio, 1.0e-12);
    assert_close(slope_at_db(thresh, thresh, ratio, knee), 2.5, 1.0e-12);

    let eps = 1.0e-4;
    let d_num = (compute_output_db(thresh + eps, thresh, ratio, knee, range)
        - compute_output_db(thresh - eps, thresh, ratio, knee, range))
        / (2.0 * eps);
    assert_close(d_num, slope_at_db(thresh, thresh, ratio, knee), 1.0e-6);

    let mut prev_out = -120.0;
    let mut x = -72.0;
    while x <= 0.0 {
        let out = compute_output_db(x, thresh, ratio, knee, range);
        assert!(out >= prev_out - 1.0e-12);
        prev_out = out;
        x += 0.5;
    }
}

#[test]
fn test_expander_mono_attenuation_and_bypass() {
    let mut cfg = match ExpanderConfig::default_for_rate(48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.threshold_db = -24.0;
    cfg.ratio = 3.0;
    cfg.knee_width_db = 0.0;
    cfg.range_db = 30.0;
    cfg.attack_ms = 1.0;
    cfg.release_ms = 15.0;
    cfg.hold_ms = 0.0;

    let mut exp = match DownwardExpander::new(cfg) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let quiet = db_to_linear(-36.0) as f32;
    let mut last_out = quiet;
    let mut i = 0;
    while i < 8000 {
        last_out = exp.process_sample_mono(quiet);
        i += 1;
    }
    assert!(exp.current_gain_reduction_db() > 20.0);
    assert!(abs_f64(f64::from(last_out)) < abs_f64(f64::from(quiet)) * 0.15);

    let loud = db_to_linear(-6.0) as f32;
    let mut j = 0;
    while j < 4000 {
        last_out = exp.process_sample_mono(loud);
        j += 1;
    }
    assert!(exp.current_gain_reduction_db() < 0.2);
    assert_close(abs_f64(f64::from(last_out)), abs_f64(f64::from(loud)), 0.02);

    cfg.bypass = true;
    assert_eq!(exp.update_config(cfg), Ok(()));
    assert_eq!(exp.process_sample_mono(0.123_45), 0.123_45);
    assert_close(exp.current_gain_linear(), 1.0, 1.0e-12);
}

#[test]
fn test_stereo_link_hold_and_rms_detector() {
    let mut cfg = match ExpanderConfig::default_for_rate(48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.threshold_db = -20.0;
    cfg.ratio = 4.0;
    cfg.knee_width_db = 4.0;
    cfg.hold_ms = 20.0;
    cfg.attack_ms = 1.0;
    cfg.release_ms = 10.0;
    cfg.detector_mode = DetectorMode::Rms;

    let mut exp = match DownwardExpander::new(cfg) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut left_in = [0.5_f32; 256];
    let mut right_in = [0.5_f32; 256];
    let mut left_out = [0.0_f32; 256];
    let mut right_out = [0.0_f32; 256];
    let metrics = match exp.process_block_stereo(&left_in, &right_in, &mut left_out, &mut right_out)
    {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(metrics.processed_frames, 256);
    assert_close(f64::from(left_out[255]), f64::from(right_out[255]), 1.0e-6);

    left_in = [0.01_f32; 256];
    right_in = [0.01_f32; 256];
    let hold_metrics =
        match exp.process_block_stereo(&left_in, &right_in, &mut left_out, &mut right_out) {
            Ok(m) => m,
            Err(_) => {
                assert!(false);
                return;
            }
        };
    assert!(hold_metrics.max_gain_reduction_db < 0.05);

    let mut bad_buf = [0.0_f32; 128];
    assert_eq!(
        exp.process_block_mono(&left_in, &mut bad_buf),
        Err(ExpanderError::InvalidBufferLength)
    );
    left_in[0] = f32::NAN;
    let mut out_buf = [0.0_f32; 256];
    assert_eq!(
        exp.process_block_mono(&left_in, &mut out_buf),
        Err(ExpanderError::NonFiniteInput)
    );
}
