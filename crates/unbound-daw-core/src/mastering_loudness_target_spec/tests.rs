use super::*;

#[test]
fn default_matrix_contains_all_seven_platforms() {
    let matrix = LoudnessTargetMatrix::default_matrix();
    assert_eq!(matrix.schema_version, LOUDNESS_TARGET_SPEC_SCHEMA_VERSION);
    assert_eq!(matrix.targets.len(), 7);
    assert!(matrix.validate().is_ok());

    for platform in MasteringTargetPlatform::ALL {
        let target = matrix.get(platform);
        assert!(target.is_some());
        if let Some(t) = target {
            assert_eq!(t.platform, platform);
            assert!(t.validate().is_ok());
            assert!(!platform.id().is_empty());
            assert!(!platform.display_name_zh().is_empty());
            assert_eq!(
                MasteringTargetPlatform::parse_id(platform.id()),
                Ok(platform)
            );
        }
    }
}

#[test]
fn default_platform_targets_match_spec_baselines() {
    let matrix = LoudnessTargetMatrix::default_matrix();
    let check = |p: MasteringTargetPlatform, lufs: f64, tp: f64, norm: bool| {
        if let Some(t) = matrix.get(p) {
            assert_eq!(t.target_lufs, lufs);
            assert_eq!(t.max_true_peak_dbtp, tp);
            assert_eq!(t.normalization_enabled, norm);
        } else {
            assert!(false);
        }
    };

    check(MasteringTargetPlatform::Spotify, -14.0, -1.0, true);
    check(MasteringTargetPlatform::AppleMusic, -16.0, -1.0, true);
    check(MasteringTargetPlatform::YouTube, -14.0, -1.0, true);
    check(MasteringTargetPlatform::EbuR128, -23.0, -1.0, true);
    check(MasteringTargetPlatform::AtscA85, -24.0, -2.0, true);
    check(MasteringTargetPlatform::Vinyl, -14.0, -1.0, false);
    check(MasteringTargetPlatform::Cd, -9.0, -0.3, false);
}

#[test]
fn evaluate_streaming_pass_and_broadcast_fail() {
    let matrix = LoudnessTargetMatrix::default_matrix();
    let measurement = MasterLoudnessMeasurement {
        track_name: "夜航船".to_string(),
        integrated_lufs: -14.2,
        true_peak_dbtp: -1.2,
        loudness_range_lu: 8.5,
        short_term_max_lufs: Some(-10.5),
    };

    let report_res = matrix.evaluate(&measurement);
    assert!(report_res.is_ok());
    if let Ok(report) = report_res {
        assert_eq!(report.evaluations.len(), 7);
        assert_eq!(report.pass_count + report.warn_count + report.fail_count, 7);
        assert_eq!(report.overall_grade, ComplianceGrade::Fail);
        assert!(report.verify_fingerprint());
        assert!(report.summary_zh.contains("夜航船"));

        let spotify = matrix.evaluate_platform(MasteringTargetPlatform::Spotify, &measurement);
        assert!(spotify.is_ok());
        if let Ok(ev) = spotify {
            assert_eq!(ev.overall_grade, ComplianceGrade::Pass);
            assert_eq!(ev.loudness_grade, ComplianceGrade::Pass);
            assert_eq!(ev.true_peak_grade, ComplianceGrade::Pass);
            assert_eq!(ev.lra_grade, ComplianceGrade::Pass);
            assert!((ev.estimated_gain_adjust_db - 0.2).abs() < 1e-6);
        }

        let ebu = matrix.evaluate_platform(MasteringTargetPlatform::EbuR128, &measurement);
        assert!(ebu.is_ok());
        if let Ok(ev) = ebu {
            assert_eq!(ev.overall_grade, ComplianceGrade::Fail);
            assert_eq!(ev.loudness_grade, ComplianceGrade::Fail);
            assert_eq!(ev.true_peak_grade, ComplianceGrade::Pass);
            assert!((ev.estimated_gain_adjust_db - (-8.8)).abs() < 1e-6);
        }
    }
}

#[test]
fn evaluate_true_peak_warn_and_fail_bands() {
    let matrix = LoudnessTargetMatrix::default_matrix();
    let warn_m = MasterLoudnessMeasurement {
        track_name: "峰值预警测试".to_string(),
        integrated_lufs: -14.0,
        true_peak_dbtp: -0.7,
        loudness_range_lu: 8.0,
        short_term_max_lufs: None,
    };
    if let Ok(ev) = matrix.evaluate_platform(MasteringTargetPlatform::Spotify, &warn_m) {
        assert_eq!(ev.true_peak_grade, ComplianceGrade::Warn);
        assert_eq!(ev.overall_grade, ComplianceGrade::Warn);
        assert!(ev.true_peak_headroom_db < 0.0);
        assert!(ev.advice_zh.contains("真峰值超出上限"));
    } else {
        assert!(false);
    }

    let fail_m = MasterLoudnessMeasurement {
        track_name: "峰值超限测试".to_string(),
        integrated_lufs: -14.0,
        true_peak_dbtp: -0.1,
        loudness_range_lu: 8.0,
        short_term_max_lufs: None,
    };
    if let Ok(ev) = matrix.evaluate_platform(MasteringTargetPlatform::Spotify, &fail_m) {
        assert_eq!(ev.true_peak_grade, ComplianceGrade::Fail);
        assert_eq!(ev.overall_grade, ComplianceGrade::Fail);
    } else {
        assert!(false);
    }
}

#[test]
fn evaluate_lra_out_of_recommended_range_warns() {
    let matrix = LoudnessTargetMatrix::default_matrix();
    let low_lra = MasterLoudnessMeasurement {
        track_name: "过度压缩".to_string(),
        integrated_lufs: -14.0,
        true_peak_dbtp: -1.5,
        loudness_range_lu: 2.0,
        short_term_max_lufs: None,
    };
    if let Ok(ev) = matrix.evaluate_platform(MasteringTargetPlatform::Vinyl, &low_lra) {
        assert_eq!(ev.lra_grade, ComplianceGrade::Warn);
        assert_eq!(ev.overall_grade, ComplianceGrade::Warn);
        assert!(ev.lra_deviation_lu < 0.0);
        assert_eq!(ev.estimated_gain_adjust_db, 0.0);
        assert!(ev.advice_zh.contains("低于建议下限"));
    } else {
        assert!(false);
    }

    let high_lra = MasterLoudnessMeasurement {
        track_name: "动态过宽".to_string(),
        integrated_lufs: -9.0,
        true_peak_dbtp: -0.5,
        loudness_range_lu: 16.0,
        short_term_max_lufs: None,
    };
    if let Ok(ev) = matrix.evaluate_platform(MasteringTargetPlatform::Cd, &high_lra) {
        assert_eq!(ev.lra_grade, ComplianceGrade::Warn);
        assert!(ev.lra_deviation_lu > 0.0);
        assert!(ev.advice_zh.contains("高于建议上限"));
    } else {
        assert!(false);
    }
}

#[test]
fn matrix_and_report_json_roundtrip_preserve_state_and_fingerprint() {
    let matrix = LoudnessTargetMatrix::default_matrix();
    let matrix_json = matrix.to_json();
    let parsed_matrix = LoudnessTargetMatrix::from_json(&matrix_json);
    assert_eq!(parsed_matrix, Ok(matrix.clone()));

    let measurement = MasterLoudnessMeasurement {
        track_name: "雾中\"灯塔\" \\ Vol.1".to_string(),
        integrated_lufs: -16.0,
        true_peak_dbtp: -1.5,
        loudness_range_lu: 9.2,
        short_term_max_lufs: Some(-11.0),
    };
    let report = matrix.evaluate(&measurement);
    assert!(report.is_ok());
    if let Ok(report) = report {
        let json = report.to_json();
        let parsed = LoudnessMatrixReport::from_json(&json);
        assert!(parsed.is_ok());
        if let Ok(mut parsed) = parsed {
            assert_eq!(parsed, report);
            assert!(parsed.verify_fingerprint());
            parsed.track_name = "被篡改的标题".to_string();
            assert!(!parsed.verify_fingerprint());
        }
    }
}

#[test]
fn validation_errors_use_simplified_chinese_messages() {
    let empty_name = MasterLoudnessMeasurement {
        track_name: "   ".to_string(),
        integrated_lufs: -14.0,
        true_peak_dbtp: -1.0,
        loudness_range_lu: 8.0,
        short_term_max_lufs: None,
    };
    if let Err(err) = empty_name.validate() {
        assert!(err.to_string().contains("不能为空"));
    } else {
        assert!(false);
    }

    let nan_metric = MasterLoudnessMeasurement {
        track_name: "异常".to_string(),
        integrated_lufs: f64::NAN,
        true_peak_dbtp: -1.0,
        loudness_range_lu: 8.0,
        short_term_max_lufs: None,
    };
    if let Err(err) = nan_metric.validate() {
        assert!(err.to_string().contains("有限数值"));
    } else {
        assert!(false);
    }

    let out_of_range = MasterLoudnessMeasurement {
        track_name: "超界".to_string(),
        integrated_lufs: 3.0,
        true_peak_dbtp: -1.0,
        loudness_range_lu: 8.0,
        short_term_max_lufs: None,
    };
    if let Err(err) = out_of_range.validate() {
        assert!(err.to_string().contains("超出允许范围"));
    } else {
        assert!(false);
    }

    let dup = vec![
        PlatformLoudnessTarget::default_for(MasteringTargetPlatform::Spotify),
        PlatformLoudnessTarget::default_for(MasteringTargetPlatform::Spotify),
    ];
    if let Err(err) = LoudnessTargetMatrix::from_targets(dup) {
        assert!(err.to_string().contains("重复"));
    } else {
        assert!(false);
    }

    if let Err(err) = LoudnessTargetMatrix::from_targets(Vec::new()) {
        assert!(err.to_string().contains("不能为空"));
    } else {
        assert!(false);
    }

    let mut bad_lra = PlatformLoudnessTarget::default_for(MasteringTargetPlatform::EbuR128);
    bad_lra.recommended_lra_min_lu = 15.0;
    bad_lra.recommended_lra_max_lu = 6.0;
    if let Err(err) = bad_lra.validate() {
        assert!(err.to_string().contains("动态范围（LRA）建议区间无效"));
    } else {
        assert!(false);
    }

    let mut bad_tol = PlatformLoudnessTarget::default_for(MasteringTargetPlatform::Spotify);
    bad_tol.lufs_tolerance_lu = 3.0;
    bad_tol.lufs_warn_tolerance_lu = 1.0;
    if let Err(err) = bad_tol.validate() {
        assert!(err.to_string().contains("顺序无效"));
    } else {
        assert!(false);
    }

    if let Err(err) = MasteringTargetPlatform::parse_id("unknown_stream") {
        assert!(err.to_string().contains("未知的母带目标平台标识"));
    } else {
        assert!(false);
    }

    if let Err(err) = ComplianceGrade::parse_id("maybe") {
        assert!(err.to_string().contains("未知的合规分级标识"));
    } else {
        assert!(false);
    }

    if let Err(err) = LoudnessTargetMatrix::from_json("{bad json") {
        assert!(err.to_string().contains("JSON 语法错误"));
    } else {
        assert!(false);
    }

    if let Err(err) = LoudnessTargetMatrix::from_json("{\"schema_version\":99,\"targets\":[]}") {
        assert!(err.to_string().contains("不支持的母带响度规范版本号"));
    } else {
        assert!(false);
    }
}

#[test]
fn compliance_grade_merge_and_parse_work() {
    assert_eq!(
        ComplianceGrade::Pass.merge(ComplianceGrade::Pass),
        ComplianceGrade::Pass
    );
    assert_eq!(
        ComplianceGrade::Pass.merge(ComplianceGrade::Warn),
        ComplianceGrade::Warn
    );
    assert_eq!(
        ComplianceGrade::Warn.merge(ComplianceGrade::Fail),
        ComplianceGrade::Fail
    );
    assert_eq!(
        ComplianceGrade::parse_id("warning"),
        Ok(ComplianceGrade::Warn)
    );
    assert_eq!(
        ComplianceGrade::parse_id("reject"),
        Ok(ComplianceGrade::Fail)
    );
}
