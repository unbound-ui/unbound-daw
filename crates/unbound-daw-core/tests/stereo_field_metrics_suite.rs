#[path = "../src/stereo_field_metrics/mod.rs"]
mod stereo_field_metrics;

use std::error::Error;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

use stereo_field_metrics::{
    DEFAULT_ANTI_PHASE_CRITICAL_THRESHOLD, DEFAULT_ANTI_PHASE_WARNING_THRESHOLD,
    DEFAULT_SILENCE_ENERGY_THRESHOLD, PhaseAlertLevel, StereoFieldConfig, StereoFieldError,
    StereoFieldMetrics, analyze_stereo_f32, analyze_stereo_f64, analyze_stereo_interleaved_f32,
    classify_phase_alert, verify_stereo_determinism_f64,
};

fn approx_eq(actual: f64, expected: f64, eps: f64) -> bool {
    (actual - expected).abs() <= eps
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn is_positive_zero(value: f64) -> bool {
    value == 0.0 && value.is_sign_positive()
}

fn generate_sine_pair(len: usize, cycles: f64, phase_offset: f64) -> (Vec<f64>, Vec<f64>) {
    let mut left = Vec::with_capacity(len);
    let mut right = Vec::with_capacity(len);
    for idx in 0..len {
        let angle = TAU * cycles * (idx as f64) / (len as f64);
        left.push(angle.sin());
        right.push((angle + phase_offset).sin());
    }
    (left, right)
}

fn require_err<T>(
    result: Result<T, StereoFieldError>,
    label: &str,
) -> Result<StereoFieldError, String> {
    match result {
        Err(err) => Ok(err),
        Ok(_) => Err(format!("预期返回错误但执行成功：{label}")),
    }
}

fn assert_approx(actual: f64, expected: f64, eps: f64, label: &str) {
    assert!(
        approx_eq(actual, expected, eps),
        "{label}：实际值={actual}，预期值={expected}，误差上限={eps}"
    );
}

fn assert_metrics_all_finite(metrics: &StereoFieldMetrics) {
    assert!(metrics.pearson_correlation.is_finite());
    assert!(metrics.uncentered_correlation.is_finite());
    assert!(metrics.stereo_width_index.is_finite());
    assert!(metrics.mid_side.mid_energy.is_finite());
    assert!(metrics.mid_side.side_energy.is_finite());
    assert!(metrics.mid_side.total_energy.is_finite());
    assert!(metrics.mid_side.mid_rms.is_finite());
    assert!(metrics.mid_side.side_rms.is_finite());
    assert!(metrics.mid_side.mid_energy_ratio.is_finite());
    assert!(metrics.mid_side.side_energy_ratio.is_finite());
    if let Some(ratio) = metrics.mid_side.mid_side_ratio {
        assert!(ratio.is_finite());
    }
    if let Some(ratio_db) = metrics.mid_side.mid_side_ratio_db {
        assert!(ratio_db.is_finite());
    }
    assert!(metrics.mid_side.mid_side_balance.is_finite());
    assert!(metrics.vector_stats.left_energy.is_finite());
    assert!(metrics.vector_stats.right_energy.is_finite());
    assert!(metrics.vector_stats.left_rms.is_finite());
    assert!(metrics.vector_stats.right_rms.is_finite());
    assert!(metrics.vector_stats.left_peak.is_finite());
    assert!(metrics.vector_stats.right_peak.is_finite());
    assert!(metrics.vector_stats.dc_offset_left.is_finite());
    assert!(metrics.vector_stats.dc_offset_right.is_finite());
    assert!(metrics.vector_stats.pan_balance.is_finite());
    assert!(metrics.vector_stats.vector_magnitude_mean.is_finite());
    assert!(metrics.vector_stats.vector_magnitude_max.is_finite());
    assert!(metrics.vector_stats.spread_angle_rad.is_finite());
    for ratio in metrics.vector_stats.quadrant_ratios {
        assert!(ratio.is_finite());
    }
    assert!(metrics.vector_stats.anti_phase_sample_ratio.is_finite());
}

#[test]
fn correlation_phase_sweep_and_dc_offset_removal() -> Result<(), Box<dyn Error>> {
    let config = StereoFieldConfig::default();
    let phases_deg = [0.0_f64, 45.0, 60.0, 90.0, 120.0, 135.0, 180.0];

    for deg in phases_deg {
        let phase = deg.to_radians();
        let (left, right) = generate_sine_pair(2048, 16.0, phase);
        let metrics = analyze_stereo_f64(&left, &right, &config)?;
        assert_metrics_all_finite(&metrics);
        let expected_corr = phase.cos();
        assert_approx(metrics.pearson_correlation, expected_corr, 1.0e-12, "Pearson 相位相关");
        assert_approx(
            metrics.uncentered_correlation,
            expected_corr,
            1.0e-12,
            "未中心化相位相关",
        );
        assert!(metrics.pearson_correlation >= -1.0 && metrics.pearson_correlation <= 1.0);
        assert!(metrics.uncentered_correlation >= -1.0 && metrics.uncentered_correlation <= 1.0);
    }

    let constant_left = vec![0.75_f64; 64];
    let constant_right = vec![-0.5_f64; 64];
    let constant_metrics = analyze_stereo_f64(&constant_left, &constant_right, &config)?;
    assert!(is_positive_zero(constant_metrics.pearson_correlation));
    assert_approx(constant_metrics.uncentered_correlation, -1.0, 1.0e-12, "直流反相未中心化相关");
    assert_approx(constant_metrics.vector_stats.dc_offset_left, 0.75, 1.0e-12, "左声道直流偏置");
    assert_approx(constant_metrics.vector_stats.dc_offset_right, -0.5, 1.0e-12, "右声道直流偏置");

    let ac_with_dc_left = vec![10.0, 11.0, 9.0, 10.0, 11.0, 9.0];
    let ac_with_dc_right = vec![-5.0, -4.0, -6.0, -5.0, -4.0, -6.0];
    let dc_metrics = analyze_stereo_f64(&ac_with_dc_left, &ac_with_dc_right, &config)?;
    assert_approx(dc_metrics.pearson_correlation, 1.0, 1.0e-12, "去直流后同相相关系数");
    assert!(dc_metrics.uncentered_correlation < 0.0);

    Ok(())
}

#[test]
fn mid_side_energy_conservation_ratios_and_db_clamping() -> Result<(), Box<dyn Error>> {
    let config = StereoFieldConfig::default();

    let (mid_left, mid_right) = generate_sine_pair(1024, 8.0, 0.0);
    let mid_metrics = analyze_stereo_f64(&mid_left, &mid_right, &config)?;
    assert_approx(
        mid_metrics.mid_side.total_energy,
        mid_metrics.vector_stats.left_energy + mid_metrics.vector_stats.right_energy,
        1.0e-12,
        "纯 Mid 正交能量守恒",
    );
    assert_approx(mid_metrics.mid_side.mid_energy_ratio, 1.0, 1.0e-12, "纯 Mid 占比");
    assert_approx(mid_metrics.mid_side.side_energy_ratio, 0.0, 1.0e-12, "纯 Mid Side 占比");
    assert_approx(mid_metrics.mid_side.mid_side_balance, -1.0, 1.0e-12, "纯 Mid 平衡");
    assert_eq!(mid_metrics.mid_side.mid_side_ratio, None);
    assert_eq!(mid_metrics.mid_side.mid_side_ratio_db, None);

    let (side_left, side_right) = generate_sine_pair(1024, 8.0, PI);
    let side_metrics = analyze_stereo_f64(&side_left, &side_right, &config)?;
    assert_approx(
        side_metrics.mid_side.total_energy,
        side_metrics.vector_stats.left_energy + side_metrics.vector_stats.right_energy,
        1.0e-12,
        "纯 Side 正交能量守恒",
    );
    assert_approx(side_metrics.mid_side.side_energy_ratio, 1.0, 1.0e-12, "纯 Side 占比");
    assert_approx(side_metrics.mid_side.mid_side_balance, 1.0, 1.0e-12, "纯 Side 平衡");
    assert_eq!(side_metrics.mid_side.mid_side_ratio_db, None);

    let (quad_left, quad_right) = generate_sine_pair(2048, 16.0, FRAC_PI_2);
    let quad_metrics = analyze_stereo_f64(&quad_left, &quad_right, &config)?;
    assert_approx(
        quad_metrics.mid_side.total_energy,
        quad_metrics.vector_stats.left_energy + quad_metrics.vector_stats.right_energy,
        1.0e-12,
        "正交信号能量守恒",
    );
    assert_approx(quad_metrics.stereo_width_index, 0.5, 1.0e-12, "正交宽度指数");
    assert_approx(quad_metrics.vector_stats.spread_angle_rad, FRAC_PI_4, 1.0e-12, "正交扩展角");
    match quad_metrics.mid_side.mid_side_ratio {
        Some(ratio) => assert_approx(ratio, 1.0, 1.0e-12, "正交 M/S 比"),
        None => return Err("正交信号应产生有效 mid_side_ratio".into()),
    }
    match quad_metrics.mid_side.mid_side_ratio_db {
        Some(ratio_db) => assert_approx(ratio_db, 0.0, 1.0e-12, "正交 M/S dB"),
        None => return Err("正交信号应产生有效 mid_side_ratio_db".into()),
    }

    let extreme_mid_left = vec![1.0_f64, -1.0, 1.0, -1.0];
    let extreme_mid_right = vec![1.0_f64 - 1.0e-8, -1.0 + 1.0e-8, 1.0 - 1.0e-8, -1.0 + 1.0e-8];
    let extreme_metrics = analyze_stereo_f64(&extreme_mid_left, &extreme_mid_right, &config)?;
    match extreme_metrics.mid_side.mid_side_ratio_db {
        Some(ratio_db) => {
            assert!(ratio_db <= 120.0 && ratio_db >= -120.0);
            assert!(ratio_db > 100.0);
        }
        None => return Err("极强 Mid 信号仍应产生限幅后的 dB 比值".into()),
    }

    Ok(())
}

#[test]
fn goniometer_quadrant_boundaries_pan_and_magnitudes() -> Result<(), Box<dyn Error>> {
    let config = StereoFieldConfig::default();

    let left = vec![1.0_f64, -1.0, -1.0, 1.0, 0.0, 0.0, 2.0, -2.0];
    let right = vec![1.0_f64, 1.0, -1.0, -1.0, 0.0, -1.0, 0.0, 0.0];
    let metrics = analyze_stereo_f64(&left, &right, &config)?;
    assert_metrics_all_finite(&metrics);

    assert_eq!(metrics.sample_count, 8);
    assert_eq!(metrics.vector_stats.quadrant_counts, [3, 2, 1, 2]);
    let count_sum: u64 = metrics.vector_stats.quadrant_counts.iter().sum();
    assert_eq!(count_sum as usize, metrics.sample_count);

    let ratio_sum: f64 = metrics.vector_stats.quadrant_ratios.iter().sum();
    assert_approx(ratio_sum, 1.0, 1.0e-12, "四象限占比之和");
    assert_approx(metrics.vector_stats.quadrant_ratios[0], 3.0 / 8.0, 1.0e-12, "第一象限占比");
    assert_approx(metrics.vector_stats.quadrant_ratios[1], 2.0 / 8.0, 1.0e-12, "第二象限占比");
    assert_approx(metrics.vector_stats.quadrant_ratios[2], 1.0 / 8.0, 1.0e-12, "第三象限占比");
    assert_approx(metrics.vector_stats.quadrant_ratios[3], 2.0 / 8.0, 1.0e-12, "第四象限占比");

    assert_approx(metrics.vector_stats.left_peak, 2.0, 1.0e-12, "左声道峰值");
    assert_approx(metrics.vector_stats.right_peak, 1.0, 1.0e-12, "右声道峰值");
    assert_approx(metrics.vector_stats.vector_magnitude_max, 2.0, 1.0e-12, "最大矢量模长");
    assert_approx(metrics.vector_stats.anti_phase_sample_ratio, 2.0 / 8.0, 1.0e-12, "反相采样占比");

    let expected_mean_mag = (4.0 * 2.0_f64.sqrt() + 0.0 + 1.0 + 2.0 + 2.0) / 8.0;
    assert_approx(
        metrics.vector_stats.vector_magnitude_mean,
        expected_mean_mag,
        1.0e-12,
        "平均矢量模长",
    );

    let hard_left = analyze_stereo_f64(&[1.0, -1.0], &[0.0, 0.0], &config)?;
    assert_approx(hard_left.vector_stats.pan_balance, -1.0, 1.0e-12, "极左声像平衡");
    assert_approx(hard_left.vector_stats.spread_angle_rad, FRAC_PI_4, 1.0e-12, "极左扩展角");

    let hard_right = analyze_stereo_f64(&[0.0, 0.0], &[1.0, -1.0], &config)?;
    assert_approx(hard_right.vector_stats.pan_balance, 1.0, 1.0e-12, "极右声像平衡");
    assert_approx(hard_right.vector_stats.spread_angle_rad, FRAC_PI_4, 1.0e-12, "极右扩展角");

    let single = analyze_stereo_f64(&[0.3], &[-0.4], &config)?;
    assert_eq!(single.sample_count, 1);
    assert_approx(single.vector_stats.vector_magnitude_max, 0.5, 1.0e-12, "单采样模长最大值");
    assert_approx(single.vector_stats.vector_magnitude_mean, 0.5, 1.0e-12, "单采样模长均值");
    assert_eq!(single.vector_stats.quadrant_counts, [0, 0, 0, 1]);
    assert_approx(single.vector_stats.anti_phase_sample_ratio, 1.0, 1.0e-12, "单反相采样占比");

    let anti_phase_only = analyze_stereo_f64(&[1.0, -1.0], &[-1.0, 1.0], &config)?;
    assert_approx(
        anti_phase_only.vector_stats.spread_angle_rad,
        FRAC_PI_2,
        1.0e-12,
        "纯反相扩展角",
    );

    Ok(())
}

#[test]
fn non_finite_sample_sanitization_rejects_nan_and_infinities() -> Result<(), Box<dyn Error>> {
    let config = StereoFieldConfig::default();
    let bad_values = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

    for bad in bad_values {
        let left_err = require_err(
            analyze_stereo_f64(&[0.1, bad, 0.2], &[0.1, 0.2, 0.3], &config),
            "f64 左声道非有限采样",
        )?;
        match left_err {
            StereoFieldError::NonFiniteSample {
                channel,
                index,
                value,
            } => {
                assert_eq!(channel, "左声道");
                assert_eq!(index, 1);
                assert!(!value.is_finite());
            }
            other => return Err(format!("预期 NonFiniteSample，实际：{other}").into()),
        }

        let right_err = require_err(
            analyze_stereo_f64(&[0.1, 0.2, 0.3], &[0.1, 0.2, bad], &config),
            "f64 右声道非有限采样",
        )?;
        match right_err {
            StereoFieldError::NonFiniteSample {
                channel,
                index,
                value,
            } => {
                assert_eq!(channel, "右声道");
                assert_eq!(index, 2);
                assert!(!value.is_finite());
            }
            other => return Err(format!("预期 NonFiniteSample，实际：{other}").into()),
        }
    }

    let bad_f32_values = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for bad in bad_f32_values {
        let split_left_err = require_err(
            analyze_stereo_f32(&[bad, 0.0], &[0.0, 0.0], &config),
            "f32 分轨左声道非有限采样",
        )?;
        assert!(matches!(
            split_left_err,
            StereoFieldError::NonFiniteSample {
                channel: "左声道",
                index: 0,
                ..
            }
        ));

        let split_right_err = require_err(
            analyze_stereo_f32(&[0.0, 0.0], &[0.0, bad], &config),
            "f32 分轨右声道非有限采样",
        )?;
        assert!(matches!(
            split_right_err,
            StereoFieldError::NonFiniteSample {
                channel: "右声道",
                index: 1,
                ..
            }
        ));

        let inter_left_err = require_err(
            analyze_stereo_interleaved_f32(&[0.0, 0.0, bad, 0.1], &config),
            "f32 交错左声道非有限采样",
        )?;
        assert!(matches!(
            inter_left_err,
            StereoFieldError::NonFiniteSample {
                channel: "左声道",
                index: 1,
                ..
            }
        ));

        let inter_right_err = require_err(
            analyze_stereo_interleaved_f32(&[0.0, bad, 0.1, 0.2], &config),
            "f32 交错右声道非有限采样",
        )?;
        assert!(matches!(
            inter_right_err,
            StereoFieldError::NonFiniteSample {
                channel: "右声道",
                index: 0,
                ..
            }
        ));
    }

    Ok(())
}

#[test]
fn config_validation_and_phase_alert_classification_boundaries() -> Result<(), Box<dyn Error>> {
    let default_cfg = StereoFieldConfig::default();
    assert_eq!(default_cfg.anti_phase_warning_threshold, DEFAULT_ANTI_PHASE_WARNING_THRESHOLD);
    assert_eq!(default_cfg.anti_phase_critical_threshold, DEFAULT_ANTI_PHASE_CRITICAL_THRESHOLD);
    assert_eq!(default_cfg.silence_energy_threshold, DEFAULT_SILENCE_ENERGY_THRESHOLD);
    default_cfg.validate()?;

    let invalid_warning = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.01, 1.01];
    for value in invalid_warning {
        let cfg = StereoFieldConfig {
            anti_phase_warning_threshold: value,
            ..default_cfg
        };
        let err = require_err(cfg.validate(), "非法预警阈值")?;
        assert!(matches!(err, StereoFieldError::InvalidWarningThreshold { .. }));
    }

    let invalid_critical = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.01, 1.01];
    for value in invalid_critical {
        let cfg = StereoFieldConfig {
            anti_phase_critical_threshold: value,
            ..default_cfg
        };
        let err = require_err(cfg.validate(), "非法严重告警阈值")?;
        assert!(matches!(err, StereoFieldError::InvalidCriticalThreshold { .. }));
    }

    let inverted_cfg = StereoFieldConfig {
        anti_phase_warning_threshold: -0.6,
        anti_phase_critical_threshold: -0.6,
        ..default_cfg
    };
    let order_err = require_err(inverted_cfg.validate(), "相等阈值顺序非法")?;
    assert!(matches!(order_err, StereoFieldError::ThresholdOrderInvalid { .. }));

    let invalid_silence = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0e-12];
    for value in invalid_silence {
        let cfg = StereoFieldConfig {
            silence_energy_threshold: value,
            ..default_cfg
        };
        let err = require_err(cfg.validate(), "非法静音能量阈值")?;
        assert!(matches!(err, StereoFieldError::InvalidSilenceThreshold { .. }));
    }

    assert_eq!(
        classify_phase_alert(-1.0, default_cfg.silence_energy_threshold, &default_cfg),
        PhaseAlertLevel::Silent
    );
    assert_eq!(
        classify_phase_alert(-0.6, 1.0, &default_cfg),
        PhaseAlertLevel::AntiPhaseCritical
    );
    assert_eq!(
        classify_phase_alert(-0.59, 1.0, &default_cfg),
        PhaseAlertLevel::AntiPhaseWarning
    );
    assert_eq!(
        classify_phase_alert(-0.2, 1.0, &default_cfg),
        PhaseAlertLevel::AntiPhaseWarning
    );
    assert_eq!(classify_phase_alert(-0.19, 1.0, &default_cfg), PhaseAlertLevel::Healthy);

    assert!(!PhaseAlertLevel::Silent.is_anti_phase_alert());
    assert!(!PhaseAlertLevel::Healthy.is_anti_phase_alert());
    assert!(PhaseAlertLevel::AntiPhaseWarning.is_anti_phase_alert());
    assert!(PhaseAlertLevel::AntiPhaseCritical.is_anti_phase_alert());

    assert_eq!(PhaseAlertLevel::Silent.label_zh(), "静音");
    assert_eq!(PhaseAlertLevel::Healthy.label_zh(), "相位健康");
    assert_eq!(PhaseAlertLevel::AntiPhaseWarning.label_zh(), "反相预警");
    assert_eq!(PhaseAlertLevel::AntiPhaseCritical.label_zh(), "严重反相告警");

    Ok(())
}

#[test]
fn input_shape_validation_covers_empty_mismatch_and_odd_interleaved() -> Result<(), Box<dyn Error>>
{
    let config = StereoFieldConfig::default();

    let empty_f64 = require_err(analyze_stereo_f64(&[], &[], &config), "空 f64 输入")?;
    assert_eq!(empty_f64, StereoFieldError::EmptyInput);

    let empty_f32 = require_err(analyze_stereo_f32(&[], &[], &config), "空 f32 输入")?;
    assert_eq!(empty_f32, StereoFieldError::EmptyInput);

    let empty_inter = require_err(
        analyze_stereo_interleaved_f32(&[], &config),
        "空交错输入",
    )?;
    assert_eq!(empty_inter, StereoFieldError::EmptyInput);

    let mismatch_f64 = require_err(
        analyze_stereo_f64(&[0.1, 0.2], &[0.1], &config),
        "f64 长度不一致",
    )?;
    assert_eq!(
        mismatch_f64,
        StereoFieldError::ChannelLengthMismatch {
            left_len: 2,
            right_len: 1
        }
    );

    let mismatch_f32 = require_err(
        analyze_stereo_f32(&[0.1_f32], &[0.1_f32, 0.2, 0.3], &config),
        "f32 长度不一致",
    )?;
    assert_eq!(
        mismatch_f32,
        StereoFieldError::ChannelLengthMismatch {
            left_len: 1,
            right_len: 3
        }
    );

    let odd_inter = require_err(
        analyze_stereo_interleaved_f32(&[0.1_f32, 0.2, 0.3], &config),
        "奇数长度交错输入",
    )?;
    assert_eq!(odd_inter, StereoFieldError::OddInterleavedLength { len: 3 });

    Ok(())
}

#[test]
fn determinism_signed_zero_normalization_and_cross_api_parity() -> Result<(), Box<dyn Error>> {
    let config = StereoFieldConfig::default();

    let pos_zero_metrics =
        verify_stereo_determinism_f64(&[0.0, 0.0, 0.0], &[0.0, 0.0, 0.0], &config)?;
    let neg_zero_metrics =
        verify_stereo_determinism_f64(&[-0.0, -0.0, -0.0], &[-0.0, -0.0, -0.0], &config)?;

    assert_eq!(pos_zero_metrics, neg_zero_metrics);
    assert_eq!(
        pos_zero_metrics.deterministic_checksum,
        neg_zero_metrics.deterministic_checksum
    );
    assert_eq!(
        pos_zero_metrics.deterministic_checksum,
        pos_zero_metrics.recompute_checksum()
    );
    assert!(is_positive_zero(neg_zero_metrics.vector_stats.dc_offset_left));
    assert!(is_positive_zero(neg_zero_metrics.vector_stats.dc_offset_right));
    assert!(is_positive_zero(neg_zero_metrics.mid_side.total_energy));
    assert!(neg_zero_metrics.is_silent);

    let left_f32 = vec![0.5_f32, -0.25, 0.75, -0.125, 0.375, -0.625];
    let right_f32 = vec![0.25_f32, -0.5, 0.125, 0.375, -0.25, 0.5];
    let left_f64: Vec<f64> = left_f32.iter().map(|&v| f64::from(v)).collect();
    let right_f64: Vec<f64> = right_f32.iter().map(|&v| f64::from(v)).collect();
    let mut interleaved = Vec::with_capacity(left_f32.len() * 2);
    for (&l, &r) in left_f32.iter().zip(right_f32.iter()) {
        interleaved.push(l);
        interleaved.push(r);
    }

    let split_f32 = analyze_stereo_f32(&left_f32, &right_f32, &config)?;
    let inter_f32 = analyze_stereo_interleaved_f32(&interleaved, &config)?;
    let direct_f64 = analyze_stereo_f64(&left_f64, &right_f64, &config)?;

    assert_eq!(split_f32, inter_f32);
    assert_eq!(split_f32, direct_f64);
    assert_eq!(split_f32.deterministic_checksum, direct_f64.deterministic_checksum);

    let summary = direct_f64.summary_zh();
    assert!(contains_cjk(&summary));
    assert!(summary.contains("状态："));
    assert!(summary.contains("相位相关："));
    assert!(summary.contains("立体声宽度："));
    assert!(summary.contains("Mid/Side 能量占比："));

    Ok(())
}

#[test]
fn all_error_variants_render_simplified_chinese_messages() {
    let cases: [(StereoFieldError, &str); 9] = [
        (StereoFieldError::EmptyInput, "空"),
        (
            StereoFieldError::ChannelLengthMismatch {
                left_len: 4,
                right_len: 2,
            },
            "长度不一致",
        ),
        (StereoFieldError::OddInterleavedLength { len: 5 }, "偶数"),
        (
            StereoFieldError::NonFiniteSample {
                channel: "左声道",
                index: 3,
                value: f64::NAN,
            },
            "非有限采样值",
        ),
        (
            StereoFieldError::InvalidWarningThreshold { value: 2.0 },
            "反相预警阈值非法",
        ),
        (
            StereoFieldError::InvalidCriticalThreshold { value: -2.0 },
            "严重反相告警阈值非法",
        ),
        (
            StereoFieldError::ThresholdOrderInvalid {
                warning: -0.7,
                critical: -0.3,
            },
            "阈值顺序非法",
        ),
        (
            StereoFieldError::InvalidSilenceThreshold { value: -0.1 },
            "静音能量阈值非法",
        ),
        (
            StereoFieldError::DeterminismMismatch {
                first_checksum: 0x0123_4567_89ab_cdef,
                second_checksum: 0xfedc_ba98_7654_3210,
            },
            "确定性校验失败",
        ),
    ];

    for (err, expected_keyword) in cases {
        let rendered = err.to_string();
        assert!(
            contains_cjk(&rendered),
            "错误文案必须包含简体中文：{rendered}"
        );
        assert!(
            rendered.contains(expected_keyword),
            "错误文案缺失关键词「{expected_keyword}」：{rendered}"
        );
        let as_std_err: &dyn Error = &err;
        assert!(as_std_err.source().is_none());
    }
}
