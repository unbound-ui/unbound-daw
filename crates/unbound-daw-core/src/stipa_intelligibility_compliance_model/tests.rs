use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::stipa_intelligibility_compliance_model::{
    AnsEnvelopePolicy, ComplianceStandardProfile, IntelligibilityGrade,
    STIPA_COMPLIANCE_SCHEMA_KEY, STIPA_COMPLIANCE_SCHEMA_VERSION, STIPA_MTF_POINT_COUNT,
    STIPA_OCTAVE_BAND_COUNT, StipaComplianceError, StipaCompliancePlan, StipaVoiceProfile,
    ZoneStipaMeasurement, classify_sti_grade, compute_cis_from_sti, compute_stipa_plan_checksum,
    deserialize_stipa_plan, evaluate_facility_stipa_compliance, evaluate_zone_stipa,
    export_stipa_certification_csv, minimum_sti_for_standard, serialize_stipa_plan,
};

fn make_uniform_measurement(
    zone_id: &str,
    zone_name: &str,
    mtf: f64,
    ambient_noise_dba: f64,
    speech_spl_dba: f64,
    freeze_during_paging: bool,
) -> ZoneStipaMeasurement {
    ZoneStipaMeasurement {
        zone_id: zone_id.to_string(),
        zone_name: zone_name.to_string(),
        ambient_noise_dba,
        speech_spl_dba,
        rt60_midband_s: 1.2,
        mtf_matrix: [[mtf, mtf]; STIPA_OCTAVE_BAND_COUNT],
        ans_policy: AnsEnvelopePolicy {
            noise_floor_threshold_dba: 55.0,
            target_speech_margin_db: 12.0,
            max_ans_boost_db: 10.0,
            freeze_during_paging,
        },
    }
}

fn make_sample_plan() -> StipaCompliancePlan {
    let mut measurements = BTreeMap::new();
    measurements.insert(
        "Z-02".to_string(),
        make_uniform_measurement("Z-02", "二号候机大厅", 0.65, 62.0, 76.0, true),
    );
    measurements.insert(
        "Z-01".to_string(),
        make_uniform_measurement("Z-01", "一号出发大厅", 0.80, 60.0, 75.0, true),
    );
    let mut plan = StipaCompliancePlan {
        schema_version: STIPA_COMPLIANCE_SCHEMA_VERSION,
        venue_name: "国际航站楼T1".to_string(),
        voice_profile: StipaVoiceProfile::MaleIec60268,
        standard: ComplianceStandardProfile::En54StandardMinimum,
        measurements,
        checksum_fnv1a_64: 0,
    };
    plan.checksum_fnv1a_64 = compute_stipa_plan_checksum(&plan);
    plan
}

#[test]
fn stipa_constants_and_thresholds_match_spec() {
    assert_eq!(
        STIPA_COMPLIANCE_SCHEMA_KEY,
        "stipa_intelligibility_compliance_model_v1"
    );
    assert_eq!(STIPA_COMPLIANCE_SCHEMA_VERSION, 1);
    assert_eq!(STIPA_OCTAVE_BAND_COUNT, 7);
    assert_eq!(STIPA_MTF_POINT_COUNT, 14);
    assert!(
        (minimum_sti_for_standard(ComplianceStandardProfile::En54StandardMinimum) - 0.50).abs()
            < 1e-12
    );
    assert!(
        (minimum_sti_for_standard(ComplianceStandardProfile::Nfpa72EmergencyVoice) - 0.50).abs()
            < 1e-12
    );
    assert!(
        (minimum_sti_for_standard(ComplianceStandardProfile::HighReverbTransitHub) - 0.55).abs()
            < 1e-12
    );
}

#[test]
fn ideal_mtf_converges_to_unity_sti_and_cis() -> Result<(), StipaComplianceError> {
    let measurement = make_uniform_measurement("Z-IDEAL", "消声室基准", 1.0, 40.0, 75.0, true);
    let male = evaluate_zone_stipa(
        &measurement,
        StipaVoiceProfile::MaleIec60268,
        ComplianceStandardProfile::HighReverbTransitHub,
    )?;
    let female = evaluate_zone_stipa(
        &measurement,
        StipaVoiceProfile::FemaleIec60268,
        ComplianceStandardProfile::HighReverbTransitHub,
    )?;
    assert!((male.sti_score - 1.0).abs() <= 1e-4);
    assert!((male.cis_score - 1.0).abs() <= 1e-4);
    assert_eq!(male.grade, IntelligibilityGrade::Excellent);
    assert!(male.overall_pass);
    assert!((female.sti_score - 1.0).abs() <= 1e-4);
    assert!((female.cis_score - 1.0).abs() <= 1e-4);
    assert_eq!(female.grade, IntelligibilityGrade::Excellent);
    assert!(female.overall_pass);
    Ok(())
}

#[test]
fn moderate_and_degraded_mtf_match_analytical_sti() -> Result<(), StipaComplianceError> {
    let moderate = make_uniform_measurement("Z-MID", "中等混响大厅", 0.50, 58.0, 72.0, true);
    let mid_eval = evaluate_zone_stipa(
        &moderate,
        StipaVoiceProfile::MaleIec60268,
        ComplianceStandardProfile::En54StandardMinimum,
    )?;
    assert!((mid_eval.sti_score - 0.50).abs() <= 1e-3);
    assert!(mid_eval.sti_compliant);
    assert_eq!(mid_eval.grade, IntelligibilityGrade::Fair);

    let degraded = make_uniform_measurement("Z-REV", "强混响地下通道", 0.25, 65.0, 75.0, true);
    let expected_snr = 10.0 * (0.25_f64 / 0.75_f64).log10();
    let expected_ti = (expected_snr + 15.0) / 30.0;
    let low_eval = evaluate_zone_stipa(
        &degraded,
        StipaVoiceProfile::MaleIec60268,
        ComplianceStandardProfile::En54StandardMinimum,
    )?;
    assert!((low_eval.sti_score - expected_ti).abs() <= 1e-3);
    assert!(!low_eval.sti_compliant);
    assert!(!low_eval.overall_pass);
    assert_eq!(low_eval.grade, IntelligibilityGrade::Poor);
    Ok(())
}

#[test]
fn ans_policy_clamps_boost_and_flags_unfrozen_paging() -> Result<(), StipaComplianceError> {
    let high_noise = make_uniform_measurement("Z-ANS", "高峰安检口", 0.70, 72.0, 70.0, true);
    let clamped_eval = evaluate_zone_stipa(
        &high_noise,
        StipaVoiceProfile::FemaleIec60268,
        ComplianceStandardProfile::En54StandardMinimum,
    )?;
    assert!((clamped_eval.recommended_ans_boost_db - 10.0).abs() <= 1e-9);
    assert!((clamped_eval.speech_to_noise_db - (-2.0)).abs() <= 1e-9);

    let unfrozen = make_uniform_measurement("Z-NOFREEZE", "候车廊", 0.75, 58.0, 75.0, false);
    let unfrozen_eval = evaluate_zone_stipa(
        &unfrozen,
        StipaVoiceProfile::MaleIec60268,
        ComplianceStandardProfile::En54StandardMinimum,
    )?;
    assert!(unfrozen_eval.sti_compliant);
    assert!(!unfrozen_eval.ans_policy_compliant);
    assert!(!unfrozen_eval.overall_pass);
    Ok(())
}

#[test]
fn grade_and_cis_boundaries_are_safe() {
    assert_eq!(classify_sti_grade(0.15), IntelligibilityGrade::Bad);
    assert_eq!(classify_sti_grade(0.35), IntelligibilityGrade::Poor);
    assert_eq!(classify_sti_grade(0.55), IntelligibilityGrade::Fair);
    assert_eq!(classify_sti_grade(0.68), IntelligibilityGrade::Good);
    assert_eq!(classify_sti_grade(0.85), IntelligibilityGrade::Excellent);
    assert_eq!(classify_sti_grade(f64::NAN), IntelligibilityGrade::Bad);
    assert!((compute_cis_from_sti(0.0) - 0.0).abs() < 1e-12);
    assert!((compute_cis_from_sti(f64::NAN) - 0.0).abs() < 1e-12);
    assert!((compute_cis_from_sti(1.0) - 1.0).abs() < 1e-12);
}

#[test]
fn codec_roundtrip_and_tamper_detection() -> Result<(), StipaComplianceError> {
    let plan = make_sample_plan();
    let encoded = serialize_stipa_plan(&plan)?;
    let decoded = deserialize_stipa_plan(&encoded)?;
    assert_eq!(plan, decoded);

    let tampered = encoded.replace("国际航站楼T1", "国际航站楼T2");
    let err = deserialize_stipa_plan(&tampered);
    assert!(matches!(
        err,
        Err(StipaComplianceError::ChecksumMismatch { .. })
    ));

    let mut bad_version = plan.clone();
    bad_version.schema_version = 99;
    bad_version.checksum_fnv1a_64 = compute_stipa_plan_checksum(&bad_version);
    let raw_bad_ver =
        serde_json::to_string(&bad_version).map_err(|e| StipaComplianceError::CodecFailed {
            detail: e.to_string(),
        })?;
    assert!(matches!(
        deserialize_stipa_plan(&raw_bad_ver),
        Err(StipaComplianceError::UnsupportedSchemaVersion {
            expected: 1,
            actual: 99,
        })
    ));
    Ok(())
}

#[test]
fn invalid_mtf_and_empty_plan_return_chinese_errors() {
    let mut over_one = make_uniform_measurement("Z-BAD", "异常分区", 0.70, 55.0, 75.0, true);
    over_one.mtf_matrix[3][1] = 1.05;
    let err = evaluate_zone_stipa(
        &over_one,
        StipaVoiceProfile::MaleIec60268,
        ComplianceStandardProfile::En54StandardMinimum,
    );
    assert!(matches!(
        err,
        Err(StipaComplianceError::InvalidMtfValue { .. })
    ));
    if let Err(error) = err {
        assert!(error.to_string().contains("调制传递函数"));
    }

    let mut nan_mtf = make_uniform_measurement("Z-NAN", "非有限分区", 0.70, 55.0, 75.0, true);
    nan_mtf.mtf_matrix[0][0] = f64::NAN;
    assert!(matches!(
        evaluate_zone_stipa(
            &nan_mtf,
            StipaVoiceProfile::MaleIec60268,
            ComplianceStandardProfile::En54StandardMinimum,
        ),
        Err(StipaComplianceError::InvalidMtfValue { .. })
    ));

    let empty_plan = StipaCompliancePlan {
        schema_version: STIPA_COMPLIANCE_SCHEMA_VERSION,
        venue_name: "空场馆".to_string(),
        voice_profile: StipaVoiceProfile::MaleIec60268,
        standard: ComplianceStandardProfile::En54StandardMinimum,
        measurements: BTreeMap::new(),
        checksum_fnv1a_64: 0,
    };
    let empty_err = evaluate_facility_stipa_compliance(&empty_plan);
    assert!(matches!(
        empty_err,
        Err(StipaComplianceError::EmptyMeasurements)
    ));
    if let Err(error) = empty_err {
        assert!(error.to_string().contains("清晰度评估"));
    }
}

#[test]
fn csv_export_is_deterministic_and_sorted() -> Result<(), StipaComplianceError> {
    let plan = make_sample_plan();
    let report = evaluate_facility_stipa_compliance(&plan)?;
    assert_eq!(report.evaluated_zones, 2);
    assert_eq!(report.passed_zones, 2);
    assert!(report.facility_certified_pass);

    let csv = export_stipa_certification_csv(&plan)?;
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].starts_with("分区编号,分区名称,清晰度指数"));
    assert!(lines[1].starts_with("Z-01,一号出发大厅"));
    assert!(lines[2].starts_with("Z-02,二号候机大厅"));
    Ok(())
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("stipa_intelligibility_compliance_model");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());

    let line_comment = concat!("/", "/");
    let block_open = concat!("/", "*");
    let block_close = concat!("*", "/");
    let tok_u = concat!("un", "safe");
    let tok_e = concat!("ex", "tern");
    let tok_hm = concat!("Hash", "Map");
    let tok_hs = concat!("Hash", "Set");
    let tok_uw = concat!(".un", "wrap(");
    let tok_ex = concat!(".ex", "pect(");
    let tok_pn = concat!("pa", "nic!");
    let tok_td = concat!("to", "do!");
    let tok_ui = concat!("unimple", "mented!");

    let forbidden = [
        line_comment,
        block_open,
        block_close,
        tok_u,
        tok_e,
        tok_hm,
        tok_hs,
        tok_uw,
        tok_ex,
        tok_pn,
        tok_td,
        tok_ui,
    ];

    if let Ok(read_dir) = entries {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("rs") {
                let content = fs::read_to_string(&path).unwrap_or_default();
                for token in forbidden {
                    assert!(
                        !content.contains(token),
                        "file {} contains forbidden token {}",
                        path.display(),
                        token
                    );
                }
                let reserved_kw = concat!("g", "en");
                for ident in content.split(|ch: char| !(ch.is_alphanumeric() || ch == '_')) {
                    assert_ne!(
                        ident,
                        reserved_kw,
                        "file {} uses reserved Rust 2024 keyword",
                        path.display()
                    );
                }
            }
        }
    }
}
