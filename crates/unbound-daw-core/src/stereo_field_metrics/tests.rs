use super::*;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn generate_sine_pair(len: usize, cycles: f64, phase_offset: f64) -> (Vec<f64>, Vec<f64>) {
    let mut left = Vec::with_capacity(len);
    let mut right = Vec::with_capacity(len);
    for i in 0..len {
        let t = TAU * cycles * (i as f64) / (len as f64);
        left.push(t.sin());
        right.push((t + phase_offset).sin());
    }
    (left, right)
}

#[test]
fn mono_in_phase_signal_has_plus_one_correlation_and_zero_width() {
    let (left, right) = generate_sine_pair(1024, 8.0, 0.0);
    let config = StereoFieldConfig::default();
    let metrics = analyze_stereo_f64(&left, &right, &config).expect("分析单声道同相信号应成功");

    assert!(approx_eq(metrics.pearson_correlation, 1.0, 1.0e-12));
    assert!(approx_eq(metrics.uncentered_correlation, 1.0, 1.0e-12));
    assert!(approx_eq(metrics.stereo_width_index, 0.0, 1.0e-12));
    assert!(approx_eq(metrics.mid_side.side_energy, 0.0, 1.0e-12));
    assert!(approx_eq(metrics.mid_side.mid_energy_ratio, 1.0, 1.0e-12));
    assert!(approx_eq(metrics.mid_side.side_energy_ratio, 0.0, 1.0e-12));
    assert!(approx_eq(metrics.mid_side.mid_side_balance, -1.0, 1.0e-12));
    assert!(approx_eq(metrics.vector_stats.pan_balance, 0.0, 1.0e-12));
    assert!(approx_eq(
        metrics.vector_stats.spread_angle_rad,
        0.0,
        1.0e-12
    ));
    assert_eq!(metrics.alert_level, PhaseAlertLevel::Healthy);
    assert!(!metrics.is_silent);
    assert_eq!(metrics.mid_side.mid_side_ratio, None);
    assert_eq!(metrics.mid_side.mid_side_ratio_db, None);
    assert_eq!(metrics.vector_stats.anti_phase_sample_ratio, 0.0);
}

#[test]
fn anti_phase_signal_triggers_critical_alert_and_full_width() {
    let (left, right) = generate_sine_pair(1024, 8.0, std::f64::consts::PI);
    let config = StereoFieldConfig::default();
    let metrics = analyze_stereo_f64(&left, &right, &config).expect("分析反相信号应成功");

    assert!(approx_eq(metrics.pearson_correlation, -1.0, 1.0e-12));
    assert!(approx_eq(metrics.uncentered_correlation, -1.0, 1.0e-12));
    assert!(approx_eq(metrics.stereo_width_index, 1.0, 1.0e-12));
    assert!(approx_eq(metrics.mid_side.mid_energy, 0.0, 1.0e-12));
    assert!(approx_eq(metrics.mid_side.side_energy_ratio, 1.0, 1.0e-12));
    assert!(approx_eq(metrics.mid_side.mid_side_balance, 1.0, 1.0e-12));
    assert!(approx_eq(
        metrics.vector_stats.spread_angle_rad,
        FRAC_PI_2,
        1.0e-12
    ));
    assert_eq!(metrics.alert_level, PhaseAlertLevel::AntiPhaseCritical);
    assert!(metrics.alert_level.is_anti_phase_alert());
    assert_eq!(metrics.alert_level.label_zh(), "严重反相告警");
}

#[test]
fn quadrature_signal_has_zero_correlation_and_balanced_mid_side() {
    let (left, right) = generate_sine_pair(2048, 16.0, FRAC_PI_2);
    let config = StereoFieldConfig::default();
    let metrics = analyze_stereo_f64(&left, &right, &config).expect("分析正交信号应成功");

    assert!(approx_eq(metrics.pearson_correlation, 0.0, 1.0e-12));
    assert!(approx_eq(metrics.stereo_width_index, 0.5, 1.0e-12));
    assert!(approx_eq(metrics.mid_side.mid_energy_ratio, 0.5, 1.0e-12));
    assert!(approx_eq(metrics.mid_side.side_energy_ratio, 0.5, 1.0e-12));
    assert!(approx_eq(metrics.mid_side.mid_side_balance, 0.0, 1.0e-12));
    assert!(approx_eq(
        metrics.vector_stats.spread_angle_rad,
        FRAC_PI_4,
        1.0e-12
    ));
    let ratio = metrics.mid_side.mid_side_ratio.expect("存在有效 Side 能量");
    let ratio_db = metrics
        .mid_side
        .mid_side_ratio_db
        .expect("存在有效 dB 比值");
    assert!(approx_eq(ratio, 1.0, 1.0e-12));
    assert!(approx_eq(ratio_db, 0.0, 1.0e-12));
    assert_eq!(metrics.alert_level, PhaseAlertLevel::Healthy);
}

#[test]
fn anti_phase_warning_threshold_is_respected() {
    let phase = (115.0_f64).to_radians();
    let (left, right) = generate_sine_pair(2048, 8.0, phase);
    let config = StereoFieldConfig::default();
    let metrics = analyze_stereo_f64(&left, &right, &config).expect("分析相位偏移信号应成功");

    assert!(metrics.pearson_correlation <= config.anti_phase_warning_threshold);
    assert!(metrics.pearson_correlation > config.anti_phase_critical_threshold);
    assert_eq!(metrics.alert_level, PhaseAlertLevel::AntiPhaseWarning);
    assert_eq!(metrics.alert_level.label_zh(), "反相预警");
}

#[test]
fn silence_signal_returns_silent_state_and_safe_defaults() {
    let left = vec![0.0_f32; 256];
    let right = vec![0.0_f32; 256];
    let config = StereoFieldConfig::default();
    let metrics = analyze_stereo_f32(&left, &right, &config).expect("分析静音信号应成功");

    assert!(metrics.is_silent);
    assert_eq!(metrics.alert_level, PhaseAlertLevel::Silent);
    assert_eq!(metrics.pearson_correlation, 0.0);
    assert_eq!(metrics.stereo_width_index, 0.0);
    assert_eq!(metrics.mid_side.total_energy, 0.0);
    assert_eq!(metrics.mid_side.mid_side_ratio, None);
    assert_eq!(metrics.mid_side.mid_side_ratio_db, None);
    assert_eq!(metrics.vector_stats.pan_balance, 0.0);
}

#[test]
fn interleaved_matches_split_f32_checksum_exactly() {
    let left = vec![0.25_f32, -0.5, 0.75, -0.125, 0.5, -0.25];
    let right = vec![0.125_f32, -0.25, 0.25, 0.5, -0.5, 0.125];
    let mut interleaved = Vec::with_capacity(left.len() * 2);
    for (&l, &r) in left.iter().zip(right.iter()) {
        interleaved.push(l);
        interleaved.push(r);
    }

    let config = StereoFieldConfig::default();
    let split_metrics = analyze_stereo_f32(&left, &right, &config).expect("分轨分析应成功");
    let inter_metrics =
        analyze_stereo_interleaved_f32(&interleaved, &config).expect("交错分析应成功");

    assert_eq!(split_metrics, inter_metrics);
    assert_eq!(
        split_metrics.deterministic_checksum,
        inter_metrics.deterministic_checksum
    );
}

#[test]
fn determinism_verification_and_checksum_stability() {
    let (left, right) = generate_sine_pair(512, 5.0, 0.73);
    let config = StereoFieldConfig::default();
    let metrics = verify_stereo_determinism_f64(&left, &right, &config).expect("确定性校验应通过");

    assert_eq!(metrics.deterministic_checksum, metrics.recompute_checksum());
    assert!(metrics.summary_zh().contains("相位健康"));
}

#[test]
fn dc_offset_is_removed_by_pearson_correlation() {
    let left = vec![1.5, 0.5, 1.5, 0.5, 1.5, 0.5];
    let right = vec![-2.5, -1.5, -2.5, -1.5, -2.5, -1.5];
    let config = StereoFieldConfig::default();
    let metrics = analyze_stereo_f64(&left, &right, &config).expect("直流偏置信号分析应成功");

    assert!(approx_eq(metrics.pearson_correlation, -1.0, 1.0e-12));
    assert!(approx_eq(metrics.vector_stats.dc_offset_left, 1.0, 1.0e-12));
    assert!(approx_eq(
        metrics.vector_stats.dc_offset_right,
        -2.0,
        1.0e-12
    ));
}

#[test]
fn error_paths_return_chinese_messages() {
    let config = StereoFieldConfig::default();

    let empty_err = analyze_stereo_f64(&[], &[], &config).expect_err("空数组应返回错误");
    assert!(empty_err.to_string().contains("空"));

    let mismatch_err =
        analyze_stereo_f64(&[0.1, 0.2], &[0.1], &config).expect_err("长度不一致应返回错误");
    assert!(mismatch_err.to_string().contains("长度不一致"));

    let odd_err = analyze_stereo_interleaved_f32(&[0.1, 0.2, 0.3], &config)
        .expect_err("奇数长度交错数组应返回错误");
    assert!(odd_err.to_string().contains("偶数"));

    let nan_err =
        analyze_stereo_f64(&[f64::NAN, 0.0], &[0.0, 0.0], &config).expect_err("NaN 样本应返回错误");
    assert!(nan_err.to_string().contains("非有限"));

    let bad_cfg = StereoFieldConfig {
        anti_phase_warning_threshold: -0.8,
        anti_phase_critical_threshold: -0.5,
        silence_energy_threshold: 1.0e-12,
    };
    let cfg_err = bad_cfg.validate().expect_err("倒置阈值应返回错误");
    assert!(cfg_err.to_string().contains("阈值顺序非法"));
}

#[test]
fn hard_panned_left_signal_has_negative_one_pan_and_half_width() {
    let left = vec![1.0, -1.0, 1.0, -1.0];
    let right = vec![0.0, 0.0, 0.0, 0.0];
    let config = StereoFieldConfig::default();
    let metrics = analyze_stereo_f64(&left, &right, &config).expect("极左声道分析应成功");

    assert!(approx_eq(metrics.vector_stats.pan_balance, -1.0, 1.0e-12));
    assert!(approx_eq(metrics.stereo_width_index, 0.5, 1.0e-12));
    assert_eq!(metrics.vector_stats.quadrant_counts, [2, 2, 0, 0]);
}
