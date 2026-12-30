use unbound_daw_core::acoustic::{
    AcousticGatePolicy, AcousticGateProfile, AcousticReport, BandEnergies,
    BaselineRelativeTolerance, CODE_PREEXISTING_BASELINE_EXCEEDANCE, CalibratedProfileThresholds,
    DetailedAcousticReport, EnvelopeProfile, ExtendedAcousticFeatures, GateFindingSeverity,
    GateTier, GateVerdictStatus, PitchEstimate, SILENCE_DBFS, SparseRegionContext,
    SpectralBandProfile, calibrated_profile_thresholds, evaluate_with_baseline,
};

fn base_report() -> DetailedAcousticReport {
    DetailedAcousticReport {
        core: AcousticReport {
            frame_count: 48_000,
            peak_abs: 0.7,
            peak_dbfs: -3.1,
            rms_abs: 0.18,
            rms_dbfs: -14.9,
            dc_offset_l: 0.001,
            dc_offset_r: -0.001,
            clip_sample_count: 0,
            nan_inf_count: 0,
            band_energies: BandEnergies {
                low_dbfs: -18.0,
                mid_dbfs: -15.0,
                high_dbfs: -22.0,
            },
            approx_lufs: -14.5,
            max_step_delta: 0.12,
        },
        sample_rate_hz: 48_000,
        integrated_lufs: -14.2,
        lufs_gated: true,
        true_peak_abs: 0.72,
        true_peak_dbtp: -2.85,
        clip_ratio: 0.0,
        spectral_bands: SpectralBandProfile {
            sub_bass_dbfs: -24.0,
            bass_dbfs: -17.0,
            low_mid_dbfs: -15.0,
            high_mid_dbfs: -16.5,
            presence_dbfs: -21.0,
            brilliance_dbfs: -28.0,
        },
        acoustic_features: Some(ExtendedAcousticFeatures {
            spectral_centroid_hz: 1_450.0,
            spectral_rolloff_85_hz: 3_800.0,
            spectral_rolloff_95_hz: 6_200.0,
            spectral_flatness: 0.18,
            envelope_profile: EnvelopeProfile {
                attack_time_ms: 12.0,
                decay_time_ms: 180.0,
                crest_factor_db: 11.8,
                envelope_rms_curve: [-16.0; 16],
            },
            pitch_estimate: PitchEstimate {
                fundamental_hz: Some(220.0),
                confidence: 0.94,
                voiced_ratio: 0.88,
            },
        }),
    }
}

#[test]
fn seven_calibrated_profiles_serde_and_deny_unknown_fields() {
    let expected = [
        (AcousticGateProfile::CleanMix, "clean_mix"),
        (AcousticGateProfile::StreamingMaster, "streaming_master"),
        (AcousticGateProfile::ClubEdmMaster, "club_edm_master"),
        (AcousticGateProfile::LofiSaturated, "lofi_saturated"),
        (AcousticGateProfile::AmbientCinematic, "ambient_cinematic"),
        (
            AcousticGateProfile::SoloStemPercussion,
            "solo_stem_percussion",
        ),
        (AcousticGateProfile::Custom, "custom"),
    ];

    assert_eq!(AcousticGateProfile::ALL_CALIBRATED.len(), 7);
    for (profile, wire_name) in expected {
        assert!(AcousticGateProfile::ALL_CALIBRATED.contains(&profile));
        let serialized = serde_json::to_string(&profile).unwrap();
        assert_eq!(serialized, format!("\"{wire_name}\""));
        let deserialized: AcousticGateProfile = serde_json::from_str(&serialized).unwrap();
        assert_eq!(deserialized, profile);

        let policy_json = format!(r#"{{"profile":"{wire_name}"}}"#);
        let policy: AcousticGatePolicy = serde_json::from_str(&policy_json).unwrap();
        assert_eq!(policy.profile, profile);
        policy.validate().unwrap();

        let bad_policy_json = format!(r#"{{"profile":"{wire_name}","unknown_extra":true}}"#);
        let err = serde_json::from_str::<AcousticGatePolicy>(&bad_policy_json).unwrap_err();
        assert!(err.to_string().contains("unknown field"));

        let thresholds = calibrated_profile_thresholds(profile);
        assert_eq!(thresholds.profile, profile);
    }

    let bad_thresholds =
        r#"{"profile":"clean_mix","min_rms_dbfs":-66.0,"max_dc_offset":0.03,"extra":1}"#;
    assert!(
        serde_json::from_str::<CalibratedProfileThresholds>(bad_thresholds)
            .unwrap_err()
            .to_string()
            .contains("unknown field")
    );

    let bad_tol = r#"{"max_true_peak_regression_dbtp":0.15,"max_clip_ratio_regression":0.0005,"max_dc_offset_regression":0.005,"max_lufs_regression":0.3,"max_rms_regression_dbfs":0.5,"bogus":1}"#;
    assert!(
        serde_json::from_str::<BaselineRelativeTolerance>(bad_tol)
            .unwrap_err()
            .to_string()
            .contains("unknown field")
    );

    let bad_sparse = r#"{"has_active_events":true,"active_duty_cycle":0.2,"bogus":1}"#;
    assert!(
        serde_json::from_str::<SparseRegionContext>(bad_sparse)
            .unwrap_err()
            .to_string()
            .contains("unknown field")
    );
}

#[test]
fn anti_false_positive_preexisting_hot_baseline_unrelated_midi_edit() {
    let mut baseline = base_report();
    baseline.true_peak_dbtp = -0.6;
    baseline.true_peak_abs = 0.933;

    let mut candidate = baseline;
    candidate.true_peak_dbtp = -0.55;
    candidate.true_peak_abs = 0.939;

    let streaming_policy = AcousticGatePolicy::streaming_master();
    let absolute_verdict = streaming_policy.evaluate(&candidate);
    assert_eq!(absolute_verdict.status, GateVerdictStatus::Fail);

    let relative_verdict = evaluate_with_baseline(&streaming_policy, &baseline, &candidate);
    assert_eq!(relative_verdict.status, GateVerdictStatus::Warning);
    assert!(relative_verdict.passed());
    assert!(!relative_verdict.has_tier0_safety_failure());
    assert!(relative_verdict.findings.iter().any(|f| {
        f.code == CODE_PREEXISTING_BASELINE_EXCEEDANCE
            && f.severity == GateFindingSeverity::Warning
            && f.metric == "true_peak_dbtp"
            && f.tier() == GateTier::Tier1ProfileCalibration
    }));

    let mut regressed = baseline;
    regressed.true_peak_dbtp = -0.35;
    let regressed_verdict = streaming_policy.evaluate_with_baseline(&baseline, &regressed);
    assert_eq!(regressed_verdict.status, GateVerdictStatus::Fail);
    assert!(!regressed_verdict.passed());
    assert!(
        regressed_verdict
            .findings
            .iter()
            .any(|f| f.code == "true_peak_exceeded" && f.severity == GateFindingSeverity::Fail)
    );
}

#[test]
fn anti_false_positive_ambient_fade_in_minus_75_dbfs() {
    let mut report = base_report();
    report.core.rms_dbfs = -75.0;
    report.core.rms_abs = 0.000178;
    report.core.peak_dbfs = -62.0;
    report.core.peak_abs = 0.000794;
    report.true_peak_dbtp = -61.8;
    report.true_peak_abs = 0.000813;
    report.integrated_lufs = -74.5;
    report
        .acoustic_features
        .as_mut()
        .unwrap()
        .envelope_profile
        .envelope_rms_curve = [-75.0; 16];

    let verdict = AcousticGatePolicy::ambient_cinematic().evaluate(&report);
    assert!(verdict.passed());
    assert!(!verdict.has_tier0_safety_failure());
    assert!(
        !verdict
            .findings
            .iter()
            .any(|f| f.code == "silence_detected")
    );
}

#[test]
fn anti_false_positive_lofi_one_percent_soft_clipping() {
    let mut report = base_report();
    report.core.clip_sample_count = 960;
    report.clip_ratio = 0.01;
    report.true_peak_dbtp = -0.05;
    report.integrated_lufs = -10.5;
    report.core.dc_offset_l = 0.035;
    report.core.dc_offset_r = -0.032;

    let lofi = AcousticGatePolicy::lofi_saturated();
    let verdict = lofi.evaluate(&report);
    assert_eq!(verdict.status, GateVerdictStatus::Warning);
    assert!(verdict.passed());
    assert!(!verdict.has_tier0_safety_failure());
    assert!(verdict.findings.iter().any(|f| {
        f.code == "controlled_saturation_clipping" && f.severity == GateFindingSeverity::Warning
    }));

    let mut blown = report;
    blown.clip_ratio = 0.06;
    let blown_verdict = lofi.evaluate(&blown);
    assert_eq!(blown_verdict.status, GateVerdictStatus::Fail);
    assert!(!blown_verdict.passed());
    assert!(
        blown_verdict
            .findings
            .iter()
            .any(|f| f.code == "excessive_clipping" && f.severity == GateFindingSeverity::Fail)
    );
}

#[test]
fn anti_false_positive_club_edm_minus_5_5_lufs() {
    let mut report = base_report();
    report.integrated_lufs = -5.5;
    report.core.approx_lufs = -5.5;
    report.true_peak_dbtp = -0.35;
    report.true_peak_abs = 0.96;
    report.core.clip_sample_count = 0;
    report.clip_ratio = 0.0;

    let club = AcousticGatePolicy::club_edm_master();
    let verdict = club.evaluate(&report);
    assert_eq!(verdict.status, GateVerdictStatus::Pass);
    assert!(verdict.passed());
    assert!(verdict.findings.is_empty());

    let mut hotter_tp = report;
    hotter_tp.true_peak_dbtp = -0.15;
    let warn_verdict = club.evaluate(&hotter_tp);
    assert_eq!(warn_verdict.status, GateVerdictStatus::Warning);
    assert!(warn_verdict.passed());
}

#[test]
fn anti_false_positive_single_bar_sparse_drum_fill() {
    let mut report = base_report();
    report.core.rms_dbfs = -68.0;
    report.core.rms_abs = 0.000398;
    report.integrated_lufs = -42.0;
    report.true_peak_dbtp = -1.2;
    let mut sparse_curve = [SILENCE_DBFS; 16];
    sparse_curve[14] = -18.0;
    sparse_curve[15] = -21.0;
    report
        .acoustic_features
        .as_mut()
        .unwrap()
        .envelope_profile
        .envelope_rms_curve = sparse_curve;

    let solo_verdict = AcousticGatePolicy::solo_stem_percussion().evaluate(&report);
    assert_eq!(solo_verdict.status, GateVerdictStatus::Pass);
    assert!(solo_verdict.passed());

    let clean_auto_sparse = AcousticGatePolicy::clean_mix().evaluate(&report);
    assert!(clean_auto_sparse.passed());
    assert!(
        !clean_auto_sparse
            .findings
            .iter()
            .any(|f| f.code == "silence_detected")
    );

    let ctx = SparseRegionContext::sparse(0.125, Some(-19.0));
    let mut no_features_report = report;
    no_features_report.acoustic_features = None;
    let clean_explicit_sparse = AcousticGatePolicy::clean_mix()
        .evaluate_with_sparse_context(&no_features_report, Some(ctx));
    assert!(clean_explicit_sparse.passed());
    assert!(
        !clean_explicit_sparse
            .findings
            .iter()
            .any(|f| f.code == "silence_detected")
    );

    let mut rest_report = base_report();
    rest_report.core.rms_dbfs = SILENCE_DBFS;
    rest_report.acoustic_features = None;
    let rest_verdict = AcousticGatePolicy::clean_mix()
        .evaluate_with_sparse_context(&rest_report, Some(SparseRegionContext::intentional_rest()));
    assert!(
        !rest_verdict
            .findings
            .iter()
            .any(|f| f.code == "silence_detected")
    );
}

#[test]
fn tier0_physical_safety_hard_guardrails_always_fail_even_with_baseline() {
    let clean = base_report();
    let policies = [
        AcousticGatePolicy::clean_mix(),
        AcousticGatePolicy::lofi_saturated(),
        AcousticGatePolicy::solo_stem_percussion(),
        AcousticGatePolicy::custom(),
    ];

    for policy in &policies {
        let mut nan_report = clean;
        nan_report.core.nan_inf_count = 3;
        let nan_v = policy.evaluate_with_baseline(&nan_report, &nan_report);
        assert_eq!(nan_v.status, GateVerdictStatus::Fail);
        assert!(!nan_v.passed());
        assert!(nan_v.has_tier0_safety_failure());
        assert!(nan_v.findings.iter().any(|f| {
            f.code == "non_finite_samples"
                && f.severity == GateFindingSeverity::Fail
                && f.tier() == GateTier::Tier0PhysicalSafety
        }));

        let mut blowout_report = clean;
        blowout_report.true_peak_dbtp = 4.0;
        blowout_report.true_peak_abs = 1.585;
        let blowout_v = policy.evaluate_with_baseline(&blowout_report, &blowout_report);
        assert_eq!(blowout_v.status, GateVerdictStatus::Fail);
        assert!(!blowout_v.passed());
        assert!(blowout_v.has_tier0_safety_failure());
        assert!(blowout_v.findings.iter().any(|f| {
            f.code == "tier0_extreme_true_peak"
                && f.severity == GateFindingSeverity::Fail
                && f.tier() == GateTier::Tier0PhysicalSafety
        }));

        let mut empty_report = clean;
        empty_report.core.frame_count = 0;
        let empty_v = policy.evaluate_with_baseline(&empty_report, &empty_report);
        assert_eq!(empty_v.status, GateVerdictStatus::Fail);
        assert!(empty_v.has_tier0_safety_failure());
        assert!(
            empty_v
                .findings
                .iter()
                .any(|f| { f.code == "empty_render" && f.tier() == GateTier::Tier0PhysicalSafety })
        );

        let mut dc_report = clean;
        dc_report.core.dc_offset_l = 0.15;
        let dc_v = policy.evaluate_with_baseline(&dc_report, &dc_report);
        assert_eq!(dc_v.status, GateVerdictStatus::Fail);
        assert!(dc_v.has_tier0_safety_failure());
        assert!(dc_v.findings.iter().any(|f| {
            f.code == "tier0_extreme_dc_offset" && f.tier() == GateTier::Tier0PhysicalSafety
        }));

        let mut dead_silence = clean;
        dead_silence.core.rms_dbfs = SILENCE_DBFS;
        dead_silence.acoustic_features = None;
        let dead_v = policy.evaluate_with_baseline(&dead_silence, &dead_silence);
        assert_eq!(dead_v.status, GateVerdictStatus::Fail);
        assert!(dead_v.has_tier0_safety_failure());
        assert!(dead_v.findings.iter().any(|f| {
            f.code == "silence_detected" && f.tier() == GateTier::Tier0PhysicalSafety
        }));
    }
}
