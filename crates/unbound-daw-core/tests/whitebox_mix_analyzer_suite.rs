#[path = "../src/whitebox_mix_analyzer/mod.rs"]
mod whitebox_mix_analyzer;

use std::cmp::Ordering;
use std::collections::BTreeMap;
use whitebox_mix_analyzer::{
    AcousticFeatureSnapshot, DiagnosticCategory, DiagnosticFinding, DiagnosticSeverity,
    MAX_DIAGNOSTIC_FINDINGS, MixAdvisorError, MixAdvisorReport, MixAdvisorRuleThresholds,
    RULE_DYNAMIC_RANGE, RULE_FREQUENCY_MASKING, RULE_HEADROOM_SAFETY, RULE_LOW_END_MONO,
    RULE_RESONANCE_PEAK, RULE_SIBILANCE_CONTROL, RULE_SPECTRAL_TILT_BRIGHT,
    RULE_SPECTRAL_TILT_DARK, UI_COPY_CATALOG, WHITEBOX_MIX_ADVISOR_RULESET_VERSION,
    WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION, WHITEBOX_MIX_ADVISOR_STORAGE_KEY, category_label,
    decode_advisor_report_json, default_rule_thresholds, encode_advisor_report_json,
    evaluate_whitebox_mix_advisor, finite_or_default, lookup_copy, sanitize_feature_snapshot,
    severity_label,
};

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for idx in 0..16 {
            let offset = idx * 4;
            w[idx] = u32::from_be_bytes([
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
            ]);
        }
        for idx in 16..64 {
            let s0 =
                w[idx - 15].rotate_right(7) ^ w[idx - 15].rotate_right(18) ^ (w[idx - 15] >> 3);
            let s1 = w[idx - 2].rotate_right(17) ^ w[idx - 2].rotate_right(19) ^ (w[idx - 2] >> 10);
            w[idx] = w[idx - 16]
                .wrapping_add(s0)
                .wrapping_add(w[idx - 7])
                .wrapping_add(s1);
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for idx in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[idx])
                .wrapping_add(w[idx]);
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
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for word in h {
        for byte in word.to_be_bytes() {
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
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

fn find_by_rule<'a>(report: &'a MixAdvisorReport, rule_id: &str) -> Option<&'a DiagnosticFinding> {
    report
        .findings
        .iter()
        .find(|finding| finding.finding_id.ends_with(rule_id))
}

fn dummy_finding(idx: usize) -> DiagnosticFinding {
    DiagnosticFinding {
        finding_id: format!("trk_{idx:03}:{RULE_HEADROOM_SAFETY}"),
        track_id: format!("trk_{idx:03}"),
        category: DiagnosticCategory::HeadroomSafety,
        severity: DiagnosticSeverity::Warning,
        confidence_bps: 7500,
        priority_score: 68_000,
        title_key: "rule.headroom.title".to_owned(),
        rationale_key: "rule.headroom.rationale".to_owned(),
        evidence: Vec::new(),
        proposed_deltas: Vec::new(),
        suppressed_by: None,
    }
}

fn with_threshold(
    mut thresholds: MixAdvisorRuleThresholds,
    index: usize,
    value: f32,
) -> MixAdvisorRuleThresholds {
    match index {
        0 => thresholds.tilt_low_db_per_oct = value,
        1 => thresholds.tilt_high_db_per_oct = value,
        2 => thresholds.masking_warn_threshold = value,
        3 => thresholds.low_corr_warn_threshold = value,
        4 => thresholds.crest_min_db = value,
        5 => thresholds.sibilance_warn_db = value,
        6 => thresholds.resonance_warn_db = value,
        _ => thresholds.true_peak_ceiling_dbfs = value,
    }
    thresholds
}

#[test]
fn sha256_reference_vectors_match_fips_180_4() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn empty_input_returns_clean_versioned_report() -> Result<(), MixAdvisorError> {
    let report = evaluate_whitebox_mix_advisor(&[], &default_rule_thresholds(), &BTreeMap::new())?;
    assert_eq!(report.schema_version, WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION);
    assert_eq!(report.ruleset_version, WHITEBOX_MIX_ADVISOR_RULESET_VERSION);
    assert_eq!(WHITEBOX_MIX_ADVISOR_STORAGE_KEY, "whitebox_mix_advisor_v1");
    assert!(report.analyzed_tracks.is_empty());
    assert!(report.findings.is_empty());
    assert_eq!(report.suppressed_count, 0);
    assert!(report.rule_hit_counts.is_empty());

    let encoded = encode_advisor_report_json(&report)?;
    let decoded = decode_advisor_report_json(&encoded)?;
    assert_eq!(decoded, report);
    assert_eq!(
        sha256_hex(encode_advisor_report_json(&decoded)?.as_bytes()),
        sha256_hex(encoded.as_bytes())
    );
    Ok(())
}

#[test]
fn exact_threshold_boundaries_do_not_trigger_any_rule() -> Result<(), MixAdvisorError> {
    let t = default_rule_thresholds();
    let s_low = AcousticFeatureSnapshot {
        track_id: "boundary_low".to_owned(),
        sample_rate_hz: 44_100,
        spectral_tilt_db_per_oct: t.tilt_low_db_per_oct,
        low_mid_ratio_db: 0.0,
        masking_index: t.masking_warn_threshold,
        crest_factor_db: t.crest_min_db,
        low_band_correlation: t.low_corr_warn_threshold,
        sibilance_ratio_db: t.sibilance_warn_db,
        max_resonance_prominence_db: t.resonance_warn_db,
        resonance_freq_hz: 1000.0,
        true_peak_dbfs: t.true_peak_ceiling_dbfs,
        integrated_lufs: -14.0,
        band_energies_db: [-20.0; 8],
    };
    let mut s_high = s_low.clone();
    s_high.track_id = "boundary_high".to_owned();
    s_high.spectral_tilt_db_per_oct = t.tilt_high_db_per_oct;

    let report = evaluate_whitebox_mix_advisor(&[s_low, s_high], &t, &BTreeMap::new())?;
    assert!(report.findings.is_empty());
    assert_eq!(report.suppressed_count, 0);
    assert!(report.rule_hit_counts.is_empty());
    Ok(())
}

#[test]
fn sample_rate_boundaries_enforce_valid_range() -> Result<(), MixAdvisorError> {
    let thresholds = default_rule_thresholds();
    let params = BTreeMap::new();

    for invalid_sr in [0u32, 1, 7_999, 384_001, u32::MAX] {
        let mut s = balanced_snapshot("sr_invalid");
        s.sample_rate_hz = invalid_sr;
        let res = evaluate_whitebox_mix_advisor(&[s], &thresholds, &params);
        assert_eq!(res, Err(MixAdvisorError::InvalidSampleRate(invalid_sr)));
    }

    for valid_sr in [8_000u32, 44_100, 48_000, 96_000, 192_000, 384_000] {
        let mut s = balanced_snapshot("sr_valid");
        s.sample_rate_hz = valid_sr;
        let report = evaluate_whitebox_mix_advisor(&[s], &thresholds, &params)?;
        assert_eq!(report.findings.len(), 0);
    }
    Ok(())
}

#[test]
fn all_threshold_fields_reject_non_finite_values() {
    let expected_fields = [
        "tilt_low_db_per_oct",
        "tilt_high_db_per_oct",
        "masking_warn_threshold",
        "low_corr_warn_threshold",
        "crest_min_db",
        "sibilance_warn_db",
        "resonance_warn_db",
        "true_peak_ceiling_dbfs",
    ];
    let snapshot = balanced_snapshot("track_a");
    let params = BTreeMap::new();

    for (idx, field_name) in expected_fields.iter().enumerate() {
        for bad_val in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let thresholds = with_threshold(default_rule_thresholds(), idx, bad_val);
            let err = evaluate_whitebox_mix_advisor(
                std::slice::from_ref(&snapshot),
                &thresholds,
                &params,
            );
            assert_eq!(
                err,
                Err(MixAdvisorError::NonFiniteFeature {
                    track_id: "thresholds".to_owned(),
                    field: (*field_name).to_owned(),
                })
            );
        }
    }
}

#[test]
fn spectral_tilt_rules_cover_bright_and_dark_severity_tiers() -> Result<(), MixAdvisorError> {
    let thresholds = default_rule_thresholds();
    let params = BTreeMap::new();

    let mut bright_notice = balanced_snapshot("bright_notice");
    bright_notice.spectral_tilt_db_per_oct = -1.0;
    let mut bright_warn = balanced_snapshot("bright_warn");
    bright_warn.spectral_tilt_db_per_oct = 1.0;
    let mut dark_notice = balanced_snapshot("dark_notice");
    dark_notice.spectral_tilt_db_per_oct = -8.0;
    let mut dark_warn = balanced_snapshot("dark_warn");
    dark_warn.spectral_tilt_db_per_oct = -9.5;

    let report = evaluate_whitebox_mix_advisor(
        &[bright_notice, bright_warn, dark_notice, dark_warn],
        &thresholds,
        &params,
    )?;

    assert_eq!(report.findings.len(), 4);
    let bn = find_by_rule(
        &report,
        &format!("bright_notice:{RULE_SPECTRAL_TILT_BRIGHT}"),
    );
    let bw = find_by_rule(&report, &format!("bright_warn:{RULE_SPECTRAL_TILT_BRIGHT}"));
    let dn = find_by_rule(&report, &format!("dark_notice:{RULE_SPECTRAL_TILT_DARK}"));
    let dw = find_by_rule(&report, &format!("dark_warn:{RULE_SPECTRAL_TILT_DARK}"));

    assert_eq!(bn.map(|f| f.severity), Some(DiagnosticSeverity::Notice));
    assert_eq!(bw.map(|f| f.severity), Some(DiagnosticSeverity::Warning));
    assert_eq!(dn.map(|f| f.severity), Some(DiagnosticSeverity::Notice));
    assert_eq!(dw.map(|f| f.severity), Some(DiagnosticSeverity::Warning));

    assert!(bn.is_some_and(|f| f.proposed_deltas[0].suggested_value < 0.0));
    assert!(dn.is_some_and(|f| f.proposed_deltas[0].suggested_value > 0.0));
    assert!(
        bw.map(|f| f.confidence_bps).unwrap_or(0) > bn.map(|f| f.confidence_bps).unwrap_or(10_000)
    );
    Ok(())
}

#[test]
fn low_end_phase_dynamic_masking_and_peak_scoring_tiers() -> Result<(), MixAdvisorError> {
    let thresholds = default_rule_thresholds();
    let params = BTreeMap::new();

    let mut phase_warn = balanced_snapshot("phase_warn");
    phase_warn.low_band_correlation = 0.25;
    let mut phase_crit = balanced_snapshot("phase_crit");
    phase_crit.low_band_correlation = -0.15;

    let mut mask_notice = balanced_snapshot("mask_notice");
    mask_notice.masking_index = 0.65;
    let mut mask_warn = balanced_snapshot("mask_warn");
    mask_warn.masking_index = 0.82;

    let mut dyn_notice = balanced_snapshot("dyn_notice");
    dyn_notice.crest_factor_db = 5.5;
    let mut dyn_warn = balanced_snapshot("dyn_warn");
    dyn_warn.crest_factor_db = 3.5;

    let mut sib_notice = balanced_snapshot("sib_notice");
    sib_notice.sibilance_ratio_db = -4.0;
    let mut sib_warn = balanced_snapshot("sib_warn");
    sib_warn.sibilance_ratio_db = -1.5;

    let mut reso_notice = balanced_snapshot("reso_notice");
    reso_notice.max_resonance_prominence_db = 10.0;
    reso_notice.resonance_freq_hz = 2500.0;
    let mut reso_warn = balanced_snapshot("reso_warn");
    reso_warn.max_resonance_prominence_db = 13.0;
    reso_warn.resonance_freq_hz = 4000.0;

    let mut peak_warn = balanced_snapshot("peak_warn");
    peak_warn.true_peak_dbfs = -0.4;
    let mut peak_crit = balanced_snapshot("peak_crit");
    peak_crit.true_peak_dbfs = 0.2;

    let report = evaluate_whitebox_mix_advisor(
        &[
            phase_warn,
            phase_crit,
            mask_notice,
            mask_warn,
            dyn_notice,
            dyn_warn,
            sib_notice,
            sib_warn,
            reso_notice,
            reso_warn,
            peak_warn,
            peak_crit,
        ],
        &thresholds,
        &params,
    )?;

    assert_eq!(report.findings.len(), 12);

    assert_eq!(
        find_by_rule(&report, &format!("phase_warn:{RULE_LOW_END_MONO}")).map(|f| f.severity),
        Some(DiagnosticSeverity::Warning)
    );
    assert_eq!(
        find_by_rule(&report, &format!("phase_crit:{RULE_LOW_END_MONO}")).map(|f| f.severity),
        Some(DiagnosticSeverity::Critical)
    );
    assert_eq!(
        find_by_rule(&report, &format!("mask_notice:{RULE_FREQUENCY_MASKING}")).map(|f| f.severity),
        Some(DiagnosticSeverity::Notice)
    );
    assert_eq!(
        find_by_rule(&report, &format!("mask_warn:{RULE_FREQUENCY_MASKING}")).map(|f| f.severity),
        Some(DiagnosticSeverity::Warning)
    );
    assert_eq!(
        find_by_rule(&report, &format!("dyn_notice:{RULE_DYNAMIC_RANGE}")).map(|f| f.severity),
        Some(DiagnosticSeverity::Notice)
    );
    assert_eq!(
        find_by_rule(&report, &format!("dyn_warn:{RULE_DYNAMIC_RANGE}")).map(|f| f.severity),
        Some(DiagnosticSeverity::Warning)
    );
    assert_eq!(
        find_by_rule(&report, &format!("sib_notice:{RULE_SIBILANCE_CONTROL}")).map(|f| f.severity),
        Some(DiagnosticSeverity::Notice)
    );
    assert_eq!(
        find_by_rule(&report, &format!("sib_warn:{RULE_SIBILANCE_CONTROL}")).map(|f| f.severity),
        Some(DiagnosticSeverity::Warning)
    );
    assert_eq!(
        find_by_rule(&report, &format!("reso_notice:{RULE_RESONANCE_PEAK}")).map(|f| f.severity),
        Some(DiagnosticSeverity::Notice)
    );
    assert_eq!(
        find_by_rule(&report, &format!("reso_warn:{RULE_RESONANCE_PEAK}")).map(|f| f.severity),
        Some(DiagnosticSeverity::Warning)
    );
    assert_eq!(
        find_by_rule(&report, &format!("peak_warn:{RULE_HEADROOM_SAFETY}")).map(|f| f.severity),
        Some(DiagnosticSeverity::Warning)
    );
    assert_eq!(
        find_by_rule(&report, &format!("peak_crit:{RULE_HEADROOM_SAFETY}")).map(|f| f.severity),
        Some(DiagnosticSeverity::Critical)
    );

    let reso_finding = find_by_rule(&report, &format!("reso_warn:{RULE_RESONANCE_PEAK}"));
    assert_eq!(reso_finding.map(|f| f.proposed_deltas.len()), Some(2));
    assert_eq!(
        reso_finding.map(|f| f.proposed_deltas[0].suggested_value),
        Some(4000.0)
    );

    assert_eq!(report.rule_hit_counts.get(RULE_LOW_END_MONO), Some(&2));
    assert_eq!(report.rule_hit_counts.get(RULE_FREQUENCY_MASKING), Some(&2));
    assert_eq!(report.rule_hit_counts.get(RULE_DYNAMIC_RANGE), Some(&2));
    assert_eq!(report.rule_hit_counts.get(RULE_SIBILANCE_CONTROL), Some(&2));
    assert_eq!(report.rule_hit_counts.get(RULE_RESONANCE_PEAK), Some(&2));
    assert_eq!(report.rule_hit_counts.get(RULE_HEADROOM_SAFETY), Some(&2));

    for window in report.findings.windows(2) {
        let a = &window[0];
        let b = &window[1];
        let ord = b
            .priority_score
            .cmp(&a.priority_score)
            .then_with(|| b.severity.cmp(&a.severity))
            .then_with(|| b.confidence_bps.cmp(&a.confidence_bps))
            .then_with(|| a.finding_id.cmp(&b.finding_id));
        assert!(ord != Ordering::Greater);
    }
    Ok(())
}

#[test]
fn conflict_suppression_is_scoped_per_track() -> Result<(), MixAdvisorError> {
    let mut track_with_headroom = balanced_snapshot("bus_a");
    track_with_headroom.true_peak_dbfs = 0.5;
    track_with_headroom.spectral_tilt_db_per_oct = -9.5;

    let mut clean_dark = balanced_snapshot("pad_b");
    clean_dark.spectral_tilt_db_per_oct = -9.5;

    let mut track_with_sibilance = balanced_snapshot("vox_c");
    track_with_sibilance.sibilance_ratio_db = -1.0;
    track_with_sibilance.spectral_tilt_db_per_oct = -0.5;

    let mut clean_bright = balanced_snapshot("hat_d");
    clean_bright.spectral_tilt_db_per_oct = -0.5;

    let report = evaluate_whitebox_mix_advisor(
        &[
            track_with_headroom,
            clean_dark,
            track_with_sibilance,
            clean_bright,
        ],
        &default_rule_thresholds(),
        &BTreeMap::new(),
    )?;

    assert_eq!(
        find_by_rule(&report, &format!("bus_a:{RULE_SPECTRAL_TILT_DARK}"))
            .and_then(|f| f.suppressed_by.as_deref()),
        Some(RULE_HEADROOM_SAFETY)
    );
    assert_eq!(
        find_by_rule(&report, &format!("pad_b:{RULE_SPECTRAL_TILT_DARK}"))
            .and_then(|f| f.suppressed_by.as_deref()),
        None
    );
    assert_eq!(
        find_by_rule(&report, &format!("vox_c:{RULE_SPECTRAL_TILT_BRIGHT}"))
            .and_then(|f| f.suppressed_by.as_deref()),
        Some(RULE_SIBILANCE_CONTROL)
    );
    assert_eq!(
        find_by_rule(&report, &format!("hat_d:{RULE_SPECTRAL_TILT_BRIGHT}"))
            .and_then(|f| f.suppressed_by.as_deref()),
        None
    );
    assert_eq!(report.suppressed_count, 2);
    Ok(())
}

#[test]
fn deterministic_sha256_fingerprint_across_repeated_and_round_tripped_runs()
-> Result<(), MixAdvisorError> {
    let mut s1 = balanced_snapshot("drums");
    s1.true_peak_dbfs = 0.7;
    s1.crest_factor_db = 3.2;
    s1.low_band_correlation = -0.4;

    let mut s2 = balanced_snapshot("lead_vocal");
    s2.sibilance_ratio_db = -1.2;
    s2.spectral_tilt_db_per_oct = -0.3;
    s2.max_resonance_prominence_db = 14.0;
    s2.resonance_freq_hz = 3150.0;

    let thresholds = default_rule_thresholds();
    let params = BTreeMap::new();

    let base_report =
        evaluate_whitebox_mix_advisor(&[s1.clone(), s2.clone()], &thresholds, &params)?;
    let base_json = encode_advisor_report_json(&base_report)?;
    let base_hash = sha256_hex(base_json.as_bytes());
    assert_eq!(base_hash.len(), 64);

    for _ in 0..64 {
        let report =
            evaluate_whitebox_mix_advisor(&[s1.clone(), s2.clone()], &thresholds, &params)?;
        let json = encode_advisor_report_json(&report)?;
        assert_eq!(sha256_hex(json.as_bytes()), base_hash);
    }

    let decoded = decode_advisor_report_json(&base_json)?;
    let reencoded = encode_advisor_report_json(&decoded)?;
    assert_eq!(sha256_hex(reencoded.as_bytes()), base_hash);

    let mut mutated = s1;
    mutated.true_peak_dbfs = 0.8;
    let mutated_report = evaluate_whitebox_mix_advisor(&[mutated, s2], &thresholds, &params)?;
    let mutated_hash = sha256_hex(encode_advisor_report_json(&mutated_report)?.as_bytes());
    assert_ne!(mutated_hash, base_hash);
    Ok(())
}

#[test]
fn non_finite_sanitization_matches_canonical_default_fingerprint() -> Result<(), MixAdvisorError> {
    assert_eq!(finite_or_default(f32::NAN, -4.25), -4.25);
    assert_eq!(finite_or_default(f32::INFINITY, -4.25), -4.25);
    assert_eq!(finite_or_default(f32::NEG_INFINITY, -4.25), -4.25);
    assert_eq!(finite_or_default(-3.5, -4.25), -3.5);

    let poisoned = AcousticFeatureSnapshot {
        track_id: "sanitized_track".to_owned(),
        sample_rate_hz: 48_000,
        spectral_tilt_db_per_oct: f32::NAN,
        low_mid_ratio_db: f32::INFINITY,
        masking_index: f32::NEG_INFINITY,
        crest_factor_db: f32::NAN,
        low_band_correlation: f32::INFINITY,
        sibilance_ratio_db: f32::NEG_INFINITY,
        max_resonance_prominence_db: f32::NAN,
        resonance_freq_hz: f32::INFINITY,
        true_peak_dbfs: f32::NAN,
        integrated_lufs: f32::NEG_INFINITY,
        band_energies_db: [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
            0.0,
            0.0,
            0.0,
            0.0,
        ],
    };

    let clean = sanitize_feature_snapshot(&poisoned);
    assert_eq!(clean.spectral_tilt_db_per_oct, -4.25);
    assert_eq!(clean.low_mid_ratio_db, 0.0);
    assert_eq!(clean.masking_index, 0.0);
    assert_eq!(clean.crest_factor_db, 10.0);
    assert_eq!(clean.low_band_correlation, 1.0);
    assert_eq!(clean.sibilance_ratio_db, -18.0);
    assert_eq!(clean.max_resonance_prominence_db, 0.0);
    assert_eq!(clean.resonance_freq_hz, 1000.0);
    assert_eq!(clean.true_peak_dbfs, -6.0);
    assert_eq!(clean.integrated_lufs, -14.0);
    assert_eq!(clean.band_energies_db[0], -90.0);
    assert_eq!(clean.band_energies_db[1], -90.0);
    assert_eq!(clean.band_energies_db[2], -90.0);
    assert_eq!(clean.band_energies_db[3], -90.0);

    let thresholds = default_rule_thresholds();
    let params = BTreeMap::new();
    let poisoned_report = evaluate_whitebox_mix_advisor(&[poisoned], &thresholds, &params)?;
    let clean_report = evaluate_whitebox_mix_advisor(&[clean], &thresholds, &params)?;

    let poisoned_hash = sha256_hex(encode_advisor_report_json(&poisoned_report)?.as_bytes());
    let clean_hash = sha256_hex(encode_advisor_report_json(&clean_report)?.as_bytes());
    assert_eq!(poisoned_hash, clean_hash);
    assert!(poisoned_report.findings.is_empty());
    Ok(())
}

#[test]
fn extreme_values_clamp_deltas_confidence_and_sanitized_ranges() -> Result<(), MixAdvisorError> {
    let mut extreme = balanced_snapshot("extreme_bus");
    extreme.spectral_tilt_db_per_oct = 500.0;
    extreme.masking_index = 999.0;
    extreme.crest_factor_db = -50.0;
    extreme.low_band_correlation = -99.0;
    extreme.sibilance_ratio_db = 120.0;
    extreme.max_resonance_prominence_db = 200.0;
    extreme.resonance_freq_hz = 100_000.0;
    extreme.true_peak_dbfs = 200.0;

    let mut params = BTreeMap::new();
    params.insert("extreme_bus:output:trim_db".to_owned(), 50.0);
    params.insert("extreme_bus:eq_main:high_shelf_db".to_owned(), f32::NAN);
    params.insert("extreme_bus:comp_main:ratio".to_owned(), 0.2);
    params.insert("extreme_bus:deesser:reduction_db".to_owned(), 11.5);
    params.insert("extreme_bus:eq_notch:gain_db".to_owned(), -17.5);
    params.insert(
        "extreme_bus:stereo_imager:low_width_percent".to_owned(),
        250.0,
    );

    let report = evaluate_whitebox_mix_advisor(&[extreme], &default_rule_thresholds(), &params)?;
    assert_eq!(report.findings.len(), 7);

    for finding in &report.findings {
        assert!(finding.confidence_bps <= 10_000);
        for ev in &finding.evidence {
            assert!(ev.measured_value.is_finite());
            assert!(ev.deviation.is_finite());
        }
        for delta in &finding.proposed_deltas {
            assert!(delta.current_value.is_finite());
            assert!(delta.suggested_value.is_finite());
            assert!(delta.current_value >= delta.min_value);
            assert!(delta.current_value <= delta.max_value);
            assert!(delta.suggested_value >= delta.min_value);
            assert!(delta.suggested_value <= delta.max_value);
        }
    }

    let eq_bright = find_by_rule(&report, RULE_SPECTRAL_TILT_BRIGHT);
    assert_eq!(
        eq_bright.map(|f| f.proposed_deltas[0].current_value),
        Some(0.0)
    );
    let reso = find_by_rule(&report, RULE_RESONANCE_PEAK);
    assert_eq!(
        reso.map(|f| f.proposed_deltas[0].suggested_value),
        Some(20_000.0)
    );
    Ok(())
}

#[test]
fn finding_limit_truncates_engine_output_and_rejects_oversized_persistence()
-> Result<(), MixAdvisorError> {
    let mut snapshots = Vec::new();
    for idx in 0..16 {
        let mut s = balanced_snapshot(&format!("t_{idx:02}"));
        s.true_peak_dbfs = 0.5;
        s.low_band_correlation = -0.5;
        s.masking_index = 0.9;
        s.crest_factor_db = 3.0;
        s.sibilance_ratio_db = 0.0;
        snapshots.push(s);
    }

    let report =
        evaluate_whitebox_mix_advisor(&snapshots, &default_rule_thresholds(), &BTreeMap::new())?;
    assert_eq!(report.findings.len(), MAX_DIAGNOSTIC_FINDINGS);
    assert_eq!(report.suppressed_count, 80 - MAX_DIAGNOSTIC_FINDINGS);

    let mut oversized_findings = Vec::with_capacity(MAX_DIAGNOSTIC_FINDINGS + 1);
    for idx in 0..=MAX_DIAGNOSTIC_FINDINGS {
        oversized_findings.push(dummy_finding(idx));
    }
    let oversized_report = MixAdvisorReport {
        schema_version: WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION,
        ruleset_version: WHITEBOX_MIX_ADVISOR_RULESET_VERSION.to_owned(),
        analyzed_tracks: Vec::new(),
        findings: oversized_findings,
        suppressed_count: 0,
        rule_hit_counts: BTreeMap::new(),
    };

    assert_eq!(
        encode_advisor_report_json(&oversized_report),
        Err(MixAdvisorError::FindingLimitExceeded {
            max: MAX_DIAGNOSTIC_FINDINGS,
            actual: MAX_DIAGNOSTIC_FINDINGS + 1,
        })
    );

    let raw_oversized = serde_json::to_string(&oversized_report)
        .map_err(|err| MixAdvisorError::CodecError(err.to_string()))?;
    assert_eq!(
        decode_advisor_report_json(&raw_oversized),
        Err(MixAdvisorError::FindingLimitExceeded {
            max: MAX_DIAGNOSTIC_FINDINGS,
            actual: MAX_DIAGNOSTIC_FINDINGS + 1,
        })
    );
    Ok(())
}

#[test]
fn copy_catalog_and_label_mappings_cover_all_variants() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let categories = [
        DiagnosticCategory::SpectralBalance,
        DiagnosticCategory::LowEndMono,
        DiagnosticCategory::FrequencyMasking,
        DiagnosticCategory::DynamicRange,
        DiagnosticCategory::SibilanceControl,
        DiagnosticCategory::ResonancePeak,
        DiagnosticCategory::HeadroomSafety,
    ];
    for category in categories {
        let label = category_label(category);
        assert!(!label.is_empty());
    }

    let severities = [
        DiagnosticSeverity::Info,
        DiagnosticSeverity::Notice,
        DiagnosticSeverity::Warning,
        DiagnosticSeverity::Critical,
    ];
    for severity in severities {
        let label = severity_label(severity);
        assert!(!label.is_empty());
    }

    assert!(lookup_copy("rule.headroom.title").is_some());
    assert!(lookup_copy("nonexistent.key").is_none());
}
