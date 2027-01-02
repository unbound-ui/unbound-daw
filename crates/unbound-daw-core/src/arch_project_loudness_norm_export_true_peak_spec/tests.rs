use super::*;

fn sample_measurement(lufs: f64, tp: f64, lra: f64) -> LoudnessMeasurement {
    LoudnessMeasurement {
        integrated_lufs: lufs,
        short_term_max_lufs: lufs + 2.5,
        momentary_max_lufs: lufs + 4.0,
        loudness_range_lu: lra,
        true_peak_dbtp: tp,
        sample_peak_dbfs: tp - 0.3,
        sample_rate_hz: 48_000,
        channel_layout: ChannelLayout::Stereo,
        duration_ms: 180_000,
    }
}

#[test]
fn standard_defaults_match_delivery_targets() {
    let spotify =
        ExportLoudnessSpec::from_standard("spotify_main", ExportTargetStandard::StreamingSpotify);
    assert!((spotify.target_lufs - (-14.0)).abs() < 1e-6);
    assert!((spotify.true_peak_ceiling_dbtp - (-1.0)).abs() < 1e-6);
    assert_eq!(spotify.oversample.factor(), 4);

    let atsc = ExportLoudnessSpec::from_standard("tv_atsc", ExportTargetStandard::BroadcastAtscA85);
    assert!((atsc.target_lufs - (-24.0)).abs() < 1e-6);
    assert!((atsc.true_peak_ceiling_dbtp - (-2.0)).abs() < 1e-6);
    assert_eq!(ChannelLayout::Surround51.channel_count(), 6);
}

#[test]
fn validation_rejects_bad_spec_and_measurement() {
    let mut bad_spec =
        ExportLoudnessSpec::from_standard("   ", ExportTargetStandard::StreamingYouTube);
    assert!(matches!(
        bad_spec.validate(),
        Err(LoudnessSpecError::EmptyProfileId)
    ));

    bad_spec.profile_id = "yt".to_string();
    bad_spec.output_bit_depth = 20;
    assert!(matches!(
        bad_spec.validate(),
        Err(LoudnessSpecError::InvalidBitDepth(20))
    ));

    bad_spec.output_bit_depth = 24;
    assert!(matches!(
        bad_spec.with_tag(" ", "v"),
        Err(LoudnessSpecError::InvalidTagKey)
    ));

    let mut bad_m = sample_measurement(-16.0, -1.2, 8.0);
    bad_m.sample_rate_hz = 1_000;
    assert!(matches!(
        bad_m.validate(),
        Err(LoudnessSpecError::InvalidSampleRate(1_000))
    ));

    let bad_err = LoudnessSpecError::EmptyProfileId;
    assert!(bad_err.to_string().contains("不能为空"));
}

#[test]
fn two_pass_plan_engages_limiter_on_overshoot() {
    let spec = ExportLoudnessSpec::from_standard("sp", ExportTargetStandard::StreamingSpotify);
    let m = sample_measurement(-18.0, -2.0, 9.0);
    let plan = match plan_normalization(&spec, &m) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "规划失败：{err}");
            return;
        }
    };
    assert!((plan.desired_gain_db - 4.0).abs() < 1e-6);
    assert!(plan.limiter_engaged);
    assert!((plan.required_limiter_gr_db - 3.0).abs() < 1e-6);
    assert!((plan.estimated_post_limiter_tp_dbtp - (-1.0)).abs() < 1e-6);
    assert!(plan.dither_active);
    assert!(plan.warnings.is_empty());
}

#[test]
fn single_pass_caps_gain_at_ceiling_headroom() {
    let mut spec =
        ExportLoudnessSpec::from_standard("apple", ExportTargetStandard::StreamingAppleMusic);
    spec.strategy = NormalizationStrategy::SinglePassGainOnly;
    let m = sample_measurement(-20.0, -2.5, 8.0);
    let plan = match plan_normalization(&spec, &m) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "规划失败：{err}");
            return;
        }
    };
    assert!((plan.desired_gain_db - 4.0).abs() < 1e-6);
    assert!((plan.applied_gain_db - 1.5).abs() < 1e-6);
    assert!(!plan.limiter_engaged);
    assert!(!plan.warnings.is_empty());
}

#[test]
fn bypass_plan_applies_zero_gain() {
    let mut spec = ExportLoudnessSpec::from_standard("bp", ExportTargetStandard::BroadcastEbuR128);
    spec.strategy = NormalizationStrategy::Bypass;
    spec.output_bit_depth = 32;
    let m = sample_measurement(-18.0, -3.0, 10.0);
    let plan = match plan_normalization(&spec, &m) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "规划失败：{err}");
            return;
        }
    };
    assert!((plan.applied_gain_db - 0.0).abs() < 1e-9);
    assert!((plan.linear_gain - 1.0).abs() < 1e-9);
    assert!(!plan.dither_active);
}

#[test]
fn verify_post_export_classifies_pass_warning_and_fail() {
    let spec = ExportLoudnessSpec::from_standard("pod", ExportTargetStandard::PodcastStereo);
    let ok_m = sample_measurement(-16.1, -1.2, 7.5);
    let ok_rep = match verify_post_export(&spec, &ok_m, 1.8) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "校验失败：{err}");
            return;
        }
    };
    assert_eq!(ok_rep.verdict, ComplianceVerdict::Pass);
    assert!(ok_rep.active_flags.is_empty());

    let warn_m = sample_measurement(-16.0, -1.1, 12.0);
    let warn_rep = match verify_post_export(&spec, &warn_m, 7.0) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "校验失败：{err}");
            return;
        }
    };
    assert_eq!(warn_rep.verdict, ComplianceVerdict::PassWithWarnings);
    assert!(warn_rep.active_flags.contains("LRA_ABOVE_LIMIT"));
    assert!(warn_rep.active_flags.contains("LIMITER_GR_EXCESSIVE"));

    let fail_m = sample_measurement(-12.0, -0.2, 7.0);
    let fail_rep = match verify_post_export(&spec, &fail_m, 2.0) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "校验失败：{err}");
            return;
        }
    };
    assert_eq!(fail_rep.verdict, ComplianceVerdict::Fail);
    assert!(fail_rep.active_flags.contains("LUFS_OUT_OF_TOLERANCE"));
    assert!(fail_rep.active_flags.contains("TRUE_PEAK_EXCEEDED"));
}

#[test]
fn batch_manifest_manages_specs_and_evaluates_all() {
    let mut manifest = BatchExportManifest::new();
    let sp = ExportLoudnessSpec::from_standard("spotify", ExportTargetStandard::StreamingSpotify);
    let ebu = ExportLoudnessSpec::from_standard("ebu", ExportTargetStandard::BroadcastEbuR128);
    assert!(manifest.register_spec(sp.clone()).is_ok());
    assert!(matches!(
        manifest.register_spec(sp),
        Err(LoudnessSpecError::DuplicateProfileId(_))
    ));
    assert!(manifest.register_spec(ebu).is_ok());
    assert_eq!(manifest.len(), 2);

    let m = sample_measurement(-17.0, -2.0, 9.0);
    let plans = match manifest.evaluate_all(&m) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "批量评估失败：{err}");
            return;
        }
    };
    assert_eq!(plans.len(), 2);
    assert!(manifest.remove_spec("spotify").is_ok());
    assert!(matches!(
        manifest.remove_spec("spotify"),
        Err(LoudnessSpecError::ProfileNotFound(_))
    ));
}

#[test]
fn db_linear_helpers_and_soft_ceiling_work() {
    assert!((linear_to_db(db_to_linear(-6.0)) - (-6.0)).abs() < 1e-6);
    assert!((linear_to_db(0.0) - (-120.0)).abs() < 1e-6);

    let input = [-0.9, -0.2, 0.0, 0.25, 0.95];
    let ceiling_db = -1.0;
    let ceiling_lin = db_to_linear(ceiling_db);
    let out = match apply_gain_and_soft_ceiling(&input, 6.0, ceiling_db) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "增益与限幅失败：{err}");
            return;
        }
    };
    assert_eq!(out.len(), input.len());
    for s in out {
        assert!(s.abs() <= ceiling_lin + 1e-9);
    }
    assert!(matches!(
        apply_gain_and_soft_ceiling(&[], 0.0, -1.0),
        Err(LoudnessSpecError::EmptyAudioBuffer)
    ));
}
