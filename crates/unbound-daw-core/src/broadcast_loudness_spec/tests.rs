use std::collections::BTreeSet;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::*;

fn sample_project() -> Project {
    let name = NonEmptyString::new("loudness-qc-test").unwrap();
    let bpm = BpmMilli::new(120_000).unwrap();
    let sig = TimeSignature::new(4, BeatUnit::Quarter).unwrap();
    Project::new(name, Timebase::new(bpm, sig))
}

fn sample_metadata() -> MasterMetadata {
    MasterMetadata {
        project_title: "Autumn Broadcast Master".to_owned(),
        track_title: "Theme, Part \"A\"".to_owned(),
        artist: "Unbound Studio".to_owned(),
        isrc: Some("USUBD2600001".to_owned()),
        sample_rate_hz: 48_000,
        bit_depth: 24,
        channel_count: 2,
        duration_ms: 215_400,
        timestamp_utc: "2026-12-30T10:00:00Z".to_owned(),
    }
}

#[test]
fn all_nine_builtin_standards_match_rfc_620_targets() {
    let profiles = LoudnessStandardRegistry::all_profiles();
    assert_eq!(profiles.len(), 9);
    assert_eq!(LoudnessStandardRegistry::profiles_map().len(), 9);

    let expected = [
        (
            LoudnessStandardId::EbuR128,
            -23.0,
            -1.0,
            LoudnessUnit::Lufs,
            false,
        ),
        (
            LoudnessStandardId::AtscA85,
            -24.0,
            -2.0,
            LoudnessUnit::Lkfs,
            false,
        ),
        (
            LoudnessStandardId::AribTrB32,
            -24.0,
            -1.0,
            LoudnessUnit::Lkfs,
            false,
        ),
        (
            LoudnessStandardId::Spotify,
            -14.0,
            -1.0,
            LoudnessUnit::Lufs,
            false,
        ),
        (
            LoudnessStandardId::AppleMusic,
            -16.0,
            -1.0,
            LoudnessUnit::Lufs,
            false,
        ),
        (
            LoudnessStandardId::YouTube,
            -14.0,
            -1.0,
            LoudnessUnit::Lufs,
            false,
        ),
        (
            LoudnessStandardId::Netflix,
            -27.0,
            -2.0,
            LoudnessUnit::Lkfs,
            true,
        ),
        (
            LoudnessStandardId::Douyin,
            -14.0,
            -1.0,
            LoudnessUnit::Lufs,
            false,
        ),
        (
            LoudnessStandardId::Bilibili,
            -16.0,
            -1.0,
            LoudnessUnit::Lufs,
            false,
        ),
    ];

    let mut codes = BTreeSet::new();
    for (id, target_lufs, max_tp, unit, dialogue_gated) in expected {
        let profile = LoudnessStandardRegistry::profile(id);
        assert_eq!(profile.standard, id);
        assert!((profile.target_lufs - target_lufs).abs() < 1e-9);
        assert!((profile.max_true_peak_dbtp - max_tp).abs() < 1e-9);
        assert_eq!(profile.unit, unit);
        assert_eq!(profile.dialogue_gated, dialogue_gated);
        assert!(profile.recommended_lra_min_lu > 0.0);
        assert!(profile.recommended_lra_max_lu > profile.recommended_lra_min_lu);
        assert!(profile.recommended_plr_min_lu > 0.0);
        assert!(!profile.display_name.is_empty());
        assert!(!profile.display_name_zh.is_empty());
        assert_eq!(LoudnessStandardId::from_code(&profile.code), Some(id));
        assert!(codes.insert(profile.code.clone()));

        let json = serde_json::to_string(&profile).unwrap();
        let decoded: LoudnessTargetProfile = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, profile);
    }
    assert_eq!(codes.len(), 9);
}

#[test]
fn penalty_evaluator_computes_accurate_matrix_and_normalization_modes() {
    let loud_master = LoudnessMeasurement::new(-10.0, -1.0, 7.0, 9.0);
    let matrix = LoudnessPenaltyEvaluator::evaluate_all(&loud_master);
    assert_eq!(matrix.evaluations.len(), 9);

    let spotify = matrix.get(LoudnessStandardId::Spotify).unwrap();
    assert!((spotify.penalty_db - (-4.0)).abs() < 1e-9);
    assert!((spotify.recommended_trim_db - (-4.0)).abs() < 1e-9);
    assert!((spotify.loudness_delta_lu - 4.0).abs() < 1e-9);
    assert_eq!(spotify.status, ComplianceStatus::Warning);
    assert!(
        spotify
            .issues
            .contains(&ComplianceIssue::LoudnessAboveTarget)
    );

    let ebu = matrix.get(LoudnessStandardId::EbuR128).unwrap();
    assert!((ebu.penalty_db - (-13.0)).abs() < 1e-9);
    assert_eq!(ebu.status, ComplianceStatus::NonCompliant);
    assert!(ebu.issues.contains(&ComplianceIssue::LoudnessAboveTarget));

    let quiet_master = LoudnessMeasurement::new(-20.0, -3.0, 9.0, 14.0);
    let yt = LoudnessPenaltyEvaluator::evaluate(LoudnessStandardId::YouTube, &quiet_master);
    assert!((yt.penalty_db - 0.0).abs() < 1e-9);
    assert!((yt.recommended_trim_db - 6.0).abs() < 1e-9);

    let sp_quiet = LoudnessPenaltyEvaluator::evaluate(LoudnessStandardId::Spotify, &quiet_master);
    assert!((sp_quiet.penalty_db - 6.0).abs() < 1e-9);
    assert!((sp_quiet.projected_true_peak_dbtp - 3.0).abs() < 1e-9);
    assert!(
        sp_quiet
            .issues
            .contains(&ComplianceIssue::PostNormalizationPeakExceedsCeiling)
    );
}

#[test]
fn penalty_evaluator_boundary_thresholds_and_dialogue_gating() {
    let exact_ebu = LoudnessMeasurement::new(-23.0, -1.0, 8.0, 12.0);
    let eval_exact = LoudnessPenaltyEvaluator::evaluate(LoudnessStandardId::EbuR128, &exact_ebu);
    assert_eq!(eval_exact.status, ComplianceStatus::Pass);
    assert!(eval_exact.issues.is_empty());

    let inside_tol = LoudnessMeasurement::new(-22.6, -1.1, 8.0, 12.0);
    let eval_inside = LoudnessPenaltyEvaluator::evaluate(LoudnessStandardId::EbuR128, &inside_tol);
    assert_eq!(eval_inside.status, ComplianceStatus::Pass);

    let over_tol = LoudnessMeasurement::new(-22.4, -1.0, 8.0, 12.0);
    let eval_over_tol = LoudnessPenaltyEvaluator::evaluate(LoudnessStandardId::EbuR128, &over_tol);
    assert_eq!(eval_over_tol.status, ComplianceStatus::NonCompliant);
    assert!(
        eval_over_tol
            .issues
            .contains(&ComplianceIssue::LoudnessAboveTarget)
    );

    let over_tp = LoudnessMeasurement::new(-23.0, -0.9, 8.0, 12.0);
    let eval_over_tp = LoudnessPenaltyEvaluator::evaluate(LoudnessStandardId::EbuR128, &over_tp);
    assert_eq!(eval_over_tp.status, ComplianceStatus::NonCompliant);
    assert!(
        eval_over_tp
            .issues
            .contains(&ComplianceIssue::TruePeakExceedsCeiling)
    );
    assert!((eval_over_tp.true_peak_headroom_db - (-0.1)).abs() < 1e-9);

    let netflix_dialogue =
        LoudnessMeasurement::new(-22.0, -2.5, 10.0, 14.0).with_dialogue_gated_lufs(-27.0);
    let eval_netflix =
        LoudnessPenaltyEvaluator::evaluate(LoudnessStandardId::Netflix, &netflix_dialogue);
    assert_eq!(eval_netflix.status, ComplianceStatus::Pass);
    assert!((eval_netflix.effective_lufs - (-27.0)).abs() < 1e-9);
}

#[test]
fn penalty_evaluator_handles_silence_and_non_finite_inputs_safely() {
    let silent = LoudnessMeasurement::new(-90.0, -120.0, 0.0, 0.0);
    let eval_silent = LoudnessPenaltyEvaluator::evaluate(LoudnessStandardId::Spotify, &silent);
    assert_eq!(eval_silent.status, ComplianceStatus::NonCompliant);
    assert!(
        eval_silent
            .issues
            .contains(&ComplianceIssue::SignalBelowAbsoluteGate)
    );
    assert_eq!(eval_silent.penalty_db, 0.0);
    assert_eq!(eval_silent.recommended_trim_db, 0.0);

    let non_finite_cases = [
        LoudnessMeasurement::new(f64::NAN, -1.0, 8.0, 10.0),
        LoudnessMeasurement::new(-14.0, f64::INFINITY, 8.0, 10.0),
        LoudnessMeasurement::new(
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
            f64::INFINITY,
        ),
        LoudnessMeasurement::new(-14.0, -1.0, 8.0, 10.0).with_window_peaks(f64::NAN, -12.0),
    ];

    for case in non_finite_cases {
        assert!(case.validate().is_err());
        let matrix = LoudnessPenaltyEvaluator::evaluate_all(&case);
        assert_eq!(matrix.evaluations.len(), 9);
        for eval in matrix.evaluations.values() {
            assert!(eval.effective_lufs.is_finite());
            assert!(eval.penalty_db.is_finite());
            assert!(eval.recommended_trim_db.is_finite());
            assert!(eval.true_peak_dbtp.is_finite());
            assert!(eval.projected_true_peak_dbtp.is_finite());
            assert_eq!(eval.status, ComplianceStatus::NonCompliant);
            assert!(eval.issues.contains(&ComplianceIssue::NonFiniteMeasurement));
        }
    }
}

#[test]
fn qc_certificate_json_and_csv_are_byte_deterministic_and_detect_single_byte_tampering() {
    let measurement = LoudnessMeasurement::new(-14.2, -1.1, 7.5, 10.5);
    let cert_a =
        QcCertificate::generate(sample_metadata(), LoudnessStandardId::Spotify, measurement)
            .unwrap();
    let cert_b =
        QcCertificate::generate(sample_metadata(), LoudnessStandardId::Spotify, measurement)
            .unwrap();

    assert_eq!(cert_a, cert_b);
    assert!(cert_a.verify_checksum().unwrap());
    assert_eq!(cert_a.fnv1a_checksum_hex.len(), 16);

    let json_a = cert_a.to_deterministic_json().unwrap();
    let json_b = cert_b.to_deterministic_json().unwrap();
    assert_eq!(json_a.as_bytes(), json_b.as_bytes());

    let restored = QcCertificate::from_verified_json(&json_a).unwrap();
    assert_eq!(restored, cert_a);

    let tampered_json = json_a.replacen("-14.2", "-14.3", 1);
    assert_ne!(tampered_json, json_a);
    let tamper_err = QcCertificate::from_verified_json(&tampered_json).unwrap_err();
    assert!(matches!(
        tamper_err,
        BroadcastLoudnessError::ChecksumMismatch { .. }
    ));

    let csv_a = cert_a.to_deterministic_csv();
    let csv_b = cert_b.to_deterministic_csv();
    assert_eq!(csv_a.as_bytes(), csv_b.as_bytes());
    assert!(QcCertificate::verify_csv_checksum(&csv_a).unwrap());

    let mut csv_bytes = csv_a.into_bytes();
    csv_bytes[10] = if csv_bytes[10] == b'X' { b'Y' } else { b'X' };
    let tampered_csv = String::from_utf8(csv_bytes).unwrap();
    assert!(!QcCertificate::verify_csv_checksum(&tampered_csv).unwrap());
}

#[test]
fn project_extra_fields_roundtrip_and_backward_compatibility() {
    let mut project = sample_project();
    assert!(load_broadcast_loudness_config(&project).unwrap().is_none());
    let default_cfg = load_broadcast_loudness_config_or_default(&project).unwrap();
    assert_eq!(default_cfg, BroadcastLoudnessConfig::default());

    let mut custom_standards = BTreeSet::new();
    custom_standards.insert(LoudnessStandardId::EbuR128);
    custom_standards.insert(LoudnessStandardId::Spotify);
    custom_standards.insert(LoudnessStandardId::Netflix);

    let mut extra_metadata = std::collections::BTreeMap::new();
    extra_metadata.insert("engineer".to_owned(), "mastering_a".to_owned());

    let config = BroadcastLoudnessConfig {
        schema_version: BROADCAST_LOUDNESS_SCHEMA_VERSION_V1,
        primary_standard: LoudnessStandardId::Netflix,
        comparison_standards: custom_standards,
        limiter_ceiling_dbtp: -2.0,
        norm_audition_enabled: true,
        dialogue_gating_enabled: true,
        custom_target_lufs: Some(-27.0),
        last_measurement: Some(
            LoudnessMeasurement::new(-24.5, -2.1, 11.2, 13.4).with_dialogue_gated_lufs(-27.0),
        ),
        last_certificate_checksum_hex: Some("0123456789abcdef".to_owned()),
        extra_metadata,
    };

    save_broadcast_loudness_config(&mut project, &config).unwrap();
    assert!(
        project
            .extra_fields
            .contains_key(BROADCAST_LOUDNESS_QC_EXTENSION_KEY)
    );

    let loaded = load_broadcast_loudness_config(&project).unwrap().unwrap();
    assert_eq!(loaded, config);

    let minimal_legacy_json = serde_json::json!({
        "primary_standard": "AppleMusic"
    });
    project.extra_fields.insert(
        BROADCAST_LOUDNESS_QC_EXTENSION_KEY.to_owned(),
        minimal_legacy_json,
    );
    let legacy_loaded = load_broadcast_loudness_config(&project).unwrap().unwrap();
    assert_eq!(
        legacy_loaded.primary_standard,
        LoudnessStandardId::AppleMusic
    );
    assert_eq!(
        legacy_loaded.schema_version,
        BROADCAST_LOUDNESS_SCHEMA_VERSION_V1
    );
    assert_eq!(legacy_loaded.comparison_standards.len(), 9);
    assert!((legacy_loaded.limiter_ceiling_dbtp - DEFAULT_LIMITER_CEILING_DBTP).abs() < 1e-9);

    assert!(remove_broadcast_loudness_config(&mut project));
    assert!(load_broadcast_loudness_config(&project).unwrap().is_none());
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("broadcast_loudness_spec");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let star_slash = concat!("*", "/");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(
            !content.contains(star_slash),
            "block comment end in {:?}",
            path
        );
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden macro_t in {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden macro_ui in {:?}",
                path
            );
        }
    }
    assert!(checked_files >= 6);
}
