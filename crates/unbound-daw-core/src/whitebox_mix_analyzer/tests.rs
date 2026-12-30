use crate::whitebox_mix_analyzer::{
    AcousticFeatureSnapshot, DiagnosticCategory, DiagnosticSeverity, MAX_DIAGNOSTIC_FINDINGS,
    MixAdvisorError, MixAdvisorReport, RULE_HEADROOM_SAFETY, RULE_SIBILANCE_CONTROL,
    RULE_SPECTRAL_TILT_BRIGHT, RULE_SPECTRAL_TILT_DARK, UI_COPY_CATALOG,
    WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION, category_label, decode_advisor_report_json,
    default_rule_thresholds, encode_advisor_report_json, evaluate_whitebox_mix_advisor,
    lookup_copy, sanitize_feature_snapshot, severity_label,
};
use std::collections::BTreeMap;

fn balanced_snapshot(track_id: &str) -> AcousticFeatureSnapshot {
    AcousticFeatureSnapshot {
        track_id: track_id.to_owned(),
        sample_rate_hz: 48_000,
        spectral_tilt_db_per_oct: -4.2,
        low_mid_ratio_db: 0.0,
        masking_index: 0.25,
        crest_factor_db: 11.0,
        low_band_correlation: 0.92,
        sibilance_ratio_db: -14.0,
        max_resonance_prominence_db: 3.0,
        resonance_freq_hz: 1200.0,
        true_peak_dbfs: -3.2,
        integrated_lufs: -14.0,
        band_energies_db: [-18.0, -16.0, -15.0, -16.0, -18.0, -20.0, -22.0, -25.0],
    }
}

#[test]
fn balanced_snapshot_produces_no_findings() -> Result<(), MixAdvisorError> {
    let report = evaluate_whitebox_mix_advisor(
        &[balanced_snapshot("vocal_lead")],
        &default_rule_thresholds(),
        &BTreeMap::new(),
    )?;
    assert_eq!(report.findings.len(), 0);
    assert_eq!(report.suppressed_count, 0);
    assert_eq!(report.analyzed_tracks, vec!["vocal_lead".to_owned()]);
    Ok(())
}

#[test]
fn all_seven_diagnostic_categories_trigger_with_evidence() -> Result<(), MixAdvisorError> {
    let mut s = balanced_snapshot("master");
    s.spectral_tilt_db_per_oct = -0.5;
    s.low_band_correlation = -0.25;
    s.masking_index = 0.88;
    s.crest_factor_db = 3.5;
    s.sibilance_ratio_db = -1.0;
    s.max_resonance_prominence_db = 14.5;
    s.resonance_freq_hz = 3200.0;
    s.true_peak_dbfs = 0.4;

    let report = evaluate_whitebox_mix_advisor(&[s], &default_rule_thresholds(), &BTreeMap::new())?;

    let expected_categories = [
        DiagnosticCategory::SpectralBalance,
        DiagnosticCategory::LowEndMono,
        DiagnosticCategory::FrequencyMasking,
        DiagnosticCategory::DynamicRange,
        DiagnosticCategory::SibilanceControl,
        DiagnosticCategory::ResonancePeak,
        DiagnosticCategory::HeadroomSafety,
    ];

    for cat in expected_categories {
        assert!(
            report.findings.iter().any(|f| f.category == cat),
            "缺少诊断类别：{cat:?}"
        );
    }

    for finding in &report.findings {
        assert!(!finding.evidence.is_empty());
        assert!(!finding.proposed_deltas.is_empty());
        assert!(finding.confidence_bps <= 10_000);
        assert!(lookup_copy(&finding.title_key).is_some());
        assert!(lookup_copy(&finding.rationale_key).is_some());
    }
    Ok(())
}

#[test]
fn dark_tilt_rule_triggers_when_below_low_threshold() -> Result<(), MixAdvisorError> {
    let mut s = balanced_snapshot("pad_warm");
    s.spectral_tilt_db_per_oct = -9.5;

    let report = evaluate_whitebox_mix_advisor(&[s], &default_rule_thresholds(), &BTreeMap::new())?;

    assert_eq!(report.findings.len(), 1);
    assert!(
        report.findings[0]
            .finding_id
            .ends_with(RULE_SPECTRAL_TILT_DARK)
    );
    assert!(report.findings[0].proposed_deltas[0].suggested_value > 0.0);
    Ok(())
}

#[test]
fn deterministic_across_one_hundred_runs() -> Result<(), MixAdvisorError> {
    let mut s1 = balanced_snapshot("drums");
    s1.true_peak_dbfs = 0.2;
    s1.crest_factor_db = 4.0;
    let mut s2 = balanced_snapshot("vocal");
    s2.sibilance_ratio_db = -2.0;
    s2.spectral_tilt_db_per_oct = -1.0;

    let thresholds = default_rule_thresholds();
    let params = BTreeMap::new();
    let baseline_json = encode_advisor_report_json(&evaluate_whitebox_mix_advisor(
        &[s1.clone(), s2.clone()],
        &thresholds,
        &params,
    )?)?;

    for _ in 0..100 {
        let report =
            evaluate_whitebox_mix_advisor(&[s1.clone(), s2.clone()], &thresholds, &params)?;
        let json = encode_advisor_report_json(&report)?;
        assert_eq!(json, baseline_json);
    }
    Ok(())
}

#[test]
fn non_finite_features_are_sanitized_without_poisoning_order() -> Result<(), MixAdvisorError> {
    let mut s = balanced_snapshot("noisy");
    s.spectral_tilt_db_per_oct = f32::NAN;
    s.masking_index = f32::INFINITY;
    s.low_band_correlation = f32::NEG_INFINITY;
    s.crest_factor_db = f32::NAN;
    s.sibilance_ratio_db = f32::INFINITY;
    s.max_resonance_prominence_db = f32::NAN;
    s.resonance_freq_hz = f32::INFINITY;
    s.true_peak_dbfs = f32::NAN;
    s.band_energies_db = [f32::NAN; 8];

    let clean = sanitize_feature_snapshot(&s);
    assert!(clean.spectral_tilt_db_per_oct.is_finite());
    assert!(clean.masking_index.is_finite());
    assert!(clean.low_band_correlation.is_finite());
    assert!(clean.true_peak_dbfs.is_finite());
    for band in clean.band_energies_db {
        assert!(band.is_finite());
    }

    let report = evaluate_whitebox_mix_advisor(&[s], &default_rule_thresholds(), &BTreeMap::new())?;
    for finding in &report.findings {
        for ev in &finding.evidence {
            assert!(ev.measured_value.is_finite());
            assert!(ev.deviation.is_finite());
        }
    }
    Ok(())
}

#[test]
fn invalid_sample_rate_returns_error() {
    let mut s = balanced_snapshot("bad_sr");
    s.sample_rate_hz = 0;
    let err = evaluate_whitebox_mix_advisor(&[s], &default_rule_thresholds(), &BTreeMap::new());
    assert_eq!(err, Err(MixAdvisorError::InvalidSampleRate(0)));
}

#[test]
fn non_finite_threshold_returns_error() {
    let mut thresholds = default_rule_thresholds();
    thresholds.masking_warn_threshold = f32::NAN;
    let err =
        evaluate_whitebox_mix_advisor(&[balanced_snapshot("trk")], &thresholds, &BTreeMap::new());
    assert!(matches!(err, Err(MixAdvisorError::NonFiniteFeature { .. })));
}

#[test]
fn max_findings_limit_truncates_and_counts_suppressed() -> Result<(), MixAdvisorError> {
    let mut snapshots = Vec::new();
    for idx in 0..20 {
        let mut s = balanced_snapshot(&format!("track_{idx:02}"));
        s.true_peak_dbfs = 0.5;
        s.low_band_correlation = -0.3;
        s.masking_index = 0.9;
        s.crest_factor_db = 3.0;
        s.sibilance_ratio_db = 0.0;
        snapshots.push(s);
    }

    let report =
        evaluate_whitebox_mix_advisor(&snapshots, &default_rule_thresholds(), &BTreeMap::new())?;

    assert_eq!(report.findings.len(), MAX_DIAGNOSTIC_FINDINGS);
    assert!(report.suppressed_count >= 100 - MAX_DIAGNOSTIC_FINDINGS);
    Ok(())
}

#[test]
fn conflict_suppression_marks_suppressed_by() -> Result<(), MixAdvisorError> {
    let mut s = balanced_snapshot("lead_vox");
    s.spectral_tilt_db_per_oct = -0.5;
    s.sibilance_ratio_db = -1.0;

    let report = evaluate_whitebox_mix_advisor(&[s], &default_rule_thresholds(), &BTreeMap::new())?;

    let bright = report
        .findings
        .iter()
        .find(|f| f.finding_id.ends_with(RULE_SPECTRAL_TILT_BRIGHT));
    assert!(bright.is_some());
    if let Some(finding) = bright {
        assert_eq!(
            finding.suppressed_by.as_deref(),
            Some(RULE_SIBILANCE_CONTROL)
        );
    }
    assert!(report.suppressed_count >= 1);

    let mut s2 = balanced_snapshot("bass");
    s2.spectral_tilt_db_per_oct = -10.0;
    s2.true_peak_dbfs = 0.5;
    let report2 =
        evaluate_whitebox_mix_advisor(&[s2], &default_rule_thresholds(), &BTreeMap::new())?;
    let dark = report2
        .findings
        .iter()
        .find(|f| f.finding_id.ends_with(RULE_SPECTRAL_TILT_DARK));
    assert!(dark.is_some());
    if let Some(finding) = dark {
        assert_eq!(finding.suppressed_by.as_deref(), Some(RULE_HEADROOM_SAFETY));
    }
    Ok(())
}

#[test]
fn proposed_deltas_read_current_params_and_clamp_ranges() -> Result<(), MixAdvisorError> {
    let mut s = balanced_snapshot("mix_bus");
    s.true_peak_dbfs = 1.5;

    let mut params = BTreeMap::new();
    params.insert("mix_bus:output:trim_db".to_owned(), -22.5);

    let report = evaluate_whitebox_mix_advisor(&[s], &default_rule_thresholds(), &params)?;
    assert_eq!(report.findings.len(), 1);
    let delta = &report.findings[0].proposed_deltas[0];
    assert_eq!(delta.current_value, -22.5);
    assert!(delta.suggested_value >= delta.min_value);
    assert!(delta.suggested_value <= delta.max_value);
    Ok(())
}

#[test]
fn confidence_bps_always_clamped_for_extreme_values() -> Result<(), MixAdvisorError> {
    let mut s = balanced_snapshot("extreme");
    s.true_peak_dbfs = 120.0;
    s.low_band_correlation = -1.0;
    s.masking_index = 1.0;
    s.crest_factor_db = 0.0;
    s.sibilance_ratio_db = 40.0;
    s.max_resonance_prominence_db = 60.0;

    let report = evaluate_whitebox_mix_advisor(&[s], &default_rule_thresholds(), &BTreeMap::new())?;
    assert!(!report.findings.is_empty());
    for finding in &report.findings {
        assert!(finding.confidence_bps <= 10_000);
    }
    Ok(())
}

#[test]
fn json_round_trip_is_lossless_and_byte_identical() -> Result<(), MixAdvisorError> {
    let mut s = balanced_snapshot("guitar");
    s.max_resonance_prominence_db = 12.0;
    s.resonance_freq_hz = 2400.0;
    s.masking_index = 0.72;

    let report = evaluate_whitebox_mix_advisor(&[s], &default_rule_thresholds(), &BTreeMap::new())?;
    let encoded_first = encode_advisor_report_json(&report)?;
    let decoded = decode_advisor_report_json(&encoded_first)?;
    let encoded_second = encode_advisor_report_json(&decoded)?;

    assert_eq!(report, decoded);
    assert_eq!(encoded_first, encoded_second);
    Ok(())
}

#[test]
fn decode_rejects_schema_mismatch_and_invalid_json() {
    let bad_schema = MixAdvisorReport {
        schema_version: WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION + 1,
        ruleset_version: "9.9.9".to_owned(),
        analyzed_tracks: Vec::new(),
        findings: Vec::new(),
        suppressed_count: 0,
        rule_hit_counts: BTreeMap::new(),
    };
    let encode_err = encode_advisor_report_json(&bad_schema);
    assert!(matches!(
        encode_err,
        Err(MixAdvisorError::SchemaMismatch { .. })
    ));

    let raw = format!(
        "{{\"schema_version\":{},\"ruleset_version\":\"0\",\"analyzed_tracks\":[],\"findings\":[],\"suppressed_count\":0,\"rule_hit_counts\":{{}}}}",
        WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION + 5
    );
    let decode_err = decode_advisor_report_json(&raw);
    assert!(matches!(
        decode_err,
        Err(MixAdvisorError::SchemaMismatch { .. })
    ));

    let corrupt_err = decode_advisor_report_json("{not valid json");
    assert!(matches!(corrupt_err, Err(MixAdvisorError::CodecError(_))));
}

#[test]
fn sorting_and_copy_catalog_satisfy_contracts() -> Result<(), MixAdvisorError> {
    let mut s = balanced_snapshot("bus_a");
    s.true_peak_dbfs = 0.8;
    s.low_band_correlation = -0.5;
    s.masking_index = 0.65;
    s.crest_factor_db = 6.0;

    let report = evaluate_whitebox_mix_advisor(&[s], &default_rule_thresholds(), &BTreeMap::new())?;

    for window in report.findings.windows(2) {
        let a = &window[0];
        let b = &window[1];
        let ord = b
            .priority_score
            .cmp(&a.priority_score)
            .then_with(|| b.severity.cmp(&a.severity))
            .then_with(|| b.confidence_bps.cmp(&a.confidence_bps))
            .then_with(|| a.finding_id.cmp(&b.finding_id));
        assert!(ord != std::cmp::Ordering::Greater);
    }

    assert!(!UI_COPY_CATALOG.is_empty());
    for (_, text) in UI_COPY_CATALOG {
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
    assert!(!category_label(DiagnosticCategory::HeadroomSafety).is_empty());
    assert!(!severity_label(DiagnosticSeverity::Critical).is_empty());
    Ok(())
}
