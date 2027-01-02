use std::collections::BTreeMap;

use super::{
    LevelCompensationLaw, MonoSumChannelConfig, MonoSumListenMatrixSpec, MonoSumListenMode,
    MonoSumValidationError, PhaseCorrelationHealth, StereoFrame, mono_sum_left_right_diff_listen,
    process_stereo_frame, recommended_compensation_law,
};

fn build_wave(
    frame_count: usize,
    left_amp: f64,
    right_amp: f64,
    phase_offset_rad: f64,
) -> Vec<StereoFrame> {
    let mut frames = Vec::with_capacity(frame_count);
    for idx in 0..frame_count {
        let t = idx as f64 / 48_000.0;
        let omega = 2.0 * std::f64::consts::PI * 1000.0 * t;
        frames.push(StereoFrame::new(
            left_amp * omega.sin(),
            right_amp * (omega + phase_offset_rad).sin(),
        ));
    }
    frames
}

#[test]
fn test_mode_labels_and_compensation_requirement() {
    let modes = MonoSumListenMode::all_modes();
    assert_eq!(modes.len(), 5);
    assert!(!MonoSumListenMode::StereoPassThrough.requires_sum_compensation());
    assert!(MonoSumListenMode::MonoSumLeftPlusRight.requires_sum_compensation());
    assert!(MonoSumListenMode::MonoDiffLeftMinusRight.requires_sum_compensation());
    assert!(!MonoSumListenMode::LeftOnly.requires_sum_compensation());
    assert!(!MonoSumListenMode::RightOnly.requires_sum_compensation());
    assert_eq!(
        MonoSumListenMode::MonoDiffLeftMinusRight.label_zh(),
        "差值监听(L-R)"
    );
}

#[test]
fn test_process_stereo_frame_all_modes() {
    let frame = StereoFrame::new(0.8, 0.2);

    let stereo = process_stereo_frame(
        frame,
        MonoSumListenMode::StereoPassThrough,
        LevelCompensationLaw::UnityZeroDb,
        false,
    );
    assert!((stereo.left - 0.8).abs() < 1.0e-12);
    assert!((stereo.right - 0.2).abs() < 1.0e-12);

    let mono = process_stereo_frame(
        frame,
        MonoSumListenMode::MonoSumLeftPlusRight,
        LevelCompensationLaw::VoltageSumMinus6Db,
        false,
    );
    assert!((mono.left - 0.5).abs() < 1.0e-12);
    assert!((mono.right - 0.5).abs() < 1.0e-12);

    let diff = process_stereo_frame(
        frame,
        MonoSumListenMode::MonoDiffLeftMinusRight,
        LevelCompensationLaw::VoltageSumMinus6Db,
        false,
    );
    assert!((diff.left - 0.3).abs() < 1.0e-12);
    assert!((diff.right - 0.3).abs() < 1.0e-12);

    let left_only = process_stereo_frame(
        frame,
        MonoSumListenMode::LeftOnly,
        LevelCompensationLaw::UnityZeroDb,
        false,
    );
    assert!((left_only.left - 0.8).abs() < 1.0e-12);
    assert!((left_only.right - 0.8).abs() < 1.0e-12);

    let right_only = process_stereo_frame(
        frame,
        MonoSumListenMode::RightOnly,
        LevelCompensationLaw::UnityZeroDb,
        true,
    );
    assert!((right_only.left + 0.2).abs() < 1.0e-12);
    assert!((right_only.right + 0.2).abs() < 1.0e-12);
}

#[test]
fn test_voltage_sum_compensation_prevents_clipping_on_identical_lr() {
    let mut config = MonoSumChannelConfig::default_for_channel("master");
    config.listen_mode = MonoSumListenMode::MonoSumLeftPlusRight;
    config.compensation_law = LevelCompensationLaw::VoltageSumMinus6Db;
    config.peak_ceiling_dbfs = -0.1;

    let frames = build_wave(480, 0.9, 0.9, 0.0);
    let report = match mono_sum_left_right_diff_listen(&config, &frames) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外校验错误: {err}");
            return;
        }
    };

    assert!((report.metrics.phase_correlation - 1.0).abs() < 1.0e-6);
    assert_eq!(report.metrics.phase_health, PhaseCorrelationHealth::InPhase);
    assert!((report.metrics.output_peak_left - 0.9).abs() < 1.0e-3);
    assert_eq!(report.metrics.clip_sample_count, 0);
    assert!(!report.metrics.peak_ceiling_exceeded);
    assert_eq!(
        report.metrics.recommended_compensation,
        LevelCompensationLaw::VoltageSumMinus6Db
    );
}

#[test]
fn test_equal_power_compensation_on_quadrature_stereo() {
    let mut config = MonoSumChannelConfig::default_for_channel("synth_pad");
    config.listen_mode = MonoSumListenMode::MonoSumLeftPlusRight;
    config.compensation_law = LevelCompensationLaw::EqualPowerMinus3Db;
    config.peak_ceiling_dbfs = 0.0;

    let frames = build_wave(480, 0.5, 0.5, std::f64::consts::FRAC_PI_2);
    let report = match mono_sum_left_right_diff_listen(&config, &frames) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外校验错误: {err}");
            return;
        }
    };

    assert!(report.metrics.phase_correlation.abs() < 1.0e-2);
    assert_eq!(
        report.metrics.phase_health,
        PhaseCorrelationHealth::BalancedStereo
    );
    assert!(report.metrics.energy_ratio_db.abs() < 0.2);
    assert_eq!(
        report.metrics.recommended_compensation,
        LevelCompensationLaw::EqualPowerMinus3Db
    );
}

#[test]
fn test_antiphase_detection_and_polarity_invert_fix() {
    let mut config = MonoSumChannelConfig::default_for_channel("overhead");
    config.listen_mode = MonoSumListenMode::MonoSumLeftPlusRight;
    config.compensation_law = LevelCompensationLaw::EqualPowerMinus3Db;

    let frames = build_wave(480, 0.7, 0.7, std::f64::consts::PI);
    let risky = match mono_sum_left_right_diff_listen(&config, &frames) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外校验错误: {err}");
            return;
        }
    };
    assert!((risky.metrics.phase_correlation + 1.0).abs() < 1.0e-6);
    assert_eq!(
        risky.metrics.phase_health,
        PhaseCorrelationHealth::SevereCancellationRisk
    );
    assert!(risky.metrics.cancellation_ratio_db < -20.0);
    assert!(!risky.warnings.is_empty());
    assert!(risky.warnings[0].contains("严重反相抵消风险"));

    config.auto_polarity_invert_right = true;
    let fixed = match mono_sum_left_right_diff_listen(&config, &frames) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外校验错误: {err}");
            return;
        }
    };
    assert!((fixed.metrics.phase_correlation - 1.0).abs() < 1.0e-6);
    assert_eq!(fixed.metrics.phase_health, PhaseCorrelationHealth::InPhase);
    assert!(fixed.metrics.cancellation_ratio_db.abs() < 1.0e-3);
}

#[test]
fn test_peak_ceiling_clip_count_triggered() {
    let mut config = MonoSumChannelConfig::default_for_channel("bass");
    config.listen_mode = MonoSumListenMode::MonoSumLeftPlusRight;
    config.compensation_law = LevelCompensationLaw::UnityZeroDb;
    config.peak_ceiling_dbfs = -6.0;

    let frames = vec![StereoFrame::new(0.8, 0.8), StereoFrame::new(0.1, 0.1)];
    let report = match mono_sum_left_right_diff_listen(&config, &frames) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外校验错误: {err}");
            return;
        }
    };
    assert!(report.metrics.peak_ceiling_exceeded);
    assert_eq!(report.metrics.clip_sample_count, 2);
    assert!(report.warnings.iter().any(|w| w.contains("越界采样")));
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let bad_id = MonoSumChannelConfig::default_for_channel("bad id");
    let err = bad_id.validate().err();
    assert!(matches!(
        err,
        Some(MonoSumValidationError::InvalidChannelId(_))
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("通道标识非法"));
    }

    let mut bad_gain = MonoSumChannelConfig::default_for_channel("ok");
    bad_gain.compensation_law = LevelCompensationLaw::CustomDb { gain_db: 12.0 };
    let err = bad_gain.validate().err();
    assert!(matches!(
        err,
        Some(MonoSumValidationError::GainOutOfRange { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("电平补偿增益"));
    }

    let mut bad_order = MonoSumChannelConfig::default_for_channel("ok");
    bad_order.phase_warn_threshold = -0.5;
    bad_order.phase_critical_threshold = -0.2;
    let err = bad_order.validate().err();
    assert!(matches!(
        err,
        Some(MonoSumValidationError::InvalidThresholdOrder { .. })
    ));

    let mismatch = StereoFrame::from_slices(&[0.1, 0.2], &[0.1]);
    assert!(matches!(
        mismatch,
        Err(MonoSumValidationError::MismatchedChannelLength {
            left_len: 2,
            right_len: 1
        })
    ));

    let ok_cfg = MonoSumChannelConfig::default_for_channel("ok");
    let non_finite = mono_sum_left_right_diff_listen(&ok_cfg, &[StereoFrame::new(f64::NAN, 0.0)]);
    assert!(matches!(
        non_finite,
        Err(MonoSumValidationError::NonFiniteSample { .. })
    ));

    let empty = mono_sum_left_right_diff_listen(&ok_cfg, &[]);
    assert!(matches!(
        empty,
        Err(MonoSumValidationError::EmptyFrameBuffer { .. })
    ));
}

#[test]
fn test_matrix_registration_solo_and_phase_audit() {
    let mut matrix = MonoSumListenMatrixSpec::new(2);
    let ch_a = MonoSumChannelConfig::default_for_channel("ch_a");
    let ch_b = MonoSumChannelConfig::default_for_channel("ch_b");
    let ch_c = MonoSumChannelConfig::default_for_channel("ch_c");

    assert!(matrix.register_channel(ch_a.clone()).is_ok());
    assert!(matches!(
        matrix.register_channel(ch_a),
        Err(MonoSumValidationError::DuplicateChannelId(_))
    ));
    assert!(matrix.register_channel(ch_b).is_ok());
    assert!(matches!(
        matrix.register_channel(ch_c),
        Err(MonoSumValidationError::ExcessiveChannelCount { count: 3, limit: 2 })
    ));

    assert!(
        matrix
            .set_listen_mode("ch_b", MonoSumListenMode::MonoDiffLeftMinusRight)
            .is_ok()
    );
    assert!(matrix.set_polarity_invert_right("ch_b", true).is_ok());

    let mut buffers = BTreeMap::new();
    buffers.insert(
        "ch_a".to_owned(),
        build_wave(240, 0.5, 0.5, std::f64::consts::PI),
    );
    buffers.insert(
        "ch_b".to_owned(),
        build_wave(240, 0.5, 0.5, std::f64::consts::PI),
    );

    let reports = match matrix.evaluate_all(&buffers) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "矩阵评估失败: {err}");
            return;
        }
    };
    let risky = matrix.audit_phase_risks(&reports);
    assert!(risky.contains("ch_a"));
    assert!(!risky.contains("ch_b"));

    assert!(matrix.set_solo_channel(Some("ch_b")).is_ok());
    let solo_reports = match matrix.evaluate_all(&buffers) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "独奏评估失败: {err}");
            return;
        }
    };
    assert_eq!(solo_reports.len(), 1);
    assert!(solo_reports.contains_key("ch_b"));

    let tags = matrix.summary_tags();
    assert!(tags.contains("差值监听(L-R)"));
    assert!(tags.contains("单声道求和(L+R)"));

    let step_count = matrix
        .get_channel("ch_a")
        .map(MonoSumChannelConfig::transition_gain_step_count);
    assert_eq!(step_count, Some(480));
}

#[test]
fn test_recommended_compensation_law_branches() {
    assert_eq!(
        recommended_compensation_law(MonoSumListenMode::StereoPassThrough, 1.0),
        LevelCompensationLaw::UnityZeroDb
    );
    assert_eq!(
        recommended_compensation_law(MonoSumListenMode::MonoSumLeftPlusRight, 0.9),
        LevelCompensationLaw::VoltageSumMinus6Db
    );
    assert_eq!(
        recommended_compensation_law(MonoSumListenMode::MonoDiffLeftMinusRight, 0.2),
        LevelCompensationLaw::EqualPowerMinus3Db
    );
}
