#[path = "../src/whitebox_mix_analyzer/mod.rs"]
mod whitebox_mix_analyzer;

use std::cmp::Ordering;
use std::collections::BTreeMap;

use whitebox_mix_analyzer::{
    AcousticFeatureSnapshot, DiagnosticCategory, DiagnosticFinding, DiagnosticSeverity,
    MAX_DIAGNOSTIC_FINDINGS, MixAdvisorError, MixAdvisorReport, RULE_DYNAMIC_RANGE,
    RULE_FREQUENCY_MASKING, RULE_HEADROOM_SAFETY, RULE_LOW_END_MONO, RULE_RESONANCE_PEAK,
    RULE_SIBILANCE_CONTROL, RULE_SPECTRAL_TILT_BRIGHT, RULE_SPECTRAL_TILT_DARK, UI_COPY_CATALOG,
    WHITEBOX_MIX_ADVISOR_RULESET_VERSION, WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION,
    WHITEBOX_MIX_ADVISOR_STORAGE_KEY, category_label, decode_advisor_report_json,
    default_rule_thresholds, encode_advisor_report_json, evaluate_whitebox_mix_advisor,
    finite_or_default, lookup_copy, sanitize_feature_snapshot, severity_label,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256_hex(input: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut data = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    data.push(0x80);
    while (data.len() % 64) != 56 {
        data.push(0x00);
    }
    data.extend_from_slice(&bit_len.to_be_bytes());

    let mut offset = 0usize;
    while offset < data.len() {
        let mut w = [0u32; 64];
        let mut i = 0usize;
        while i < 16 {
            let base = offset + i * 4;
            w[i] = u32::from_be_bytes([data[base], data[base + 1], data[base + 2], data[base + 3]]);
            i += 1;
        }
        while i < 64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
            i += 1;
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        let mut j = 0usize;
        while j < 64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[j])
                .wrapping_add(w[j]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
            j += 1;
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
        offset += 64;
    }

    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

fn balanced_snapshot(track_id: &str) -> AcousticFeatureSnapshot {
    AcousticFeatureSnapshot {
        track_id: track_id.to_owned(),
        sample_rate_hz: 48_000,
        spectral_tilt_db_per_oct: -4.25,
        low_mid_ratio_db: 0.0,
        masking_index: 0.25,
        crest_factor_db: 12.0,
        low_band_correlation: 0.90,
        sibilance_ratio_db: -15.0,
        max_resonance_prominence_db: 2.5,
        resonance_freq_hz: 1_000.0,
        true_peak_dbfs: -3.0,
        integrated_lufs: -14.0,
        band_energies_db: [-18.0, -16.0, -15.0, -16.0, -18.0, -20.0, -22.0, -25.0],
    }
}

fn find_rule<'a>(report: &'a MixAdvisorReport, rule_id: &str) -> Option<&'a DiagnosticFinding> {
    report
        .findings
        .iter()
        .find(|item| item.finding_id.ends_with(rule_id))
}

#[test]
fn empty_input_and_exact_thresholds_produce_zero_findings() -> TestResult {
    let thresholds = default_rule_thresholds();
    let params = BTreeMap::new();

    let empty_report = evaluate_whitebox_mix_advisor(&[], &thresholds, &params)?;
    assert_eq!(empty_report.schema_version, WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION);
    assert_eq!(
        empty_report.ruleset_version,
        WHITEBOX_MIX_ADVISOR_RULESET_VERSION
    );
    assert_eq!(WHITEBOX_MIX_ADVISOR_STORAGE_KEY, "whitebox_mix_advisor_v1");
    assert!(empty_report.analyzed_tracks.is_empty());
    assert!(empty_report.findings.is_empty());
    assert_eq!(empty_report.suppressed_count, 0);
    assert!(empty_report.rule_hit_counts.is_empty());

    let empty_json = encode_advisor_report_json(&empty_report)?;
    let decoded_empty = decode_advisor_report_json(&empty_json)?;
    assert_eq!(decoded_empty, empty_report);

    let boundary = AcousticFeatureSnapshot {
        track_id: "exact_boundary".to_owned(),
        sample_rate_hz: 8_000,
        spectral_tilt_db_per_oct: thresholds.tilt_high_db_per_oct,
        low_mid_ratio_db: 0.0,
        masking_index: thresholds.masking_warn_threshold,
        crest_factor_db: thresholds.crest_min_db,
        low_band_correlation: thresholds.low_corr_warn_threshold,
        sibilance_ratio_db: thresholds.sibilance_warn_db,
        max_resonance_prominence_db: thresholds.resonance_warn_db,
        resonance_freq_hz: 20.0,
        true_peak_dbfs: thresholds.true_peak_ceiling_dbfs,
        integrated_lufs: -14.0,
        band_energies_db: [-20.0; 8],
    };
    let boundary_report = evaluate_whitebox_mix_advisor(&[boundary], &thresholds, &params)?;
    assert!(boundary_report.findings.is_empty());
    assert_eq!(boundary_report.suppressed_count, 0);

    let mut low_tilt_boundary = balanced_snapshot("low_tilt_exact");
    low_tilt_boundary.sample_rate_hz = 384_000;
    low_tilt_boundary.spectral_tilt_db_per_oct = thresholds.tilt_low_db_per_oct;
    low_tilt_boundary.resonance_freq_hz = 20_000.0;
    let low_tilt_report =
        evaluate_whitebox_mix_advisor(&[low_tilt_boundary], &thresholds, &params)?;
    assert!(low_tilt_report.findings.is_empty());

    Ok(())
}

#[test]
fn spectral_dynamic_and_phase_rules_score_severity_and_confidence() -> TestResult {
    let thresholds = default_rule_thresholds();
    let params = BTreeMap::new();

    let mut mild = balanced_snapshot("mild_bus");
    mild.spectral_tilt_db_per_oct = -1.0;
    mild.masking_index = 0.65;
    mild.crest_factor_db = 5.5;
    mild.low_band_correlation = 0.25;
    mild.sibilance_ratio_db = -4.0;
    mild.max_resonance_prominence_db = 10.0;
    mild.true_peak_dbfs = -0.5;

    let mild_report = evaluate_whitebox_mix_advisor(&[mild], &thresholds, &params)?;
    assert_eq!(mild_report.findings.len(), 7);
    assert_eq!(
        find_rule(&mild_report, RULE_SPECTRAL_TILT_BRIGHT).map(|f| f.severity),
        Some(DiagnosticSeverity::Notice)
    );
    assert_eq!(
        find_rule(&mild_report, RULE_FREQUENCY_MASKING).map(|f| f.severity),
        Some(DiagnosticSeverity::Notice)
    );
    assert_eq!(
        find_rule(&mild_report, RULE_DYNAMIC_RANGE).map(|f| f.severity),
        Some(DiagnosticSeverity::Notice)
    );
    assert_eq!(
        find_rule(&mild_report, RULE_LOW_END_MONO).map(|f| f.severity),
        Some(DiagnosticSeverity::Warning)
    );
    assert_eq!(
        find_rule(&mild_report, RULE_SIBILANCE_CONTROL).map(|f| f.severity),
        Some(DiagnosticSeverity::Notice)
    );
    assert_eq!(
        find_rule(&mild_report, RULE_RESONANCE_PEAK).map(|f| f.severity),
        Some(DiagnosticSeverity::Notice)
    );
    assert_eq!(
        find_rule(&mild_report, RULE_HEADROOM_SAFETY).map(|f| f.severity),
        Some(DiagnosticSeverity::Warning)
    );

    let mut severe = balanced_snapshot("severe_bus");
    severe.spectral_tilt_db_per_oct = 1.5;
    severe.masking_index = 0.85;
    severe.crest_factor_db = 3.0;
    severe.low_band_correlation = -0.25;
    severe.sibilance_ratio_db = -1.5;
    severe.max_resonance_prominence_db = 13.0;
    severe.resonance_freq_hz = 3_150.0;
    severe.true_peak_dbfs = 0.2;

    let severe_report = evaluate_whitebox_mix_advisor(&[severe], &thresholds, &params)?;
    assert_eq!(
        find_rule(&severe_report, RULE_SPECTRAL_TILT_BRIGHT).map(|f| f.severity),
        Some(DiagnosticSeverity::Warning)
    );
    assert_eq!(
        find_rule(&severe_report, RULE_FREQUENCY_MASKING).map(|f| f.severity),
        Some(DiagnosticSeverity::Warning)
    );
    assert_eq!(
        find_rule(&severe_report, RULE_DYNAMIC_RANGE).map(|f| f.severity),
        Some(DiagnosticSeverity::Warning)
    );
    assert_eq!(
        find_rule(&severe_report, RULE_LOW_END_MONO).map(|f| f.severity),
        Some(DiagnosticSeverity::Critical)
    );
    assert_eq!(
        find_rule(&severe_report, RULE_SIBILANCE_CONTROL).map(|f| f.severity),
        Some(DiagnosticSeverity::Warning)
    );
    assert_eq!(
        find_rule(&severe_report, RULE_RESONANCE_PEAK).map(|f| f.severity),
        Some(DiagnosticSeverity::Warning)
    );
    assert_eq!(
        find_rule(&severe_report, RULE_HEADROOM_SAFETY).map(|f| f.severity),
        Some(DiagnosticSeverity::Critical)
    );

    let head_sev = find_rule(&severe_report, RULE_HEADROOM_SAFETY);
    let head_mild = find_rule(&mild_report, RULE_HEADROOM_SAFETY);
    assert!(head_sev.map(|f| f.priority_score) > head_mild.map(|f| f.priority_score));
    assert!(head_sev.map(|f| f.confidence_bps) > head_mild.map(|f| f.confidence_bps));
    assert_eq!(severe_report.findings[0].category, DiagnosticCategory::HeadroomSafety);
    assert_eq!(severe_report.findings[1].category, DiagnosticCategory::LowEndMono);

    let mut dark_mild = balanced_snapshot("dark_mild");
    dark_mild.spectral_tilt_db_per_oct = -8.0;
    let dark_mild_report = evaluate_whitebox_mix_advisor(&[dark_mild], &thresholds, &params)?;
    assert_eq!(
        find_rule(&dark_mild_report, RULE_SPECTRAL_TILT_DARK).map(|f| f.severity),
        Some(DiagnosticSeverity::Notice)
    );

    let mut dark_warn = balanced_snapshot("dark_warn");
    dark_warn.spectral_tilt_db_per_oct = -10.5;
    let dark_warn_report = evaluate_whitebox_mix_advisor(&[dark_warn], &thresholds, &params)?;
    assert_eq!(
        find_rule(&dark_warn_report, RULE_SPECTRAL_TILT_DARK).map(|f| f.severity),
        Some(DiagnosticSeverity::Warning)
    );

    for window in severe_report.findings.windows(2) {
        let a = &window[0];
        let b = &window[1];
        let ord = b
            .priority_score
            .cmp(&a.priority_score)
            .then_with(|| b.severity.cmp(&a.severity))
            .then_with(|| b.confidence_bps.cmp(&a.confidence_bps))
            .then_with(|| a.finding_id.cmp(&b.finding_id));
        assert_ne!(ord, Ordering::Greater);
    }

    Ok(())
}

#[test]
fn conflict_suppression_param_deltas_and_copy_catalog_contracts() -> TestResult {
    let thresholds = default_rule_thresholds();

    let mut vocal = balanced_snapshot("vocal_lead");
    vocal.spectral_tilt_db_per_oct = -0.5;
    vocal.sibilance_ratio_db = -2.0;

    let mut sub = balanced_snapshot("sub_bass");
    sub.spectral_tilt_db_per_oct = -11.0;
    sub.true_peak_dbfs = 0.5;
    sub.max_resonance_prominence_db = 14.0;
    sub.resonance_freq_hz = 180.0;

    let mut params = BTreeMap::new();
    params.insert("vocal_lead:eq_main:high_shelf_db".to_owned(), 2.0);
    params.insert("vocal_lead:deesser:reduction_db".to_owned(), 10.0);
    params.insert("sub_bass:output:trim_db".to_owned(), -23.0);
    params.insert("sub_bass:eq_notch:gain_db".to_owned(), -17.0);

    let report = evaluate_whitebox_mix_advisor(&[vocal, sub], &thresholds, &params)?;
    assert_eq!(report.suppressed_count, 2);

    let bright = report
        .findings
        .iter()
        .find(|f| f.finding_id == format!("vocal_lead:{RULE_SPECTRAL_TILT_BRIGHT}"));
    assert_eq!(
        bright.and_then(|f| f.suppressed_by.as_deref()),
        Some(RULE_SIBILANCE_CONTROL)
    );

    let dark = report
        .findings
        .iter()
        .find(|f| f.finding_id == format!("sub_bass:{RULE_SPECTRAL_TILT_DARK}"));
    assert_eq!(
        dark.and_then(|f| f.suppressed_by.as_deref()),
        Some(RULE_HEADROOM_SAFETY)
    );

    for finding in &report.findings {
        assert!(lookup_copy(&finding.title_key).is_some());
        assert!(lookup_copy(&finding.rationale_key).is_some());
        for ev in &finding.evidence {
            assert!(lookup_copy(&ev.explanation_key).is_some());
        }
        for delta in &finding.proposed_deltas {
            assert!(delta.current_value >= delta.min_value);
            assert!(delta.current_value <= delta.max_value);
            assert!(delta.suggested_value >= delta.min_value);
            assert!(delta.suggested_value <= delta.max_value);
        }
    }

    let trim_delta = report
        .findings
        .iter()
        .find(|f| f.finding_id == format!("sub_bass:{RULE_HEADROOM_SAFETY}"))
        .and_then(|f| f.proposed_deltas.first());
    assert_eq!(trim_delta.map(|d| d.suggested_value), Some(-24.0));

    let categories = [
        DiagnosticCategory::SpectralBalance,
        DiagnosticCategory::LowEndMono,
        DiagnosticCategory::FrequencyMasking,
        DiagnosticCategory::DynamicRange,
        DiagnosticCategory::SibilanceControl,
        DiagnosticCategory::ResonancePeak,
        DiagnosticCategory::HeadroomSafety,
    ];
    for cat in categories {
        assert!(!category_label(cat).is_empty());
    }
    let severities = [
        DiagnosticSeverity::Info,
        DiagnosticSeverity::Notice,
        DiagnosticSeverity::Warning,
        DiagnosticSeverity::Critical,
    ];
    for sev in severities {
        assert!(!severity_label(sev).is_empty());
    }
    assert!(!UI_COPY_CATALOG.is_empty());
    assert_eq!(lookup_copy("nonexistent.copy.key"), None);

    Ok(())
}

#[test]
fn deterministic_sha256_fingerprint_across_runs_and_round_trips() -> TestResult {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    let mut t1 = balanced_snapshot("kick");
    t1.low_band_correlation = -0.15;
    t1.true_peak_dbfs = 0.3;

    let mut t2 = balanced_snapshot("vocal");
    t2.sibilance_ratio_db = -1.2;
    t2.spectral_tilt_db_per_oct = -0.4;
    t2.masking_index = 0.82;

    let mut t3 = balanced_snapshot("synth");
    t3.max_resonance_prominence_db = 15.0;
    t3.resonance_freq_hz = 2_400.0;
    t3.crest_factor_db = 4.2;

    let thresholds = default_rule_thresholds();
    let params = BTreeMap::new();
    let baseline_report =
        evaluate_whitebox_mix_advisor(&[t1.clone(), t2.clone(), t3.clone()], &thresholds, &params)?;
    let baseline_json = encode_advisor_report_json(&baseline_report)?;
    let baseline_sha = sha256_hex(baseline_json.as_bytes());
    assert_eq!(baseline_sha.len(), 64);

    for _ in 0..32 {
        let report = evaluate_whitebox_mix_advisor(
            &[t1.clone(), t2.clone(), t3.clone()],
            &thresholds,
            &params,
        )?;
        let encoded = encode_advisor_report_json(&report)?;
        assert_eq!(sha256_hex(encoded.as_bytes()), baseline_sha);
        let decoded = decode_advisor_report_json(&encoded)?;
        let reencoded = encode_advisor_report_json(&decoded)?;
        assert_eq!(sha256_hex(reencoded.as_bytes()), baseline_sha);
    }

    let mut modified_t1 = t1;
    modified_t1.true_peak_dbfs = 0.4;
    let changed_report = evaluate_whitebox_mix_advisor(&[modified_t1, t2, t3], &thresholds, &params)?;
    let changed_json = encode_advisor_report_json(&changed_report)?;
    let changed_sha = sha256_hex(changed_json.as_bytes());
    assert_ne!(changed_sha, baseline_sha);

    Ok(())
}

#[test]
fn extreme_values_sanitization_and_validation_boundaries() -> TestResult {
    assert_eq!(finite_or_default(f32::NAN, -4.25), -4.25);
    assert_eq!(finite_or_default(f32::INFINITY, 1.0), 1.0);
    assert_eq!(finite_or_default(f32::NEG_INFINITY, 2.0), 2.0);
    assert_eq!(finite_or_default(3.5, 0.0), 3.5);

    let poisoned = AcousticFeatureSnapshot {
        track_id: "poisoned".to_owned(),
        sample_rate_hz: 44_100,
        spectral_tilt_db_per_oct: f32::NAN,
        low_mid_ratio_db: f32::NEG_INFINITY,
        masking_index: 9.5,
        crest_factor_db: -50.0,
        low_band_correlation: -8.0,
        sibilance_ratio_db: f32::INFINITY,
        max_resonance_prominence_db: -12.0,
        resonance_freq_hz: 999_999.0,
        true_peak_dbfs: f32::NAN,
        integrated_lufs: f32::INFINITY,
        band_energies_db: [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -10.0, 0.0, -5.0, f32::NAN, -20.0],
    };

    let clean = sanitize_feature_snapshot(&poisoned);
    assert_eq!(clean.spectral_tilt_db_per_oct, -4.25);
    assert_eq!(clean.low_mid_ratio_db, 0.0);
    assert_eq!(clean.masking_index, 1.0);
    assert_eq!(clean.crest_factor_db, 0.0);
    assert_eq!(clean.low_band_correlation, -1.0);
    assert_eq!(clean.sibilance_ratio_db, -18.0);
    assert_eq!(clean.max_resonance_prominence_db, 0.0);
    assert_eq!(clean.resonance_freq_hz, 20_000.0);
    assert_eq!(clean.true_peak_dbfs, -6.0);
    assert_eq!(clean.integrated_lufs, -14.0);
    assert_eq!(clean.band_energies_db[0], -90.0);
    assert_eq!(clean.band_energies_db[1], -90.0);
    assert_eq!(clean.band_energies_db[2], -90.0);
    assert_eq!(clean.band_energies_db[3], -10.0);

    let thresholds = default_rule_thresholds();
    let params = BTreeMap::new();
    for bad_sr in [0u32, 7_999u32, 384_001u32, u32::MAX] {
        let mut s = balanced_snapshot("bad_sr");
        s.sample_rate_hz = bad_sr;
        assert_eq!(
            evaluate_whitebox_mix_advisor(&[s], &thresholds, &params),
            Err(MixAdvisorError::InvalidSampleRate(bad_sr))
        );
    }

    let threshold_checks = [
        ("tilt_low_db_per_oct", 0u8),
        ("tilt_high_db_per_oct", 1u8),
        ("masking_warn_threshold", 2u8),
        ("low_corr_warn_threshold", 3u8),
        ("crest_min_db", 4u8),
        ("sibilance_warn_db", 5u8),
        ("resonance_warn_db", 6u8),
        ("true_peak_ceiling_dbfs", 7u8),
    ];
    for (field_name, idx) in threshold_checks {
        let mut bad_thresholds = default_rule_thresholds();
        match idx {
            0 => bad_thresholds.tilt_low_db_per_oct = f32::NAN,
            1 => bad_thresholds.tilt_high_db_per_oct = f32::INFINITY,
            2 => bad_thresholds.masking_warn_threshold = f32::NEG_INFINITY,
            3 => bad_thresholds.low_corr_warn_threshold = f32::NAN,
            4 => bad_thresholds.crest_min_db = f32::INFINITY,
            5 => bad_thresholds.sibilance_warn_db = f32::NEG_INFINITY,
            6 => bad_thresholds.resonance_warn_db = f32::NAN,
            _ => bad_thresholds.true_peak_ceiling_dbfs = f32::INFINITY,
        }
        assert_eq!(
            evaluate_whitebox_mix_advisor(&[], &bad_thresholds, &params),
            Err(MixAdvisorError::NonFiniteFeature {
                track_id: "thresholds".to_owned(),
                field: field_name.to_owned(),
            })
        );
    }

    let mut overflow_tracks = Vec::new();
    for idx in 0..16 {
        let mut s = balanced_snapshot(&format!("trk_{idx:02}"));
        s.true_peak_dbfs = 50.0;
        s.low_band_correlation = -1.0;
        s.masking_index = 1.0;
        s.crest_factor_db = 0.0;
        s.sibilance_ratio_db = 20.0;
        s.max_resonance_prominence_db = 40.0;
        overflow_tracks.push(s);
    }
    let overflow_report = evaluate_whitebox_mix_advisor(&overflow_tracks, &thresholds, &params)?;
    assert_eq!(overflow_report.findings.len(), MAX_DIAGNOSTIC_FINDINGS);
    assert!(overflow_report.suppressed_count >= 96 - MAX_DIAGNOSTIC_FINDINGS);
    assert_eq!(
        overflow_report.rule_hit_counts.get(RULE_HEADROOM_SAFETY),
        Some(&16)
    );
    for finding in &overflow_report.findings {
        assert!(finding.confidence_bps <= 10_000);
    }

    let mut oversized_report = overflow_report.clone();
    oversized_report.findings.push(overflow_report.findings[0].clone());
    assert_eq!(
        encode_advisor_report_json(&oversized_report),
        Err(MixAdvisorError::FindingLimitExceeded {
            max: MAX_DIAGNOSTIC_FINDINGS,
            actual: MAX_DIAGNOSTIC_FINDINGS + 1,
        })
    );

    let mut wrong_schema = empty_report_for_codec();
    wrong_schema.schema_version = WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION + 1;
    assert_eq!(
        encode_advisor_report_json(&wrong_schema),
        Err(MixAdvisorError::SchemaMismatch {
            expected: WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION,
            found: WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION + 1,
        })
    );
    assert!(matches!(
        decode_advisor_report_json("{invalid"),
        Err(MixAdvisorError::CodecError(_))
    ));

    Ok(())
}

fn empty_report_for_codec() -> MixAdvisorReport {
    MixAdvisorReport {
        schema_version: WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION,
        ruleset_version: WHITEBOX_MIX_ADVISOR_RULESET_VERSION.to_owned(),
        analyzed_tracks: Vec::new(),
        findings: Vec::new(),
        suppressed_count: 0,
        rule_hit_counts: BTreeMap::new(),
    }
}
