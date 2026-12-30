use crate::hearing_audiogram_profile_model::{
    AUDIOGRAM_BAND_COUNT, AUDIOGRAM_BAND_FREQS_HZ, AUDIOGRAM_EXTRA_FIELD_KEY,
    AUDIOGRAM_SCHEMA_VERSION, AudiogramModelError, EarAudiogramCurve, FittingFormula,
    HearingAudiogramProfile, HearingLossGrade, HearingProfileLibrary, ListeningPreviewMode,
    MAX_HEARING_PROFILES, SpeechIntelligibilitySpec, TinnitusNotchSpec,
    evaluate_speech_intelligibility, solve_bilateral_wdrc_prescription,
};

fn sample_curve(thresholds: [f32; AUDIOGRAM_BAND_COUNT], ucl: f32) -> EarAudiogramCurve {
    EarAudiogramCurve {
        thresholds_db_hl: thresholds,
        uncomfortable_level_db_spl: ucl,
    }
}

fn sample_profile(id: &str, name_zh: &str, formula: FittingFormula) -> HearingAudiogramProfile {
    HearingAudiogramProfile {
        profile_id: id.to_string(),
        display_name_zh: name_zh.to_string(),
        left_ear: sample_curve([15.0, 20.0, 30.0, 40.0, 50.0, 60.0, 65.0, 65.0], 102.0),
        right_ear: sample_curve([10.0, 15.0, 25.0, 35.0, 45.0, 55.0, 60.0, 60.0], 104.0),
        formula,
        tinnitus_notch: TinnitusNotchSpec {
            enabled: false,
            center_hz: 4000.0,
            q_factor: 4.0,
            depth_db: 0.0,
        },
        consonant_boost_db: 3.0,
    }
}

fn default_spec() -> SpeechIntelligibilitySpec {
    SpeechIntelligibilitySpec {
        min_dialogue_to_background_db: 12.0,
        target_ad_ducking_db: -12.0,
        min_estimated_sti: 0.60,
    }
}

#[test]
fn constants_match_contract() {
    assert_eq!(AUDIOGRAM_SCHEMA_VERSION, 1);
    assert_eq!(
        AUDIOGRAM_EXTRA_FIELD_KEY,
        "hearing_audiogram_profile_model_v1"
    );
    assert_eq!(
        AUDIOGRAM_BAND_FREQS_HZ,
        [125, 250, 500, 1000, 2000, 4000, 6000, 8000]
    );
    assert_eq!(MAX_HEARING_PROFILES, 32);
}

#[test]
fn factory_presets_contain_five_valid_chinese_profiles() -> Result<(), AudiogramModelError> {
    let lib = HearingProfileLibrary::with_factory_presets();
    assert!(lib.profiles.len() >= 5);
    assert!(lib.profiles.contains_key("normal_reference"));
    assert!(lib.profiles.contains_key("mild_presbycusis"));
    assert!(lib.profiles.contains_key("moderate_sensorineural"));
    assert!(lib.profiles.contains_key("asymmetric_unilateral"));
    assert!(lib.profiles.contains_key("tinnitus_notch_protect"));

    for profile in lib.profiles.values() {
        assert!(!profile.display_name_zh.is_empty());
        assert!(profile.display_name_zh.chars().any(|c| c > '\u{4e00}'));
        profile.left_ear.validate()?;
        profile.right_ear.validate()?;
        let rx = solve_bilateral_wdrc_prescription(profile)?;
        for band in rx.left_bands.iter().chain(rx.right_bands.iter()) {
            assert!(band.compression_ratio >= 1.0 && band.compression_ratio <= 8.0);
        }
    }
    Ok(())
}

#[test]
fn pta4_average_matches_expected_precision() {
    let curve = sample_curve([0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 70.0, 80.0], 105.0);
    let pta4 = curve.pta4_db_hl();
    assert!((pta4 - 35.0).abs() <= 1e-4);
    assert_eq!(curve.who_grade(), HearingLossGrade::Moderate);
}

#[test]
fn who_grade_boundaries_are_exact() {
    assert_eq!(
        sample_curve([19.9; AUDIOGRAM_BAND_COUNT], 105.0).who_grade(),
        HearingLossGrade::Normal
    );
    assert_eq!(
        sample_curve([20.0; AUDIOGRAM_BAND_COUNT], 105.0).who_grade(),
        HearingLossGrade::Mild
    );
    assert_eq!(
        sample_curve([34.9; AUDIOGRAM_BAND_COUNT], 105.0).who_grade(),
        HearingLossGrade::Mild
    );
    assert_eq!(
        sample_curve([35.0; AUDIOGRAM_BAND_COUNT], 105.0).who_grade(),
        HearingLossGrade::Moderate
    );
    assert_eq!(
        sample_curve([50.0; AUDIOGRAM_BAND_COUNT], 105.0).who_grade(),
        HearingLossGrade::ModeratelySevere
    );
    assert_eq!(
        sample_curve([65.0; AUDIOGRAM_BAND_COUNT], 105.0).who_grade(),
        HearingLossGrade::Severe
    );
    assert_eq!(
        sample_curve([80.0; AUDIOGRAM_BAND_COUNT], 105.0).who_grade(),
        HearingLossGrade::Profound
    );
}

#[test]
fn wdrc_prescription_all_four_formulas_bounded_and_finite() -> Result<(), AudiogramModelError> {
    let formulas = [
        FittingFormula::NalNl2Approx,
        FittingFormula::DslV5Approx,
        FittingFormula::HalfGainRule,
        FittingFormula::FlatMonitorSimulation,
    ];
    for formula in formulas {
        let profile = sample_profile("custom", "测试档案", formula);
        let rx = solve_bilateral_wdrc_prescription(&profile)?;
        assert!((rx.left_pta4_db_hl - 45.0).abs() <= 1e-4);
        assert!((rx.right_pta4_db_hl - 40.0).abs() <= 1e-4);
        for (idx, band) in rx.left_bands.iter().enumerate() {
            assert_eq!(band.center_hz, AUDIOGRAM_BAND_FREQS_HZ[idx]);
            assert!(band.soft_gain_db.is_finite());
            assert!(band.medium_gain_db.is_finite());
            assert!(band.loud_gain_db.is_finite());
            assert!(band.kneepoint_dbfs.is_finite());
            assert!(band.compression_ratio >= 1.0 && band.compression_ratio <= 8.0);
        }
        if formula == FittingFormula::FlatMonitorSimulation {
            for band in rx.left_bands {
                assert_eq!(band.medium_gain_db, 0.0);
                assert_eq!(band.compression_ratio, 1.0);
            }
        }
    }
    Ok(())
}

#[test]
fn wdrc_tinnitus_notch_reduces_gain_at_center_frequency() -> Result<(), AudiogramModelError> {
    let mut profile = sample_profile("notch", "耳鸣测试", FittingFormula::NalNl2Approx);
    let baseline = solve_bilateral_wdrc_prescription(&profile)?;
    profile.tinnitus_notch = TinnitusNotchSpec {
        enabled: true,
        center_hz: 4000.0,
        q_factor: 6.0,
        depth_db: 12.0,
    };
    let notched = solve_bilateral_wdrc_prescription(&profile)?;
    assert!(notched.left_bands[5].medium_gain_db < baseline.left_bands[5].medium_gain_db - 10.0);
    assert!(
        (notched.left_bands[0].medium_gain_db - baseline.left_bands[0].medium_gain_db).abs()
            <= 1e-3
    );
    Ok(())
}

#[test]
fn intelligibility_evaluation_compliant_case() -> Result<(), AudiogramModelError> {
    let eval = evaluate_speech_intelligibility(-16.0, -28.0, default_spec())?;
    assert!((eval.dialogue_snr_db - 12.0).abs() <= 1e-4);
    assert!(eval.estimated_sti >= 0.60 && eval.estimated_sti <= 1.0);
    assert!(eval.snr_compliant);
    assert!(eval.sti_compliant);
    Ok(())
}

#[test]
fn intelligibility_evaluation_non_compliant_cases() -> Result<(), AudiogramModelError> {
    let low_snr = evaluate_speech_intelligibility(-18.0, -21.0, default_spec())?;
    assert!((low_snr.dialogue_snr_db - 3.0).abs() <= 1e-4);
    assert!(!low_snr.snr_compliant);
    assert!(low_snr.sti_compliant);

    let both_fail = evaluate_speech_intelligibility(-20.0, -20.0, default_spec())?;
    assert!(!both_fail.snr_compliant);
    assert!(!both_fail.sti_compliant);
    Ok(())
}

#[test]
fn canonical_json_roundtrip_and_fnv1a_determinism() -> Result<(), AudiogramModelError> {
    let mut lib = HearingProfileLibrary::with_factory_presets();
    lib.preview_mode = ListeningPreviewMode::SimulateThenCompensate;
    lib.set_active_profile("moderate_sensorineural")?;

    let json_a = lib.to_canonical_json()?;
    let digest_a = lib.fnv1a_64_digest()?;
    let decoded = HearingProfileLibrary::from_canonical_json(&json_a)?;
    let json_b = decoded.to_canonical_json()?;
    let digest_b = decoded.fnv1a_64_digest()?;

    assert_eq!(lib, decoded);
    assert_eq!(json_a, json_b);
    assert_eq!(digest_a, digest_b);
    assert_ne!(digest_a, 0);
    Ok(())
}

#[test]
fn reject_unsupported_schema_version_in_json() -> Result<(), AudiogramModelError> {
    let mut lib = HearingProfileLibrary::with_factory_presets();
    lib.schema_version = 99;
    let err = lib.to_canonical_json();
    assert_eq!(
        err,
        Err(AudiogramModelError::UnsupportedSchemaVersion {
            expected: 1,
            actual: 99,
        })
    );
    Ok(())
}

#[test]
fn reject_invalid_thresholds_and_non_finite_values() {
    let low = sample_curve([-15.0; AUDIOGRAM_BAND_COUNT], 105.0);
    assert_eq!(
        low.validate(),
        Err(AudiogramModelError::InvalidThresholdDbHl)
    );

    let high = sample_curve([125.0; AUDIOGRAM_BAND_COUNT], 105.0);
    assert_eq!(
        high.validate(),
        Err(AudiogramModelError::InvalidThresholdDbHl)
    );

    let nan_curve = sample_curve([f32::NAN; AUDIOGRAM_BAND_COUNT], 105.0);
    assert_eq!(
        nan_curve.validate(),
        Err(AudiogramModelError::InvalidThresholdDbHl)
    );
}

#[test]
fn reject_invalid_tinnitus_notch_and_consonant_boost() {
    let mut notch_bad = sample_profile("bad_notch", "陷波越界", FittingFormula::HalfGainRule);
    notch_bad.tinnitus_notch.q_factor = 0.1;
    assert_eq!(
        solve_bilateral_wdrc_prescription(&notch_bad),
        Err(AudiogramModelError::InvalidTinnitusNotch)
    );

    let mut boost_bad = sample_profile("bad_boost", "增强越界", FittingFormula::HalfGainRule);
    boost_bad.consonant_boost_db = 15.0;
    assert_eq!(
        solve_bilateral_wdrc_prescription(&boost_bad),
        Err(AudiogramModelError::InvalidConsonantBoost)
    );
}

#[test]
fn reject_too_many_profiles_beyond_limit() -> Result<(), AudiogramModelError> {
    let mut lib = HearingProfileLibrary::with_factory_presets();
    let mut idx = 0;
    while lib.profiles.len() < MAX_HEARING_PROFILES {
        let id = format!("extra_{idx}");
        lib.upsert_profile(sample_profile(
            &id,
            "自定义档案",
            FittingFormula::HalfGainRule,
        ))?;
        idx += 1;
    }
    let overflow = lib.upsert_profile(sample_profile(
        "overflow_profile",
        "超限档案",
        FittingFormula::HalfGainRule,
    ));
    assert_eq!(
        overflow,
        Err(AudiogramModelError::TooManyProfiles {
            count: MAX_HEARING_PROFILES + 1,
            max: MAX_HEARING_PROFILES,
        })
    );
    Ok(())
}

#[test]
fn set_active_profile_and_compute_prescription() -> Result<(), AudiogramModelError> {
    let mut lib = HearingProfileLibrary::with_factory_presets();
    assert_eq!(
        lib.set_active_profile("missing_id"),
        Err(AudiogramModelError::ProfileNotFound(
            "missing_id".to_string()
        ))
    );
    lib.set_active_profile("asymmetric_unilateral")?;
    let rx = lib.compute_active_prescription()?;
    assert_eq!(rx.left_grade, HearingLossGrade::Normal);
    assert!(rx.right_pta4_db_hl > rx.left_pta4_db_hl + 35.0);
    Ok(())
}

#[test]
fn reject_invalid_intelligibility_spec_and_empty_identifiers() {
    let bad_spec = SpeechIntelligibilitySpec {
        min_dialogue_to_background_db: -5.0,
        target_ad_ducking_db: -12.0,
        min_estimated_sti: 0.60,
    };
    assert_eq!(
        evaluate_speech_intelligibility(-16.0, -28.0, bad_spec),
        Err(AudiogramModelError::InvalidIntelligibilitySpec)
    );

    let mut lib = HearingProfileLibrary::with_factory_presets();
    let empty_profile = sample_profile("", "空标识", FittingFormula::HalfGainRule);
    assert_eq!(
        lib.upsert_profile(empty_profile),
        Err(AudiogramModelError::EmptyIdentifier)
    );
}
