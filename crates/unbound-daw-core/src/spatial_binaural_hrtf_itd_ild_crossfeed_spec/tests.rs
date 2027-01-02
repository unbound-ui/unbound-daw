use std::collections::BTreeMap;

use super::{
    BinauralHrtfCrossfeedSpec, BinauralSpecError, BiquadCoeffs, BiquadFilterKind, CrossfeedConfig,
    CrossfeedPreset, DiagnosticSeverity, DiffuseFieldEqBandSpec, DiffuseFieldEqProfile,
    DiffuseFieldTargetCurve, SphericalHeadModel, VirtualSpeakerAngle, build_ear_delay_plan,
    compile_diffuse_field_eq, compute_brown_duda_ild, compute_crossfeed_matrix,
    compute_lagrange4_coeffs, compute_woodworth_itd, evaluate_binaural_monitoring_spec,
};

#[test]
fn woodworth_itd_symmetry_and_extreme_azimuth() {
    let head = SphericalHeadModel::default();
    let center = match compute_woodworth_itd(&head, 48_000, 0.0, 0.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(center.itd_seconds, 0.0);
    assert_eq!(center.left_ear.integer_delay_samples, 0);
    assert_eq!(center.right_ear.integer_delay_samples, 0);

    let right_90 = match compute_woodworth_itd(&head, 48_000, 90.0, 0.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let left_90 = match compute_woodworth_itd(&head, 48_000, -90.0, 0.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!((right_90.itd_milliseconds - 0.655_786).abs() < 0.002);
    assert!((right_90.itd_seconds + left_90.itd_seconds).abs() < 1.0e-12);
    assert!(right_90.left_ear.total_delay_samples > 31.0);
    assert_eq!(right_90.right_ear.total_delay_samples, 0.0);
    assert!(left_90.right_ear.total_delay_samples > 31.0);
    assert_eq!(left_90.left_ear.total_delay_samples, 0.0);

    let top = match compute_woodworth_itd(&head, 48_000, 90.0, 90.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(top.itd_seconds.abs() < 1.0e-12);
}

#[test]
fn lagrange4_fractional_delay_weights_unity_and_endpoints() {
    let at_zero = compute_lagrange4_coeffs(0.0);
    assert!((at_zero[2] - 1.0).abs() < 1.0e-12);
    let sum_zero: f64 = at_zero.iter().sum();
    assert!((sum_zero - 1.0).abs() < 1.0e-12);

    let at_half = compute_lagrange4_coeffs(0.5);
    let sum_half: f64 = at_half.iter().sum();
    assert!((sum_half - 1.0).abs() < 1.0e-12);

    let plan = build_ear_delay_plan(12.35);
    assert_eq!(plan.integer_delay_samples, 12);
    assert!((plan.fractional_delay_samples - 0.35).abs() < 1.0e-12);
    let sum_plan: f64 = plan.lagrange4_coeffs.iter().sum();
    assert!((sum_plan - 1.0).abs() < 1.0e-12);
}

#[test]
fn brown_duda_ild_directional_head_shadow_profile() {
    let head = SphericalHeadModel::default();
    let center = match compute_brown_duda_ild(&head, 48_000, 0.0, 0.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!((center.left_alpha - center.right_alpha).abs() < 1.0e-12);
    for &ild_db in center.band_ild_db.values() {
        assert!(ild_db.abs() < 1.0e-9);
    }

    let right_side = match compute_brown_duda_ild(&head, 48_000, 90.0, 0.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(right_side.right_alpha > 1.99);
    assert!(right_side.left_alpha <= 0.11);
    let ild_250 = match right_side.band_ild_db.get(&250) {
        Some(&val) => val,
        None => {
            assert!(false, "缺少 250 Hz 频段");
            return;
        }
    };
    let ild_4000 = match right_side.band_ild_db.get(&4_000) {
        Some(&val) => val,
        None => {
            assert!(false, "缺少 4000 Hz 频段");
            return;
        }
    };
    assert!(ild_4000 > ild_250);
    assert!(ild_4000 > 12.0);
}

#[test]
fn crossfeed_virtual_speaker_angles_and_lf_mono_compensation() {
    let head = SphericalHeadModel::default();
    let cfg_30 = CrossfeedConfig::from_preset(
        CrossfeedPreset::NaturalBauer,
        VirtualSpeakerAngle::StandardStereo30,
    );
    let (mat_30, comp_30) = match compute_crossfeed_matrix(&head, 48_000, &cfg_30, false) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(mat_30.active);
    assert!(!mat_30.auto_bypassed_by_hrtf);
    assert!((mat_30.cross_delay_seconds * 1000.0 - 0.261).abs() < 0.005);
    assert!(comp_30.enabled);
    assert!(comp_30.mono_dc_buildup_db > 3.5);
    assert!(comp_30.applied_shelf_gain_db < -3.5);
    assert!(comp_30.residual_mono_dc_error_db.abs() < 0.05);

    let cfg_45 = CrossfeedConfig::from_preset(
        CrossfeedPreset::StudioReference,
        VirtualSpeakerAngle::WideStage45,
    );
    let (mat_45, comp_45) = match compute_crossfeed_matrix(&head, 48_000, &cfg_45, false) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(mat_45.cross_delay_seconds > mat_30.cross_delay_seconds);
    assert!((mat_45.cross_delay_seconds * 1000.0 - 0.381).abs() < 0.005);
    assert!(comp_45.residual_mono_dc_error_db.abs() < 0.05);

    let cfg_custom = CrossfeedConfig::from_preset(
        CrossfeedPreset::SubtleMeier,
        VirtualSpeakerAngle::CustomDeg(35.0),
    );
    assert_eq!(cfg_custom.preset.label_zh(), "柔和自然串音（Meier 风格）");
    assert_eq!(
        cfg_custom.virtual_speaker_angle.label_zh(),
        "自定义虚拟音箱角度"
    );
    assert_eq!(
        VirtualSpeakerAngle::StandardStereo30.label_zh(),
        "标准正三角立体声 ±30°"
    );
    assert_eq!(
        VirtualSpeakerAngle::WideStage45.label_zh(),
        "宽声场监听 ±45°"
    );
    assert_eq!(CrossfeedPreset::Off.label_zh(), "关闭自然串音");
    assert_eq!(
        CrossfeedPreset::NaturalBauer.label_zh(),
        "标准双耳串音（Bauer 风格）"
    );
    assert_eq!(
        CrossfeedPreset::StudioReference.label_zh(),
        "控制室参考串音（近场监听）"
    );
}

#[test]
fn hrtf_active_auto_bypasses_crossfeed_interlock() {
    let spec = BinauralHrtfCrossfeedSpec::default();
    let eval = match evaluate_binaural_monitoring_spec(&spec, 30.0, 0.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(!eval.crossfeed.active);
    assert!(eval.crossfeed.auto_bypassed_by_hrtf);
    assert_eq!(eval.crossfeed.cross_gain_linear, 0.0);
    assert!(!eval.low_freq_compensation.enabled);
    assert!(eval
        .diagnostics
        .iter()
        .any(|d| d.code == "HRTF_CROSSFEED_INTERLOCK" && d.severity == DiagnosticSeverity::Info));

    let eval_repeat = match evaluate_binaural_monitoring_spec(&spec, 30.0, 0.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(
        eval.deterministic_fingerprint_fnv1a64,
        eval_repeat.deterministic_fingerprint_fnv1a64
    );
}

#[test]
fn diffuse_field_eq_profiles_and_preamp_headroom() {
    for curve in [
        DiffuseFieldTargetCurve::FlatReference,
        DiffuseFieldTargetCurve::DiffuseFieldIso11904,
        DiffuseFieldTargetCurve::FreeField,
        DiffuseFieldTargetCurve::HarmanOverEar2018,
    ] {
        let profile = DiffuseFieldEqProfile::for_target_curve(curve);
        let cascade = match compile_diffuse_field_eq(&profile, 48_000) {
            Ok(val) => val,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        };
        assert!(!curve.label_zh().is_empty());
        if curve == DiffuseFieldTargetCurve::FlatReference {
            assert!(cascade.stages.is_empty());
            assert_eq!(cascade.recommended_preamp_db, 0.0);
        } else {
            assert!(!cascade.active_band_ids.is_empty());
            assert!(cascade.recommended_preamp_db < 0.0);
        }
    }

    let mut custom_bands = BTreeMap::new();
    custom_bands.insert(
        1,
        DiffuseFieldEqBandSpec {
            kind: BiquadFilterKind::LowPass,
            freq_hz: 12_000.0,
            q: 0.707,
            gain_db: 0.0,
            enabled: true,
        },
    );
    custom_bands.insert(
        2,
        DiffuseFieldEqBandSpec {
            kind: BiquadFilterKind::HighPass,
            freq_hz: 30.0,
            q: 0.707,
            gain_db: 0.0,
            enabled: true,
        },
    );
    let custom_profile = DiffuseFieldEqProfile {
        target_curve: DiffuseFieldTargetCurve::FlatReference,
        bands: custom_bands,
    };
    let custom_cascade = match compile_diffuse_field_eq(&custom_profile, 48_000) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(custom_cascade.stages.len(), 2);
    let id_biquad = BiquadCoeffs::identity();
    assert!((id_biquad.magnitude_db_at_hz(1_000.0, 48_000)).abs() < 1.0e-12);
}

#[test]
fn warning_diagnostic_when_crossfeed_lf_compensation_disabled() {
    let mut spec = BinauralHrtfCrossfeedSpec::default();
    spec.binaural_hrtf_active = false;
    spec.crossfeed.enable_low_freq_compensation = false;
    let eval = match evaluate_binaural_monitoring_spec(&spec, 0.0, 0.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(eval.crossfeed.active);
    assert!(eval.diagnostics.iter().any(|d| {
        d.code == "CROSSFEED_LF_COMPENSATION_DISABLED" && d.severity == DiagnosticSeverity::Warning
    }));
}

#[test]
fn validation_errors_return_simplified_chinese_messages() {
    let head = SphericalHeadModel::default();
    let sample_rate_err = compute_woodworth_itd(&head, 8_000, 0.0, 0.0);
    assert!(matches!(
        sample_rate_err,
        Err(BinauralSpecError::InvalidSampleRate {
            sample_rate_hz: 8_000
        })
    ));
    if let Err(err) = sample_rate_err {
        assert!(err.to_string().contains("采样率"));
    }

    let nan_err = compute_woodworth_itd(&head, 48_000, f64::NAN, 0.0);
    assert!(matches!(
        nan_err,
        Err(BinauralSpecError::NonFiniteParameter { .. })
    ));

    let az_err = compute_brown_duda_ild(&head, 48_000, 200.0, 0.0);
    assert!(matches!(
        az_err,
        Err(BinauralSpecError::AzimuthOutOfRange { .. })
    ));

    let el_err = compute_brown_duda_ild(&head, 48_000, 0.0, 95.0);
    assert!(matches!(
        el_err,
        Err(BinauralSpecError::ElevationOutOfRange { .. })
    ));

    let mut bad_head = SphericalHeadModel::default();
    bad_head.head_radius_meters = 0.2;
    assert!(matches!(
        bad_head.validate(),
        Err(BinauralSpecError::HeadRadiusOutOfRange { .. })
    ));

    bad_head = SphericalHeadModel::default();
    bad_head.speed_of_sound_mps = 500.0;
    assert!(matches!(
        bad_head.validate(),
        Err(BinauralSpecError::SpeedOfSoundOutOfRange { .. })
    ));

    bad_head = SphericalHeadModel::default();
    bad_head.brown_duda_alpha_min = 0.9;
    assert!(matches!(
        bad_head.validate(),
        Err(BinauralSpecError::BrownDudaAlphaOutOfRange)
    ));

    bad_head = SphericalHeadModel::default();
    bad_head.brown_duda_theta_min_deg = 90.0;
    assert!(matches!(
        bad_head.validate(),
        Err(BinauralSpecError::BrownDudaThetaMinOutOfRange)
    ));

    let mut bad_cfg = CrossfeedConfig::from_preset(
        CrossfeedPreset::NaturalBauer,
        VirtualSpeakerAngle::CustomDeg(80.0),
    );
    assert!(matches!(
        bad_cfg.validate(),
        Err(BinauralSpecError::VirtualSpeakerAngleOutOfRange)
    ));

    bad_cfg.virtual_speaker_angle = VirtualSpeakerAngle::StandardStereo30;
    bad_cfg.lowpass_cutoff_hz = 50.0;
    assert!(matches!(
        bad_cfg.validate(),
        Err(BinauralSpecError::CrossfeedCutoffOutOfRange)
    ));

    bad_cfg.lowpass_cutoff_hz = 700.0;
    bad_cfg.cross_attenuation_db = 0.5;
    assert!(matches!(
        bad_cfg.validate(),
        Err(BinauralSpecError::CrossfeedAttenuationOutOfRange)
    ));

    let mut too_many = BTreeMap::new();
    for id in 1..=17_u32 {
        too_many.insert(
            id,
            DiffuseFieldEqBandSpec {
                kind: BiquadFilterKind::Peaking,
                freq_hz: 1_000.0,
                q: 1.0,
                gain_db: 0.0,
                enabled: true,
            },
        );
    }
    let eq_many = DiffuseFieldEqProfile {
        target_curve: DiffuseFieldTargetCurve::FlatReference,
        bands: too_many,
    };
    assert!(matches!(
        eq_many.validate(48_000),
        Err(BinauralSpecError::TooManyEqBands {
            count: 17,
            max_allowed: 16
        })
    ));

    let mut bad_eq = BTreeMap::new();
    bad_eq.insert(
        1,
        DiffuseFieldEqBandSpec {
            kind: BiquadFilterKind::Peaking,
            freq_hz: 24_000.0,
            q: 1.0,
            gain_db: 0.0,
            enabled: true,
        },
    );
    let eq_nyq = DiffuseFieldEqProfile {
        target_curve: DiffuseFieldTargetCurve::FlatReference,
        bands: bad_eq,
    };
    assert!(matches!(
        eq_nyq.validate(48_000),
        Err(BinauralSpecError::EqFrequencyAboveNyquist { band_id: 1 })
    ));

    let mut bad_q = BTreeMap::new();
    bad_q.insert(
        2,
        DiffuseFieldEqBandSpec {
            kind: BiquadFilterKind::Peaking,
            freq_hz: 1_000.0,
            q: 50.0,
            gain_db: 0.0,
            enabled: true,
        },
    );
    let eq_q = DiffuseFieldEqProfile {
        target_curve: DiffuseFieldTargetCurve::FlatReference,
        bands: bad_q,
    };
    assert!(matches!(
        eq_q.validate(48_000),
        Err(BinauralSpecError::EqQOutOfRange { band_id: 2 })
    ));

    let mut bad_gain = BTreeMap::new();
    bad_gain.insert(
        3,
        DiffuseFieldEqBandSpec {
            kind: BiquadFilterKind::Peaking,
            freq_hz: 1_000.0,
            q: 1.0,
            gain_db: 30.0,
            enabled: true,
        },
    );
    let eq_gain = DiffuseFieldEqProfile {
        target_curve: DiffuseFieldTargetCurve::FlatReference,
        bands: bad_gain,
    };
    assert!(matches!(
        eq_gain.validate(48_000),
        Err(BinauralSpecError::EqGainOutOfRange { band_id: 3 })
    ));

    for err in [
        BinauralSpecError::InvalidSampleRate {
            sample_rate_hz: 8_000,
        },
        BinauralSpecError::NonFiniteParameter {
            field_zh: "测试字段",
        },
        BinauralSpecError::HeadRadiusOutOfRange { radius_meters: 200 },
        BinauralSpecError::SpeedOfSoundOutOfRange { speed_mps: 5000 },
        BinauralSpecError::AzimuthOutOfRange {
            azimuth_millideg: 200_000,
        },
        BinauralSpecError::ElevationOutOfRange {
            elevation_millideg: 95_000,
        },
        BinauralSpecError::BrownDudaAlphaOutOfRange,
        BinauralSpecError::BrownDudaThetaMinOutOfRange,
        BinauralSpecError::VirtualSpeakerAngleOutOfRange,
        BinauralSpecError::CrossfeedCutoffOutOfRange,
        BinauralSpecError::CrossfeedAttenuationOutOfRange,
        BinauralSpecError::TooManyEqBands {
            count: 17,
            max_allowed: 16,
        },
        BinauralSpecError::EqFrequencyAboveNyquist { band_id: 1 },
        BinauralSpecError::EqQOutOfRange { band_id: 2 },
        BinauralSpecError::EqGainOutOfRange { band_id: 3 },
    ] {
        assert!(!err.message_zh().is_empty());
    }
}
