use super::{
    CrossfadeConfig, CrossfadeShape, CrossfadeSpecError, CrossfadeWindow, audit_crossfade_spec,
    equal_power_midpoint_target, evaluate_at_frame, evaluate_gains, validate_overlap_window,
    verify_crossfade_energy,
};

fn sample_window() -> CrossfadeWindow {
    CrossfadeWindow {
        clip_a_start_frame: 0,
        clip_a_end_frame: 48_000,
        clip_b_start_frame: 24_000,
        clip_b_end_frame: 72_000,
        sample_rate_hz: 48_000,
        overlap_frames: 24_000,
        max_overlap_frames: 48_000,
    }
}

#[test]
fn linear_crossfade_conserves_amplitude_and_midpoint() {
    let config = CrossfadeConfig::new(CrossfadeShape::Linear);
    let report = match verify_crossfade_energy(&config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "线性校验不应失败: {err}");
            return;
        }
    };
    assert!((report.midpoint_fade_out - 0.5).abs() < 1e-12);
    assert!((report.midpoint_fade_in - 0.5).abs() < 1e-12);
    assert!((report.midpoint_amplitude_sum - 1.0).abs() < 1e-12);
    assert!((report.midpoint_power_sum - 0.5).abs() < 1e-12);
    assert!(report.amplitude_within_tolerance);
}

#[test]
fn equal_power_crossfade_conserves_power_across_grid() {
    let config = CrossfadeConfig::new(CrossfadeShape::EqualPower);
    let report = match verify_crossfade_energy(&config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "等功率校验不应失败: {err}");
            return;
        }
    };
    let target = equal_power_midpoint_target();
    assert!((report.midpoint_fade_out - target).abs() < 1e-12);
    assert!((report.midpoint_fade_in - target).abs() < 1e-12);
    assert!((report.midpoint_power_sum - 1.0).abs() < 1e-12);
    assert!(report.max_power_sum_error < 1e-12);
    assert!(report.power_within_tolerance);
}

#[test]
fn scurve_crossfade_is_symmetric_and_conserves_amplitude() {
    let config = CrossfadeConfig::new(CrossfadeShape::SCurve);
    let report = match verify_crossfade_energy(&config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "S 曲线校验不应失败: {err}");
            return;
        }
    };
    assert!((report.midpoint_fade_out - 0.5).abs() < 1e-12);
    assert!((report.midpoint_fade_in - 0.5).abs() < 1e-12);
    assert!(report.amplitude_within_tolerance);
    assert!(report.monotonic_ok);
}

#[test]
fn logarithmic_crossfade_boosts_midpoint_and_stays_monotonic() {
    let config = CrossfadeConfig::new(CrossfadeShape::Logarithmic);
    let report = match verify_crossfade_energy(&config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "对数校验不应失败: {err}");
            return;
        }
    };
    assert!(report.endpoints_ok);
    assert!(report.monotonic_ok);
    assert!(report.midpoint_balanced);
    assert!(report.midpoint_fade_in > 0.5);
    assert!(report.midpoint_power_sum > 0.5);
}

#[test]
fn overlap_window_validation_and_frame_evaluation() {
    let window = sample_window();
    let summary = match validate_overlap_window(window) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "有效重叠窗口不应失败: {err}");
            return;
        }
    };
    assert_eq!(summary.start_frame, 24_000);
    assert_eq!(summary.end_frame, 48_000);
    assert_eq!(summary.overlap_frames, 24_000);
    assert!((summary.duration_ms - 500.0).abs() < 1e-9);

    let config = CrossfadeConfig::new(CrossfadeShape::EqualPower);
    let mid = match evaluate_at_frame(window, 36_000, &config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "窗口中点帧不应失败: {err}");
            return;
        }
    };
    assert!((mid.progress - 0.5).abs() < 1e-12);
    assert!((mid.power_sum - 1.0).abs() < 1e-12);
}

#[test]
fn invalid_overlap_windows_report_chinese_errors() {
    let mut no_overlap = sample_window();
    no_overlap.clip_b_start_frame = 48_000;
    no_overlap.clip_b_end_frame = 72_000;
    let err = match validate_overlap_window(no_overlap) {
        Ok(_) => {
            assert!(false, "无重叠窗口应返回错误");
            return;
        }
        Err(value) => value,
    };
    assert_eq!(
        err,
        CrossfadeSpecError::ClipsDoNotOverlap {
            clip_a_end_frame: 48_000,
            clip_b_start_frame: 48_000
        }
    );
    assert!(err.to_string().contains("不存在重叠区间"));

    let mut exceeds = sample_window();
    exceeds.max_overlap_frames = 12_000;
    let err_limit = match validate_overlap_window(exceeds) {
        Ok(_) => {
            assert!(false, "超限重叠应返回错误");
            return;
        }
        Err(value) => value,
    };
    assert!(err_limit.to_string().contains("超过允许上限"));

    let mut bad_rate = sample_window();
    bad_rate.sample_rate_hz = 0;
    let err_rate = match validate_overlap_window(bad_rate) {
        Ok(_) => {
            assert!(false, "零采样率应返回错误");
            return;
        }
        Err(value) => value,
    };
    assert!(err_rate.to_string().contains("采样率必须大于 0"));
}

#[test]
fn invalid_progress_and_config_are_rejected() {
    let err_nan = evaluate_gains(CrossfadeShape::Linear, f64::NAN, 18.0);
    assert!(matches!(
        err_nan,
        Err(CrossfadeSpecError::ProgressOutOfRange { .. })
    ));

    let err_over = evaluate_gains(CrossfadeShape::EqualPower, 1.2, 18.0);
    assert!(matches!(
        err_over,
        Err(CrossfadeSpecError::ProgressOutOfRange { .. })
    ));

    let mut bad_cfg = CrossfadeConfig::new(CrossfadeShape::Logarithmic);
    bad_cfg.sample_count = 2;
    let err_samples = audit_crossfade_spec(&bad_cfg);
    assert!(matches!(
        err_samples,
        Err(CrossfadeSpecError::InvalidSampleCount { sample_count: 2 })
    ));

    let out_of_window = evaluate_at_frame(
        sample_window(),
        50_000,
        &CrossfadeConfig::new(CrossfadeShape::Linear),
    );
    assert!(matches!(
        out_of_window,
        Err(CrossfadeSpecError::FrameOutOfWindow { .. })
    ));
}
